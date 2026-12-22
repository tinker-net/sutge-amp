//! The audio thread: keeps the Pisound running whatever happens around it.
use crate::{engine::Engine, pcm::Duplex, rt, MAX_BLOCK, RATE};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread::{sleep, JoinHandle};
use std::time::{Duration, Instant};

/// Sizes that can be asked for, in frames. See `pieces` for what the card gets.
pub const BLOCKS: [usize; 4] = [64, 128, 256, 512];

#[derive(Clone, PartialEq)]
pub struct Config {
    pub name: String,
    pub block: usize,
    pub periods: usize,
}

/// Shared with the control side.
pub struct Device {
    /// Whether the card should be in use. Off, other programs can open it.
    pub on: AtomicBool,
    pub running: AtomicBool,
    pub realtime: AtomicBool,
    pub xruns: AtomicU32,
    /// Of the last cut, in us: time since the previous block was delivered, time
    /// in the engine, and processor time of the engine. The engine is to blame
    /// only if the last one is long.
    pub cut: [AtomicU32; 3],
    /// Mean and slowest block of the last five seconds, in microseconds, and
    /// blocks that took longer than their own duration.
    pub mean_us: AtomicU32,
    pub slowest_us: AtomicU32,
    pub late: AtomicU32,
    /// Frames waiting in each direction, or -1.
    pub waiting: [AtomicI32; 2],
    /// Advances while the thread is alive, sounding or not.
    pub beat: AtomicU32,
    /// What was asked for. The buffer in use is `block` times `periods`.
    pub config: Mutex<Config>,
    pub block: AtomicU32,
    pub periods: AtomicU32,
    /// Why there is no sound. Only touched while there is none.
    pub error: Mutex<String>,
}

pub fn spawn(
    engine: Engine,
    config: Config,
    on: bool,
) -> std::io::Result<(Arc<Device>, JoinHandle<()>)> {
    let device = Arc::new(Device {
        on: AtomicBool::new(on),
        running: AtomicBool::new(false),
        realtime: AtomicBool::new(false),
        xruns: AtomicU32::new(0),
        cut: Default::default(),
        mean_us: AtomicU32::new(0),
        slowest_us: AtomicU32::new(0),
        late: AtomicU32::new(0),
        waiting: [AtomicI32::new(-1), AtomicI32::new(-1)],
        beat: AtomicU32::new(0),
        block: AtomicU32::new(0),
        periods: AtomicU32::new(0),
        config: Mutex::new(config),
        error: Mutex::new(String::new()),
    });
    let shared = device.clone();
    let handle = std::thread::Builder::new()
        .name("audio".into())
        .spawn(move || run(engine, &shared))?;
    Ok((device, handle))
}

/// How a buffer is shared out with the card. The driver takes about two periods
/// for itself, so the same delay in more and smaller pieces leaves far more
/// time: 6 of 32 give 2.2 ms for each block, and 3 of 64 only 0.9 ms.
fn pieces(c: &Config) -> (usize, usize) {
    let total = c.block * c.periods;
    let block = if total <= 256 { 32 } else { 64 };
    (block, total / block)
}

fn run(mut engine: Engine, d: &Device) {
    d.realtime.store(rt::realtime(70), Relaxed);
    rt::flush_denormals();
    let report = |text: String| {
        let mut e = d.error.lock().unwrap_or_else(|e| e.into_inner());
        if *e != text {
            if !text.is_empty() {
                eprintln!("audio: {text}");
            }
            *e = text;
        }
    };
    let asked = || d.config.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let mut from = asked();
    let (mut block, mut periods) = pieces(&from);
    loop {
        d.beat.fetch_add(1, Relaxed);
        if !d.on.load(Relaxed) {
            report(String::new());
            sleep(Duration::from_millis(50));
            continue;
        }
        let now = asked();
        if now != from {
            from = now;
            (block, periods) = pieces(&from);
        }
        d.block.store(block as u32, Relaxed);
        d.periods.store(periods as u32, Relaxed);
        engine.restart();
        match Duplex::open(&from.name, block, periods) {
            Ok(mut pcm) => match stream(&mut engine, &mut pcm, block, d, &report) {
                Ok(()) => {}
                Err(End::Overrun) if periods < 32 => {
                    periods += 1;
                    eprintln!("audio: buffer raised to {periods} of {block}");
                }
                Err(End::Overrun) => report("the largest buffer is not enough".into()),
                Err(End::Failed(e)) => report(e),
            },
            Err(e) => report(e.0),
        }
        d.running.store(false, Relaxed);
        d.waiting.iter().for_each(|w| w.store(-1, Relaxed));
        if d.on.load(Relaxed) {
            sleep(Duration::from_millis(500));
        }
    }
}

enum End {
    /// The stream never lasted: this buffer is too small.
    Overrun,
    Failed(String),
}
impl From<crate::pcm::Error> for End {
    fn from(e: crate::pcm::Error) -> Self {
        End::Failed(e.0)
    }
}

/// Runs until the card is no longer wanted or fails.
fn stream(
    engine: &mut Engine,
    pcm: &mut Duplex,
    block: usize,
    d: &Device,
    report: &dyn Fn(String),
) -> Result<(), End> {
    // The converter needs a moment after each start: until then its transient
    // is replaced by silence, or a driven amp would turn it into a pop.
    let settle = (RATE as usize / 5).div_ceil(block);
    let fade = (RATE as usize / 50).div_ceil(block);
    let (mut since_start, mut failed, mut closing) = (0usize, 0u32, 0usize);
    let mut io = vec![0i32; block * 2];
    let (mut x, mut l, mut r) = ([0.0f32; MAX_BLOCK], [0.0; MAX_BLOCK], [0.0; MAX_BLOCK]);
    let deadline = 1e6 * block as f32 / RATE as f32;
    let (mut blocks, mut total, mut slowest, mut late) = (0usize, 0f32, 0f32, 0);
    let window = (5 * RATE as usize).div_ceil(block);
    pcm.start()?;
    let (mut delivered, mut last) = (Instant::now(), [0.0f32; 2]);
    loop {
        let before = std::mem::replace(&mut delivered, Instant::now());
        let mut ok = pcm.read(&mut io)?;
        if ok {
            let (t, cpu) = (Instant::now(), rt::thread_time());
            let leaving = closing > 0 || !d.on.load(Relaxed);
            for (c, io) in io.chunks_mut(MAX_BLOCK * 2).enumerate() {
                let n = io.len() / 2;
                let (x, l, r) = (&mut x[..n], &mut l[..n], &mut r[..n]);
                for (x, s) in x.iter_mut().zip(io.chunks_exact(2)) {
                    *x = if since_start < settle {
                        0.0
                    } else {
                        s[0] as f32 / 2_147_483_648.0
                    };
                }
                engine.process(x, [&mut *l, &mut *r]);
                for (i, s) in io.chunks_exact_mut(2).enumerate() {
                    // Leave in a short fade, then in silence until it has played.
                    let gain = if leaving {
                        let at = closing * block + c * MAX_BLOCK + i;
                        (1.0 - at as f32 / (fade * block) as f32).max(0.0)
                    } else {
                        1.0
                    };
                    // Saturating casts: invalid audio becomes silence.
                    s[0] = (l[i] * gain * 2_147_483_648.0) as i32;
                    s[1] = (r[i] * gain * 2_147_483_648.0) as i32;
                }
            }
            closing += leaving as usize;
            let us = t.elapsed().as_secs_f32() * 1e6;
            last = [us, (rt::thread_time() - cpu).as_secs_f32() * 1e6];
            blocks += 1;
            total += us;
            slowest = slowest.max(us);
            late += (us > deadline) as u32;
            // Early: with the memory busy, blocks soon take twice as long.
            if us > 0.5 * deadline {
                engine.relieve();
            }
            ok = pcm.write(&mut io)?;
            if blocks == window || (blocks > 1 && blocks * block % (RATE as usize) < block) {
                let w = pcm.waiting();
                d.waiting
                    .iter()
                    .zip(w)
                    .for_each(|(a, w)| a.store(w.map_or(-1, |w| w as i32), Relaxed));
            }
            if blocks == window {
                d.mean_us.store((total / blocks as f32) as u32, Relaxed);
                d.slowest_us.store(slowest as u32, Relaxed);
                d.late.store(late, Relaxed);
                (blocks, total, slowest, late) = (0, 0.0, 0.0, 0);
            }
        }
        d.beat.fetch_add(1, Relaxed);
        if closing > fade + 8 {
            return Ok(());
        }
        since_start += 1;
        if since_start == settle {
            report(String::new());
            d.running.store(true, Relaxed);
        }
        if !ok {
            let all = [before.elapsed().as_secs_f32() * 1e6, last[0], last[1]];
            let cut = d.cut.iter().zip(all);
            cut.for_each(|(to, us)| to.store(us as u32, Relaxed));
            d.xruns.fetch_add(1, Relaxed);
            failed = if since_start < settle { failed + 1 } else { 0 };
            if failed == 10 {
                return Err(End::Overrun);
            }
            pcm.start()?;
            since_start = 0;
        }
    }
}
