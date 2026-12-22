//! `sutge play`: the whole amplifier, driven from the terminal.
use crate::STOP;
use std::io::BufRead;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering::*};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};
use sutge_amp::chain::{threshold_for, Controls, Engine, Level, Rig, RigControls};
use sutge_amp::{ir::Cabinet, nam::Capture, nam::Size, pcm::Duplex, rt, wav, MAX_BLOCK, RATE};

pub const USAGE: &str =
    "sutge play   SOUND... [--volume-db N] [--gate-db N] [--mute 1] [--block N] [--periods N]
             SOUND: --amp FILE [--pedal FILE] [--ir FILE] [--input-db N] [--level-db N]
             the volume starts at -20 dB; type h for the keys";
const KEYS: &str = "keys, each followed by Enter: s stomp | 1..9 sound | + - volume 3 dB | \
g gate | c cleaner | n measure the noise for both | m mute | i info | q quit";

struct Sound {
    amp: PathBuf,
    pedal: Option<PathBuf>,
    ir: Option<PathBuf>,
    input_db: f32,
    level_db: f32,
    controls: Arc<RigControls>,
}
impl Sound {
    fn build(&self, block: usize) -> Result<Box<Rig>, String> {
        let load = |p: &PathBuf| Capture::load(p, Size::Full);
        let cab = match &self.ir {
            Some(p) => Some(Cabinet::new(&wav::load_ir(p)?, block)?),
            None => None,
        };
        let pedal = self.pedal.as_ref().map(load).transpose()?;
        self.controls.input_db.set(self.input_db);
        self.controls.level_db.set(self.level_db);
        Ok(Box::new(Rig::new(
            pedal,
            Some(load(&self.amp)?),
            cab,
            self.controls.clone(),
        )))
    }
}

#[derive(Default)]
struct Stats {
    xruns: AtomicU32,
    slowest_us: AtomicU32,
    realtime: AtomicU32,
}

fn audio(mut engine: Engine, mut pcm: Duplex, block: usize, stats: &Stats) -> Result<(), String> {
    stats.realtime.store(rt::realtime(70) as u32, Relaxed);
    rt::flush_denormals();
    // The converter needs a moment after each start; until then, silence.
    let settle = (RATE as usize / 5).div_ceil(block);
    let (mut since_start, mut failed) = (0usize, 0u32);
    let mut io = [0i32; MAX_BLOCK * 2];
    let mut x = [0.0f32; MAX_BLOCK];
    let (io, x) = (&mut io[..block * 2], &mut x[..block]);
    pcm.start().map_err(|e| e.0)?;
    while !STOP.load(Relaxed) {
        let mut ok = pcm.read(io).map_err(|e| e.0)?;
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
            for (x, s) in x.iter().zip(io.chunks_exact_mut(2)) {
                s.fill((x * 2_147_483_648.0) as i32);
            }
            stats
                .slowest_us
                .fetch_max(t.elapsed().as_micros() as u32, Relaxed);
            ok = pcm.write(io).map_err(|e| e.0)?;
        }
        since_start += 1;
        if !ok {
            stats.xruns.fetch_add(1, Relaxed);
            failed = if since_start < settle { failed + 1 } else { 0 };
            if failed == 10 {
                return Err("this buffer cannot be sustained; use a larger one".into());
            }
            pcm.start().map_err(|e| e.0)?;
            since_start = 0;
        }
    }
    Ok(())
}

fn info(c: &Controls, s: &Stats, block: usize) {
    let db = |v: f32| 20.0 * v.max(1e-6).log10();
    let (i, o) = c.peaks();
    println!(
        "in {:.1} dBFS, out {:.1} dBFS, volume {:.0} dB, gate {} at {:.0} dB hearing {:.0} | rounded {} | xruns {} | slowest block {} of {} us | faults {} | real-time {}",
        db(i), db(o), c.volume_db.get(),
        match (c.gate_on.load(Relaxed), c.gate_open.load(Relaxed)) {
            (false, _) => "off",
            (true, true) => "open",
            (true, false) => "closed",
        },
        c.gate_db.get(),
        db(c.gate_heard()),
        c.rounded.swap(0, Relaxed), s.xruns.load(Relaxed), s.slowest_us.swap(0, Relaxed),
        1_000_000 * block / RATE as usize, c.faults.load(Relaxed), s.realtime.load(Relaxed) == 1,
    );
}

pub fn run(args: &[String]) -> Result<(), String> {
    let (mut sounds, mut block, mut periods) = (Vec::<Sound>::new(), 32usize, 4usize);
    let (mut volume, mut gate, mut mute) = (-20f32, None, false);
    let mut it = args.iter();
    while let Some(k) = it.next() {
        let v = it.next().ok_or(format!("missing value for {k}"))?;
        let number = || {
            let n = v.parse::<f32>().ok().filter(|n| n.is_finite());
            n.ok_or(format!("invalid value for {k}: {v}"))
        };
        match k.as_str() {
            "--amp" => sounds.push(Sound {
                amp: v.into(),
                pedal: None,
                ir: None,
                input_db: 0.0,
                level_db: 0.0,
                controls: Arc::default(),
            }),
            "--volume-db" => volume = number()?.min(0.0),
            "--gate-db" => gate = Some(number()?),
            "--mute" => mute = v != "0",
            "--block" => block = number()? as usize,
            "--periods" => periods = number()? as usize,
            _ => {
                let s = sounds.last_mut().ok_or("start each sound with --amp")?;
                match k.as_str() {
                    "--pedal" => s.pedal = Some(v.into()),
                    "--ir" => s.ir = Some(v.into()),
                    "--input-db" => s.input_db = number()?,
                    "--level-db" => s.level_db = number()?,
                    _ => return Err(format!("unknown option {k}")),
                }
            }
        }
    }
    if ![16, 32, 64].contains(&block) || !(2..=8).contains(&periods) {
        return Err("block must be 16, 32 or 64, and periods 2 to 8".into());
    }
    let mut now = 0;
    let rig = sounds.first().ok_or(USAGE)?.build(block)?;
    let (engine, c) = Engine::new(rig, volume);
    c.mute.store(mute, Relaxed);
    c.gate_on.store(gate.is_some(), Relaxed);
    Level::set(&c.gate_db, gate.unwrap_or(-55.0));
    let pcm = Duplex::open("hw:CARD=pisound,DEV=0", block, periods).map_err(|e| e.0)?;
    if !rt::lock_memory() {
        println!("warning: memory could not be locked");
    }
    let stats = Arc::new(Stats::default());
    let worker = std::thread::Builder::new()
        .name("audio".into())
        .spawn({
            let stats = stats.clone();
            move || audio(engine, pcm, block, &stats)
        })
        .map_err(|e| e.to_string())?;

    // Reading the terminal must not hold back `collect` or the exit.
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                return;
            }
        }
        let _ = tx.send("q".into());
    });
    println!("{KEYS}");
    while !worker.is_finished() && !STOP.load(Relaxed) {
        c.collect();
        let Ok(line) = rx.recv_timeout(Duration::from_millis(50)) else {
            continue;
        };
        let toggle = |a: &std::sync::atomic::AtomicBool| !a.fetch_xor(true, Relaxed);
        match line.trim() {
            "" => {}
            "s" => println!(
                "pedal {}",
                if toggle(&sounds[now].controls.pedal_on) {
                    "on"
                } else {
                    "off"
                }
            ),
            "g" => println!("gate {}", if toggle(&c.gate_on) { "on" } else { "off" }),
            "c" => println!("cleaner {}", if toggle(&c.clean_on) { "on" } else { "off" }),
            "m" => println!("{}", if toggle(&c.mute) { "muted" } else { "sounding" }),
            k @ ("+" | "-") => {
                let step = if k == "+" { 3.0 } else { -3.0 };
                c.volume_db
                    .set((c.volume_db.get() + step).clamp(-80.0, 0.0));
                println!("volume {:.0} dB", c.volume_db.get());
            }
            "i" => info(&c, &stats, block),
            "n" => {
                println!("mute the strings and wait 3 seconds...");
                std::thread::sleep(Duration::from_secs(1));
                c.gate_heard();
                c.clean_heard();
                std::thread::sleep(Duration::from_secs(3));
                let noise = c.gate_heard();
                c.gate_db.set(threshold_for(noise));
                c.gate_on.store(true, Relaxed);
                for (level, heard) in c.clean_noise.iter().zip(c.clean_heard()) {
                    level.set(heard);
                }
                c.clean_on.store(true, Relaxed);
                println!(
                    "noise {:.0} dB, gate set at {:.0} dB",
                    20.0 * noise.max(1e-6).log10(),
                    c.gate_db.get()
                );
            }
            "q" => STOP.store(true, Relaxed),
            other => match other.parse::<usize>() {
                Ok(n) if (1..=sounds.len()).contains(&n) => match sounds[n - 1].build(block) {
                    Ok(rig) => {
                        c.change(rig);
                        now = n - 1;
                        println!("sound {n}: {}", sounds[now].amp.display());
                    }
                    Err(e) => println!("unchanged: {e}"),
                },
                _ => println!("{KEYS}"),
            },
        }
    }
    STOP.store(true, Relaxed);
    let result = worker
        .join()
        .map_err(|_| "the audio thread failed".to_string())?;
    info(&c, &stats, block);
    result
}
