//! The whole audio side: silent changes, repeats that go on, faults, tuner,
//! metronome, and no memory requests while it plays.
mod common;
use common::{a1_json, Rng};
use serde_json::{json, Value};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::path::PathBuf;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, OnceLock};
use sutge_amp::dsp::metronome::Settings;
use sutge_amp::engine::{Controls, Engine};
use sutge_amp::nam::{a1, Capture, Size};
use sutge_amp::preset::Preset;
use sutge_amp::rig::Rig;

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

const BLOCK: usize = 64;
const SECOND: usize = 48_000;

fn sine(hz: f32, n: usize, level: f32) -> Vec<f32> {
    (0..n)
        .map(|i| level * (std::f64::consts::TAU * hz as f64 * i as f64 / 48e3).sin() as f32)
        .collect()
}
fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0, |m, v| m.max(v.abs()))
}
/// Fourth difference: deaf to a low note, very sensitive to a click.
fn click(x: &[f32]) -> f32 {
    x.windows(5)
        .map(|w| (w[0] - 4.0 * w[1] + 6.0 * w[2] - 4.0 * w[3] + w[4]).abs())
        .fold(0.0, f32::max)
}

/// Files that look like captures and cabinets, made from random numbers.
fn folder() -> &'static PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("sounds");
        std::fs::create_dir_all(&dir).unwrap();
        for (name, seed) in [("amp.nam", 1), ("other.nam", 2), ("pedal.nam", 3)] {
            let mut r = Rng(seed);
            // Small weights and a strong input path: a coloured, slightly
            // distorted sound, unlike fully random weights.
            let mut w: Vec<f32> = (0..a1::WEIGHTS).map(|_| 0.04 * r.next()).collect();
            w[..16].iter_mut().for_each(|v| *v = r.next());
            let end = a1::WEIGHTS;
            w[end - 10..end - 2].iter_mut().for_each(|v| *v = r.next());
            w[end - 1] = 1.0;
            let parse =
                |w: &[f32]| Capture::parse(a1_json(w).to_string().as_bytes(), Size::Full).unwrap();
            let mut c = parse(&w);
            let (x, mut y) = (sine(110.0, 9600, 0.3), vec![0.0; 9600]);
            for (x, y) in x.chunks(BLOCK).zip(y.chunks_mut(BLOCK)) {
                c.process(x, y);
            }
            let mean = y.iter().sum::<f32>() / y.len() as f32;
            y.iter_mut().for_each(|v| *v -= mean);
            w[end - 1] = 0.3 / peak(&y);
            // No offset at rest, like a real amplifier.
            let mut y = [0.0; BLOCK];
            parse(&w).process(&[0.0; BLOCK], &mut y);
            w[end - 2] -= y[0] / w[end - 1];
            let mut file = a1_json(&w);
            for name in [name.to_string(), format!("amalgam {name}")] {
                std::fs::write(dir.join(name), file.to_string()).unwrap();
            }
            // The same sound, saying what level it was made with.
            file["metadata"] = json!({"input_level_dbu": 12, "output_level_dbu": 9});
            std::fs::write(dir.join(format!("said {name}")), file.to_string()).unwrap();
        }
        for (name, seed) in [("cab.wav", 5), ("cab2.wav", 6)] {
            let mut r = Rng(seed);
            let data: Vec<u8> = (0..2400)
                .map(|i| r.next() * 0.1 * (-(i as f32) / 200.0).exp() + 0.5 * (i == 0) as u8 as f32)
                .flat_map(|v| ((v * 32767.0) as i16).to_le_bytes())
                .collect();
            let mut f = b"RIFF".to_vec();
            f.extend((36 + data.len() as u32).to_le_bytes());
            f.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
            f.extend(48000u32.to_le_bytes());
            f.extend(96000u32.to_le_bytes());
            f.extend(b"\x02\0\x10\0data");
            f.extend((data.len() as u32).to_le_bytes());
            f.extend(data);
            std::fs::write(dir.join(name), f).unwrap();
        }
        dir
    })
}
fn rig(v: Value) -> Box<Rig> {
    let p = Preset::parse(&v).unwrap();
    Rig::build(&p, &|f| Ok(folder().join(f))).unwrap().0
}
fn play(e: &mut Engine, x: &[f32]) -> [Vec<f32>; 2] {
    let (mut l, mut r) = (vec![0.0; x.len()], vec![0.0; x.len()]);
    let before = CALLS.with(Cell::get);
    for ((x, l), r) in x
        .chunks(BLOCK)
        .zip(l.chunks_mut(BLOCK))
        .zip(r.chunks_mut(BLOCK))
    {
        e.process(x, [l, r]);
    }
    assert_eq!(CALLS.with(Cell::get), before, "memory was requested");
    [l, r]
}
fn start(v: Value) -> (Engine, Arc<Controls>) {
    let (mut e, c) = Engine::new(rig(v));
    e.restart();
    (e, c)
}
fn round(n: usize) -> usize {
    n / BLOCK * BLOCK
}

fn sounds() -> Vec<Value> {
    let amp = json!({"second": "amp.nam", "ir": "cab.wav", "output": 0.5});
    let with = |v: Value| {
        let mut a = amp.clone();
        for (k, v) in v.as_object().unwrap() {
            a[k] = v.clone();
        }
        a
    };
    let b = json!({"model": "other.nam", "enabled": true, "slim": 1, "input_trim_db": 0, "output_trim_db": 0});
    let mut all = vec![
        amp.clone(),
        json!({"ir": "cab.wav", "output": 0.5}),
        with(json!({"model": "pedal.nam", "second": "", "comp": 0.7, "comp_amount": 0.7})),
        with(
            json!({"amp_b": b, "routing": "parallel", "cabinet_mode": 1, "ir2": "cab2.wav", "stereo": 1}),
        ),
        with(json!({"gate": -40, "comp": 0.5, "comp_amount": 0.5, "comp_post": 1})),
    ];
    for i in 1..5 {
        all.push(with(json!({"chorus": 0.6, "chorus_amount": 0.6, "modulation_type": i, "stereo": i % 2, "mod_post": i % 2})));
    }
    for i in 0..3 {
        all.push(with(json!({"delay": 0.5, "delay_amount": 0.5, "delay_type": i, "delay_ms": 300, "delay_feedback": 0.5,
            "stereo": 1, "pingpong": i % 2})));
    }
    for i in 3..7 {
        all.push(with(
            json!({"reverb": 0.4, "reverb_amount": 0.4, "reverb_type": i, "decay": 1.5}),
        ));
    }
    all
}

#[test]
fn any_sound_follows_any_other_without_memory_faults_or_clicks() {
    // Modulation and distortion create overtones of their own, so the limit is
    // what the two sounds do when nobody touches them.
    let all = sounds();
    let quiet = |v: &Value| {
        let (mut e, _c) = start(v.clone());
        let y = play(&mut e, &sine(75.0, round(2 * SECOND), 0.2));
        assert!(peak(&y[0]) > 0.01, "{v} is silent");
        y.iter()
            .map(|y| click(&y[SECOND / 2..]))
            .fold(0.0, f32::max)
    };
    let calm: Vec<f32> = all.iter().map(quiet).collect();
    let (mut e, c) = start(all[0].clone());
    play(&mut e, &sine(75.0, round(SECOND), 0.2));
    let mut r = Rng(9);
    let (mut last, mut loads) = (0, 1.0);
    for turn in 0..40 {
        let next = if turn < all.len() {
            turn
        } else {
            ((r.next() + 1.0) * 0.5 * all.len() as f32) as usize % all.len()
        };
        let new = rig(all[next].clone());
        let load = new.load;
        c.change(new);
        // The input goes round whole cycles: 75 Hz is 640 samples.
        // In some, the processor falls short while the new sound gets ready.
        let x = sine(75.0, 640 * 60, 0.2);
        let (first, rest) = x.split_at(BLOCK * (1 + 40 * (turn % 3)));
        let mut y = play(&mut e, first);
        if turn % 3 > 0 {
            e.relieve();
        }
        let more = play(&mut e, rest);
        y.iter_mut().zip(more).for_each(|(y, m)| y.extend(m));
        c.collect();
        let worst = click(&y[0]).max(click(&y[1]));
        // Two sounds may overlap, and pieces of 640 are not of 64 x 640.
        // The margin is a step of 0.0001, 80 dB below full scale. When both do
        // not fit at once the new one starts cold, after a silence.
        let together = load + loads < 0.35 && turn % 3 == 0;
        let limit = 1.5 * (calm[last] + calm[next]) + if together { 3e-4 } else { 1e-3 };
        if worst >= limit {
            for (side, y) in y.iter().enumerate() {
                let at = y.windows(5).position(|w| click(w) >= limit);
                println!("load {load} side {side}: first at {at:?} of {}", y.len());
            }
        }
        assert!(
            worst < limit,
            "{} to {}: {worst} over {limit}",
            all[last],
            all[next]
        );
        (last, loads) = (next, load);
    }
    assert_eq!(c.meters.faults.load(Relaxed), 0);
}

#[test]
fn repeats_go_on_after_a_change() {
    let echo = |out: f32| json!({"ir": "cab.wav", "output": out, "delay": 0.7, "delay_amount": 0.7, "delay_ms": 400, "delay_feedback": 0.6});
    for (next, name) in [
        (json!({"ir": "cab2.wav", "output": 0.5}), "to a dry sound"),
        (echo(0.5), "to the same delay"),
    ] {
        let (mut e, c) = start(echo(0.5));
        let mut x = sine(200.0, round(SECOND / 2), 0.3);
        x.extend(vec![0.0; round(SECOND / 10)]);
        play(&mut e, &x);
        c.change(rig(next));
        let y = play(&mut e, &vec![0.0; round(2 * SECOND)]);
        for at in [0.6, 1.0, 1.4] {
            let i = (at * SECOND as f32) as usize;
            assert!(
                peak(&y[0][i..i + 9600]) > 0.005,
                "{name}: no repeats at {at} s"
            );
        }
        // And the old sound comes back to be freed.
        play(&mut e, &vec![0.0; round(16 * SECOND)]);
        c.collect();
        c.change(rig(json!({"ir": "cab.wav", "output": 0.5})));
        let y = play(&mut e, &sine(100.0, round(SECOND), 0.2));
        assert!(peak(&y[0][SECOND / 2..]) > 0.02, "{name}: the next change");
    }
}

#[test]
fn invalid_audio_is_silenced_and_heals() {
    for v in sounds() {
        let (mut e, c) = start(v.clone());
        // Three seconds, for the repeats to pile up.
        let long = || sine(110.0, round(3 * SECOND), 0.2);
        let clean = play(&mut e, &long());
        for poison in [f32::NAN, f32::INFINITY, 1e30] {
            let mut x = sine(110.0, round(SECOND / 4), 0.2);
            x[1000] = poison;
            let y = play(&mut e, &x);
            assert!(y.iter().flatten().all(|v| v.abs() <= 1.0), "{v}");
        }
        assert!(c.meters.faults.load(Relaxed) > 0, "{v}");
        let y = play(&mut e, &long());
        let (a, b) = (peak(&clean[0][2 * SECOND..]), peak(&y[0][2 * SECOND..]));
        assert!((a / b - 1.0).abs() < 0.1, "{v}: {a} became {b}");
    }
}

#[test]
fn loud_output_is_rounded_and_quiet_output_untouched() {
    let (mut e, c) = start(json!({"output": 1.0}));
    let x = sine(110.0, round(SECOND), 0.85);
    let y = play(&mut e, &x);
    let late = SECOND / 2;
    let differ = x[late..].iter().zip(&y[0][late..]).map(|(a, b)| a - b);
    let differ: Vec<f32> = differ.collect();
    assert!(peak(&differ) < 1e-3, "{}", peak(&differ));
    assert_eq!(c.meters.output_clips.load(Relaxed), 0);
    let y = play(&mut e, &sine(110.0, round(SECOND), 4.0));
    assert!(peak(&y[0]) <= 1.0 && c.meters.output_clips.load(Relaxed) > 0);
}

#[test]
fn the_tuner_is_exact_and_silent() {
    let (mut e, c) = start(sounds()[0].clone());
    c.tuner.store(true, Relaxed);
    let mut worst = 0f32;
    for string in [
        61.735f32, 73.416, 82.407, 110.0, 146.832, 195.998, 246.942, 329.628,
    ] {
        for cents in [-40.0f32, -3.0, 0.0, 5.0, 45.0] {
            let hz = string * 2f32.powf(cents / 1200.0);
            // A plucked string: strong overtones, a little out of tune.
            let mut x = vec![0.0; round(SECOND / 2)];
            for k in 1..8 {
                let f = hz * k as f32 * (1.0 + 2e-5 * (k * k) as f32);
                let part = sine(f, x.len(), 0.1 / k as f32 * if k == 1 { 0.6 } else { 1.0 });
                x.iter_mut().zip(part).for_each(|(x, p)| *x += p);
            }
            let y = play(&mut e, &x);
            assert!(peak(&y[0][round(4800)..]) < 1e-4, "it can be heard");
            let (got, _) = c.meters.pitch().expect("a pitch");
            let error = 1200.0 * (got / hz).log2();
            worst = worst.max(error.abs());
        }
    }
    println!("tuner: worst error {worst:.2} cents");
    assert!(worst < 2.5, "{worst}");
}

#[test]
fn the_metronome_keeps_time_through_a_change() {
    let (mut e, c) = start(json!({"output": 0.5}));
    c.metronome.set(Settings {
        on: true,
        bpm: 137,
        beats: 3,
        volume: 0.3,
    });
    let mut y = vec![];
    for i in 0..10 {
        c.change(rig(sounds()[i].clone()));
        y.extend(play(&mut e, &vec![0.0; round(SECOND)])[0].clone());
        c.collect();
    }
    let mut hits: Vec<usize> = vec![];
    for (i, v) in y.iter().enumerate() {
        if v.abs() > 0.02 && hits.last().is_none_or(|h| i - h > 9600) {
            hits.push(i);
        }
    }
    let beat = 48_000.0 * 60.0 / 137.0;
    assert_eq!(hits.len(), (y.len() as f64 / beat).ceil() as usize);
    for (i, h) in hits.iter().enumerate() {
        let off = (*h - hits[0]) as f64 - i as f64 * beat;
        assert!(off.abs() < 24.0, "beat {i} is {off} samples off");
    }
}

/// Presses the switch four times in silence and four while a note sounds.
/// Returns the thump in silence, and what the click adds to the note alone:
/// 6e-4 is a step of 0.0002, 74 dB below full scale.
fn press(p: &Preset, find: &dyn Fn(&str) -> Result<PathBuf, String>) -> (f32, f32) {
    let (rig, dial) = Rig::build(p, find).unwrap();
    let (mut e, _c) = Engine::new(rig);
    e.restart();
    let mut p = p.clone();
    let mut worst = [0f32; 2];
    let mut calm = 0f32;
    let note = sine(75.0, 640 * 40, 0.2);
    for (round, level) in [0.0f32, 1.0].into_iter().enumerate() {
        for i in 0..6 {
            // The first two rounds only listen: one with it on, one with it off.
            p.set_stomp(i % 2 == 0);
            dial.set(p.knobs());
            let x: Vec<f32> = note.iter().map(|v| v * level).collect();
            let y = play(&mut e, &x);
            if round == 0 {
                // Whatever hiss the captures have, less their level at rest.
                let mean = y[0].iter().sum::<f32>() / y[0].len() as f32;
                let y: Vec<f32> = y[0].iter().map(|v| v - mean).collect();
                worst[0] = worst[0].max(if i > 0 { peak(&y) } else { 0.0 });
            } else {
                calm = calm.max(click(&y[0][12_800..]));
                worst[1] = worst[1].max(if i > 0 { click(&y[0][..12_800]) } else { 0.0 });
            }
        }
    }
    (worst[0], (worst[1] - 1.5 * calm).max(0.0))
}

#[test]
fn the_switch_is_silent() {
    let p = json!({"model": "pedal.nam", "second": "amp.nam", "ir": "cab.wav", "output": 0.5});
    let p = Preset::parse(&p).unwrap();
    let (thump, click) = press(&p, &|f| Ok(folder().join(f)));
    assert!(thump < 1e-4 && click < 6e-4, "{thump} {click}");
    // Also when MASTER moves with it.
    let mut p = p;
    p.masters = Some([0.8, 0.2]);
    let (thump, click) = press(&p, &|f| Ok(folder().join(f)));
    assert!(thump < 1e-4 && click < 6e-4, "with MASTER: {thump} {click}");
}

/// SUTGE_LIBRARY=DIR cargo test real_pedals -- --ignored --nocapture
#[test]
#[ignore = "needs a library of captures"]
fn real_pedals_switch_silently() {
    let root = PathBuf::from(std::env::var("SUTGE_LIBRARY").expect("SUTGE_LIBRARY"));
    let mut library = sutge_amp::library::Library::new(root.clone());
    let files = library.index().files.clone();
    let pick = |start: &str, has: &str| -> Vec<String> {
        let all = files
            .iter()
            .filter(|f| f.starts_with(start) && f.contains(has));
        all.cloned().collect()
    };
    let (pedals, amps) = (pick("Pedals/", ".nam"), pick("Amps/", "/A2/"));
    let irs = pick("IRs/", ".wav");
    let mut worst = (0f32, 0f32);
    for (i, pedal) in pedals.iter().step_by(pedals.len().div_ceil(16)).enumerate() {
        let amp = &amps[i * 37 % amps.len()];
        let p = json!({"model": pedal, "second": amp, "ir": irs[i * 53 % irs.len()],
            "ir2": irs[i * 71 % irs.len()], "output": 0.15});
        let r = press(&Preset::parse(&p).unwrap(), &|f| Ok(root.join(f)));
        println!(
            "{:6.1} dBFS, click +{:.6}: {pedal}",
            20.0 * r.0.max(1e-9).log10(),
            r.1
        );
        worst = (worst.0.max(r.0), worst.1.max(r.1));
    }
    assert!(worst.0 < 1e-4 && worst.1 < 6e-4, "{worst:?}");
}

/// Matching the level is the same as doing it by hand, and the amp gets the same
/// guitar whether there is a pedal, switched off, or none.
#[test]
fn captures_get_the_level_they_were_made_with() {
    let x = sine(196.0, round(SECOND / 2), 0.3);
    let render = |mut v: Value| {
        v["ir"] = "cab.wav".into();
        v["output"] = 0.3.into();
        play(&mut start(v).0, &x)[0][SECOND / 4..].to_vec()
    };
    let far = |a: &[f32], b: &[f32]| {
        let d: Vec<f32> = a.iter().zip(b).map(|(a, b)| a - b).collect();
        peak(&d) / peak(b)
    };
    let by = |db: f32| 10f32.powf(db / 20.0);

    let hand = |db: f32| render(json!({"second": "amp.nam", "input": by(db)}));
    let said = render(json!({"second": "said amp.nam"}));
    assert!(far(&said, &hand(1.14 - 12.0)) < 1e-4);
    let maker = render(json!({"second": "amalgam amp.nam", "level_match": true}));
    assert!(far(&maker, &hand(1.14 - 15.0)) < 1e-4);
    // Unknown: untouched.
    assert_eq!(
        render(json!({"second": "amp.nam", "level_match": true})),
        hand(0.0)
    );
    // Presets that did without it, or from before it existed, sound the same.
    for v in [
        json!({"second": "amalgam amp.nam", "level_match": false, "input": 0.5}),
        json!({"second": "amalgam amp.nam", "input": 0.5}),
    ] {
        assert!(far(&render(v), &hand(-6.0206)) < 1e-4);
    }

    // Once only, also when it is read again.
    let once = Preset::parse(&json!({"second": "amalgam amp.nam", "input": 0.5})).unwrap();
    let again = Preset::parse(&serde_json::to_value(&once).unwrap()).unwrap();
    assert_eq!(once, again);

    // A pedal that does not say its level leaves the amplifier alone, too.
    let mut v = json!({"model": "pedal.nam", "nam1_enabled": false,
        "second": "amalgam amp.nam", "level_match": true});
    assert!(far(&render(v.clone()), &maker) < 1e-4);
    // It hears the guitar as it comes.
    v["nam1_enabled"] = true.into();
    let by_hand = render(json!({"model": "pedal.nam", "second": "amp.nam",
        "nam1_out_db": 1.14 - 15.0}));
    assert!(far(&render(v), &by_hand) < 1e-4);

    let mut v = json!({"model": "said pedal.nam", "nam1_enabled": false,
        "second": "amalgam amp.nam", "level_match": true});
    assert!(far(&render(v.clone()), &maker) < 1e-4);
    v["nam1_enabled"] = true.into();
    let by_hand = render(json!({"model": "pedal.nam", "second": "amp.nam",
        "input": by(1.14 - 12.0), "nam1_out_db": 9.0 - 15.0}));
    assert!(far(&render(v), &by_hand) < 1e-4);
}

#[test]
fn an_automatic_master_evens_volume_and_leaves_room() {
    let made = |v: Value| {
        let mut r = rig(v);
        let [m, with] = r.even_master().unwrap();
        assert_eq!(m, with);
        let [loud, peak] = r.test_chord()[0].map(|v| v * m);
        (m, loud, peak)
    };
    let quiet = made(json!({"second": "amp.nam", "ir": "cab.wav"}));
    let loud = made(json!({"second": "amp.nam", "ir": "cab.wav", "nam2_out_db": 6.0}));
    let ratio = quiet.0 / loud.0;
    assert!((ratio - 1.995).abs() < 0.02 || quiet.0 == 1.0, "{ratio}");
    // Where MASTER was before does not matter.
    let other = made(json!({"second": "amp.nam", "ir": "cab.wav", "output": 0.9}));
    assert_eq!(quiet.0, other.0);
    for (m, loud, peak) in [quiet, loud] {
        assert!(peak < 0.91 && loud < 0.121, "{m} {loud} {peak}");
        assert!(peak > 0.89 || loud > 0.119 || m == 1.0, "{m} {loud} {peak}");
    }
    // A loud pedal stands out by 3 dB at most, and never reaches the limit.
    for level in [-24.0, 0.0, 24.0] {
        let v = json!({"model": "pedal.nam", "second": "amp.nam", "ir": "cab.wav",
            "nam1_out_db": level});
        let mut r = rig(v);
        let m = r.even_master().unwrap();
        let [off, on] = r.test_chord();
        let more = on[0] * m[1] / (off[0] * m[0]);
        assert!(
            more < 1.42 && on[1] * m[1] < 0.91,
            "{level}: {more} {m:?} {on:?}"
        );
        assert!(
            (off[0] * m[0] - quiet.1).abs() < 1e-3,
            "{level}: {off:?} {m:?}"
        );
    }
    assert!(rig(json!({"second": "amp.nam", "nam2_out_db": 0.0}))
        .even_master()
        .is_some());
}
