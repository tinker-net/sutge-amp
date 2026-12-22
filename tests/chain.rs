//! The whole chain: silent changes, gate, protection, faults and allocations.
mod common;
use common::{a1_json, Rng};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::sync::Arc;
use sutge_amp::chain::*;
use sutge_amp::ir::Cabinet;
use sutge_amp::nam::{a1, Capture, Size};

/// Counts the heap calls of the current thread.
struct Counting;
thread_local!(static CALLS: Cell<u32> = const { Cell::new(0) });
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let _ = CALLS.try_with(|c| c.set(c.get() + 1));
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        let _ = CALLS.try_with(|c| c.set(c.get() + 1));
        System.dealloc(p, l)
    }
}
#[global_allocator]
static HEAP: Counting = Counting;

const BLOCK: usize = 32;
fn capture(seed: u64) -> Capture {
    let mut r = Rng(seed);
    // Small random weights with a strong input path: a coloured, slightly
    // distorted sound with plenty of signal, unlike fully random weights.
    let mut w: Vec<f32> = (0..a1::WEIGHTS).map(|_| 0.04 * r.next()).collect();
    w[..16].iter_mut().for_each(|v| *v = r.next());
    w[a1::WEIGHTS - 10..a1::WEIGHTS - 2]
        .iter_mut()
        .for_each(|v| *v = r.next());
    *w.last_mut().unwrap() = 1.0;
    let mut c = parse(&w);
    let x: Vec<f32> = notes(9600);
    let mut y = vec![0.0; x.len()];
    x.chunks(BLOCK)
        .zip(y.chunks_mut(BLOCK))
        .for_each(|(x, y)| c.process(x, y));
    let mean = y.iter().sum::<f32>() / y.len() as f32;
    let peak = |v: &[f32], m: f32| v.iter().fold(0f32, |p, v| p.max((v - m).abs()));
    *w.last_mut().unwrap() = peak(&x, 0.0) / peak(&y, mean);
    // No offset at rest, like a real capture.
    let mut y = [0.0; BLOCK];
    parse(&w).process(&[0.0; BLOCK], &mut y);
    w[a1::WEIGHTS - 2] -= y[0] / w[a1::WEIGHTS - 1];
    parse(&w)
}
fn parse(w: &[f32]) -> Capture {
    Capture::parse(a1_json(w).to_string().as_bytes(), Size::Full).unwrap()
}
fn full_rig(controls: Arc<RigControls>) -> Box<Rig> {
    let mut r = Rng(5);
    let ir: Vec<f32> = (0..3000)
        .map(|i| r.next() * 0.1 * (-(i as f32) / 300.0).exp())
        .collect();
    let cab = Cabinet::new(&ir, BLOCK).unwrap();
    Box::new(Rig::new(
        Some(capture(1)),
        Some(capture(2)),
        Some(cab),
        controls,
    ))
}
fn bare() -> Box<Rig> {
    Box::new(Rig::new(None, None, None, Arc::default()))
}
fn notes(n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| {
            let t = i as f32 / 48e3;
            0.3 * (t * 520.0).sin() * (-2.0 * (t % 0.4)).exp()
        })
        .collect()
}
fn run(e: &mut Engine, x: &[f32], mut each: impl FnMut(usize)) -> Vec<f32> {
    let mut y = x.to_vec();
    for (i, b) in y.chunks_exact_mut(BLOCK).enumerate() {
        each(i);
        e.process(b);
    }
    y
}
/// Difference in dB relative to the AC level of `b`.
fn differ(a: &[f32], b: &[f32]) -> f64 {
    let mean = b.iter().map(|v| *v as f64).sum::<f64>() / b.len() as f64;
    let e: f64 = a
        .iter()
        .zip(b)
        .map(|(a, b)| (*a as f64 - *b as f64).powi(2))
        .sum();
    let s: f64 = b.iter().map(|v| (*v as f64 - mean).powi(2)).sum();
    10.0 * (e / s + 1e-20).log10()
}

#[test]
fn changing_to_the_same_sound_is_inaudible() {
    let x = notes(96_000);
    let plain = run(
        &mut Engine::new(full_rig(Arc::default()), 0.0).0,
        &x,
        |_| {},
    );
    let (mut e, c) = Engine::new(full_rig(Arc::default()), 0.0);
    let y = run(&mut e, &x, |i| {
        if i % 700 == 300 {
            c.change(full_rig(Arc::default()))
        }
    });
    let db = differ(&y, &plain);
    assert!(db < -90.0, "{db:.1} dB");
}

#[test]
fn stomp_leaves_no_trace() {
    // Loud, pedal off, long silence, pedal on: nothing of the past may sound.
    let mut x = notes(48_000);
    x.extend(vec![0.0; 48_000]);
    x.extend(notes(24_000));
    let plain = run(
        &mut Engine::new(full_rig(Arc::default()), 0.0).0,
        &x,
        |_| {},
    );
    let rig = Arc::new(RigControls::default());
    let (mut e, _c) = Engine::new(full_rig(rig.clone()), 0.0);
    let y = run(&mut e, &x, |i| {
        if i == 700 {
            rig.pedal_on.store(false, Relaxed)
        }
        if i == 2400 {
            rig.pedal_on.store(true, Relaxed)
        }
    });
    // From when the amp and cabinet have forgotten the dry signal.
    let from = 2400 * BLOCK + 480 + WARM;
    let db = differ(&y[from..], &plain[from..]);
    assert!(db < -90.0, "{db:.1} dB");
    // The switch itself, over silence, moves the output gently.
    let jump = |v: &[f32]| {
        v.windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0f32, f32::max)
    };
    let quiet = jump(&y[2400 * BLOCK..2400 * BLOCK + 4096]);
    let loud = jump(&y[..700 * BLOCK]);
    assert!(quiet < 0.01 * loud, "{quiet} against {loud}");
}

#[test]
fn gate_silences_noise_and_leaves_notes_alone() {
    let mut r = Rng(3);
    let mut x: Vec<f32> = (0..192_000).map(|_| 0.0005 * r.next()).collect();
    x[48_000..72_000]
        .iter_mut()
        .zip(notes(24_000))
        .for_each(|(x, n)| *x += n);
    let plain = run(&mut Engine::new(bare(), 0.0).0, &x, |_| {});
    let (mut e, c) = Engine::new(bare(), 0.0);
    c.gate_on.store(true, Relaxed);
    c.gate_db.set(-50.0);
    let y = run(&mut e, &x, |_| {});
    let rms = |v: &[f32]| (v.iter().map(|v| (v * v) as f64).sum::<f64>() / v.len() as f64).sqrt();
    assert!(rms(&y[46_000..48_000]) < 0.2 * rms(&x[30_000..48_000]));
    assert!(rms(&y[180_000..]) < 1e-2 * rms(&x[180_000..]));
    assert_eq!(y[49_000..71_000], plain[49_000..71_000]);
    let attack = differ(&y[48_000..49_000], &plain[48_000..49_000]);
    assert!(attack < -20.0, "attack {attack:.1} dB");
}

/// Noise like the one measured with a bass: hum with harmonics and high tones.
#[test]
fn measured_threshold_closes_on_that_noise() {
    let hum = |i: usize| {
        let t = i as f32 / 48e3 * std::f32::consts::TAU;
        (1..=20).map(|k| (t * 100.0 * k as f32).cos()).sum::<f32>() * 1.5e-4
            + 5e-4 * (t * 14_278.0).sin()
    };
    let x: Vec<f32> = (0..96_000).map(hum).collect();
    let (mut e, c) = Engine::new(bare(), 0.0);
    run(&mut e, &x, |_| {});
    let noise = c.gate_heard();
    let rms = (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
    assert!(noise > 1.5 * rms, "peaks matter: {noise} against {rms}");
    c.gate_db.set(threshold_for(noise));
    c.gate_on.store(true, Relaxed);
    // It must stay shut after a note, not only when it starts closed.
    let mut y: Vec<f32> = notes(24_000).iter().zip(&x).map(|(a, b)| a + b).collect();
    y.extend(&x);
    let y = run(&mut e, &y, |_| {});
    assert!(y[112_000..].iter().all(|v| v.abs() < 1e-5));
}

#[test]
fn output_is_protected_but_untouched_below_the_knee() {
    let x: Vec<f32> = (0..9600).map(|i| 3.0 * (i as f32 * 0.03).sin()).collect();
    let (mut e, c) = Engine::new(bare(), 0.0);
    let y = run(&mut e, &x, |_| {});
    assert!(y.iter().all(|v| v.abs() <= 1.0) && c.rounded.load(Relaxed) > 0);
    let quiet: Vec<f32> = x.iter().map(|v| v * 0.25).collect();
    assert_eq!(run(&mut e, &quiet, |_| {}), quiet);
}

#[test]
fn invalid_audio_is_muted_and_recovers() {
    let x = notes(96_000);
    let plain = run(
        &mut Engine::new(full_rig(Arc::default()), 0.0).0,
        &x,
        |_| {},
    );
    let mut bad = x.clone();
    bad[9600] = f32::NAN;
    let (mut e, c) = Engine::new(full_rig(Arc::default()), 0.0);
    let y = run(&mut e, &bad, |_| {});
    assert!(y.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
    assert_eq!(c.faults.load(Relaxed), 1);
    let db = differ(&y[24_000..], &plain[24_000..]);
    assert!(db < -80.0, "{db:.1} dB");
}

#[test]
fn audio_never_touches_the_heap() {
    let rig = Arc::new(RigControls::default());
    let (mut e, c) = Engine::new(full_rig(rig.clone()), 0.0);
    c.gate_on.store(true, Relaxed);
    c.change(full_rig(rig.clone()));
    let mut b = [0.1f32; BLOCK];
    let before = CALLS.with(Cell::get);
    for i in 0..1000 {
        rig.pedal_on.store(i % 100 < 50, Relaxed);
        c.volume_db.set(-(i as f32) / 100.0);
        b[3] = if i == 600 { f32::NAN } else { 0.1 };
        e.process(&mut b);
    }
    assert_eq!(CALLS.with(Cell::get), before);
}

#[test]
fn frantic_changes_from_another_thread() {
    let (mut e, c) = Engine::new(bare(), 0.0);
    let stop = Arc::new(AtomicBool::new(false));
    let audio = std::thread::spawn({
        let stop = stop.clone();
        move || {
            let mut blocks = 0u32;
            while !stop.load(Relaxed) {
                let mut b = [0.25f32; BLOCK];
                e.process(&mut b);
                assert!(b.iter().all(|v| (0.0..=0.2501).contains(v)));
                blocks += 1;
            }
            blocks
        }
    });
    for i in 0..20_000 {
        c.change(bare());
        if i % 50 == 0 {
            std::thread::yield_now()
        }
    }
    stop.store(true, Relaxed);
    assert!(audio.join().unwrap() > 0);
}

/// Every real pedal, switched over silence into a driven amp. Needs a library:
/// SUTGE_PEDALS=DIR SUTGE_AMP=FILE SUTGE_IR=FILE cargo test --release -- --ignored --nocapture
#[test]
#[ignore]
fn real_pedals_switch_silently() {
    fn find(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
            if e.is_dir() {
                find(&e, out)
            } else if e.extension().is_some_and(|x| x == "nam") {
                out.push(e)
            }
        }
    }
    let var = |k: &str| std::path::PathBuf::from(std::env::var(k).expect(k));
    let mut pedals = vec![];
    find(&var("SUTGE_PEDALS"), &mut pedals);
    let ir = sutge_amp::wav::load_ir(&var("SUTGE_IR")).unwrap();
    let make = |pedal: &std::path::Path, controls: Arc<RigControls>| {
        let load = |p: &std::path::Path| Some(Capture::load(p, Size::Full).unwrap());
        let cab = Cabinet::new(&ir, BLOCK).ok();
        Box::new(Rig::new(
            load(pedal),
            load(&var("SUTGE_AMP")),
            cab,
            controls,
        ))
    };
    let db = |v: &[f32]| 20.0 * v.iter().fold(1e-9f32, |m, v| m.max(v.abs())).log10();
    let mut all = vec![];
    for p in &pedals {
        let mut x = notes(24_000);
        x.extend(vec![0.0; 96_000]);
        let c = Arc::new(RigControls::default());
        let (mut e, amp) = Engine::new(make(p, c.clone()), 0.0);
        let y = run(&mut e, &x, |i| match i {
            700 => c.pedal_on.store(false, Relaxed),
            2000 => c.pedal_on.store(true, Relaxed),
            2600 => amp.change(make(&pedals[0], Arc::default())),
            _ => {}
        });
        let at = |b: usize| b * BLOCK;
        let (idle, stomp) = (db(&y[at(1900)..at(2000)]), db(&y[at(2000)..at(2550)]));
        all.push((
            stomp,
            db(&y[..24_000]),
            idle,
            db(&y[at(2600)..at(3300)]),
            p.file_name().unwrap(),
        ));
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (stomp, note, idle, change, name) in &all {
        println!("stomp {stomp:6.1}  change {change:6.1}  idle {idle:6.1}  notes {note:6.1} dBFS  {name:?}");
    }
    assert!(all.iter().all(|a| a.0 < -60.0 && a.3 < -60.0));
}
