//! The audio thread: keeps the Pisound running whatever happens around it.
use crate::{chain::Engine, pcm::Duplex, rt, MAX_BLOCK, RATE};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread::{sleep, JoinHandle};
use std::time::{Duration, Instant};

#[derive(Clone)]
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
    /// Slowest block since last read, in microseconds.
    pub slowest_us: AtomicU32,
    /// Advances while the thread is alive, sounding or not.
    pub beat: AtomicU32,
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
        slowest_us: AtomicU32::new(0),
        beat: AtomicU32::new(0),
        periods: AtomicU32::new(config.periods as u32),
        error: Mutex::new(String::new()),
    });
    let shared = device.clone();
    let handle = std::thread::Builder::new()
        .name("audio".into())
        .spawn(move || run(engine, config, &shared))?;
    Ok((device, handle))
}

fn run(mut engine: Engine, mut config: Config, d: &Device) {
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
    loop {
        d.beat.fetch_add(1, Relaxed);
        if !d.on.load(Relaxed) {
            report(String::new());
            sleep(Duration::from_millis(50));
            continue;
        }
        engine.restart();
        match Duplex::open(&config.name, config.block, config.periods) {
            Ok(mut pcm) => match stream(&mut engine, &mut pcm, config.block, d, &report) {
                Ok(()) => {}
                Err(End::Overrun) if config.periods < 8 => {
                    config.periods += 1;
                    d.periods.store(config.periods as u32, Relaxed);
                    eprintln!("audio: buffer raised to {} periods", config.periods);
                }
                Err(End::Overrun) => report("the largest buffer is not enough".into()),
                Err(End::Failed(e)) => report(e),
            },
            Err(e) => report(e.0),
        }
        d.running.store(false, Relaxed);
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
    let (mut io, mut x) = ([0i32; MAX_BLOCK * 2], [0.0f32; MAX_BLOCK]);
    let (io, x) = (&mut io[..block * 2], &mut x[..block]);
    pcm.start()?;
    loop {
        let mut ok = pcm.read(io)?;
        if ok {
            let t = Instant::now();
            for (x, s) in x.iter_mut().zip(io.chunks_exact(2)) {
                *x = if since_start < settle {
                    0.0
                } else {
                    s[0] as f32 / 2_147_483_648.0
                };
            }
            engine.process(x);
            if closing > 0 || !d.on.load(Relaxed) {
                // Leave in a short fade, then in silence until it has played.
                for (i, v) in x.iter_mut().enumerate() {
                    *v *= (1.0 - (closing * block + i) as f32 / (fade * block) as f32).max(0.0);
                }
                closing += 1;
            }
            for (x, s) in x.iter().zip(io.chunks_exact_mut(2)) {
                s.fill((x * 2_147_483_648.0) as i32);
            }
            d.slowest_us
                .fetch_max(t.elapsed().as_micros() as u32, Relaxed);
            ok = pcm.write(io)?;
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
