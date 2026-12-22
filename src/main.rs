//! Command-line tools around the engine.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;
use sutge_amp::{
    ir::Cabinet,
    nam::{Capture, Size},
    pcm::Duplex,
    preset::Preset,
    rig::Rig,
    rt, wav, MAX_BLOCK, RATE,
};

const USAGE: &str = "sutge serve  [--port N] [--data DIR] [--adopt DIR] [--device NAME] [--mute]
sutge check  [--data DIR] [--device NAME]   play varied sounds, muted, and count cuts
             the amplifier, with its web page and the Pisound button
sutge info   FILE.nam...
sutge render IN.f32 OUT.f32 STAGES   mono float32 at 48 kHz, no level change
sutge render IN.f32 OUT.f32 --preset FILE --library DIR   a whole preset
sutge parity IN.f32 LIST             compare with reference outputs (see tools/)
sutge bench  STAGES
sutge level  [--seconds N]           input meter, both channels, output muted
STAGES: [--nam FILE | --lite FILE]... [--ir FILE] [--block 16|32|64]";

static STOP: AtomicBool = AtomicBool::new(false);
extern "C" fn on_signal(_: libc::c_int) {
    STOP.store(true, Ordering::Relaxed);
}

fn catch_signals() {
    // SAFETY: the handler only stores to an atomic.
    unsafe {
        let h = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
        libc::signal(libc::SIGINT, h);
        libc::signal(libc::SIGTERM, h);
    }
}

struct Args {
    files: Vec<String>,
    nams: Vec<(PathBuf, Size)>,
    ir: Option<PathBuf>,
    block: usize,
    seconds: f64,
    device: String,
    preset: Option<PathBuf>,
    library: PathBuf,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args {
        files: vec![],
        nams: vec![],
        ir: None,
        block: 64,
        seconds: 10.0,
        device: "hw:CARD=pisound,DEV=0".into(),
        preset: None,
        library: PathBuf::new(),
    };
    let mut it = args.iter();
    while let Some(k) = it.next() {
        if !k.starts_with("--") {
            a.files.push(k.clone());
            continue;
        }
        let v = it.next().ok_or(format!("missing value for {k}"))?;
        let bad = || format!("invalid value for {k}: {v}");
        match k.as_str() {
            "--nam" => a.nams.push((v.into(), Size::Full)),
            "--lite" => a.nams.push((v.into(), Size::Lite)),
            "--ir" => a.ir = Some(v.into()),
            "--block" => a.block = v.parse().map_err(|_| bad())?,
            "--seconds" => a.seconds = v.parse().map_err(|_| bad())?,
            "--device" => a.device = v.clone(),
            "--preset" => a.preset = Some(v.into()),
            "--library" => a.library = v.into(),
            _ => return Err(format!("unknown option {k}")),
        }
    }
    if ![16, 32, 64].contains(&a.block) {
        return Err("block must be 16, 32 or 64".into());
    }
    Ok(a)
}

struct Chain {
    nams: Vec<Capture>,
    cab: Option<Cabinet>,
}
impl Chain {
    fn new(a: &Args) -> Result<Self, String> {
        Ok(Self {
            nams: a
                .nams
                .iter()
                .map(|(p, s)| Capture::load(p, *s))
                .collect::<Result<_, _>>()?,
            cab: match &a.ir {
                Some(p) => Some(Cabinet::new(&wav::load_ir(p)?, a.block)?),
                None => None,
            },
        })
    }
    fn process(&mut self, x: &mut [f32]) {
        let mut y = [0.0; MAX_BLOCK];
        let y = &mut y[..x.len()];
        for n in &mut self.nams {
            n.process(x, y);
            x.copy_from_slice(y);
        }
        if let Some(c) = &mut self.cab {
            c.process(x);
        }
    }
}

fn read_f32(p: &Path) -> Result<Vec<f32>, String> {
    let b = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(b.chunks_exact(4)
        .map(|c| f32::from_le_bytes(c.try_into().unwrap()))
        .collect())
}

struct Times(Vec<f64>);
impl Times {
    fn report(&mut self, block: usize) -> String {
        let period = 1e6 * block as f64 / RATE as f64;
        self.0.sort_by(f64::total_cmp);
        let n = self.0.len().max(1);
        let mean = self.0.iter().sum::<f64>() / n as f64;
        let at = |q: f64| {
            self.0
                .get(((n - 1) as f64 * q) as usize)
                .copied()
                .unwrap_or(0.0)
        };
        format!(
            "mean {mean:.1} us ({:.1} % of {period:.0} us), p99 {:.1}, p99.9 {:.1}, max {:.1}",
            100.0 * mean / period,
            at(0.99),
            at(0.999),
            at(1.0)
        )
    }
}

fn bench(a: &Args) -> Result<(), String> {
    let mut chain = Chain::new(a)?;
    let mut times = Times(vec![]);
    let mut x = [0.0f32; MAX_BLOCK];
    let x = &mut x[..a.block];
    for b in 0..(5 * RATE as usize / a.block) {
        for (i, v) in x.iter_mut().enumerate() {
            let t = (b * a.block + i) as f32 / RATE as f32;
            *v = 0.2 * (t * 691.15).sin() * (-3.0 * (t % 0.5)).exp();
        }
        let t = Instant::now();
        chain.process(x);
        times.0.push(t.elapsed().as_secs_f64() * 1e6);
    }
    println!("{}", times.report(a.block));
    Ok(())
}

/// LIST lines: size (full|lite), tab, capture, tab, reference output.
fn parity(a: &Args) -> Result<(), String> {
    let [input, list] = a.files.as_slice() else {
        return Err(USAGE.into());
    };
    let input = read_f32(Path::new(input))?;
    let list = std::fs::read_to_string(list).map_err(|e| e.to_string())?;
    let mut all: Vec<(f64, &str, String)> = vec![];
    for line in list.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let [size, nam, reference] = f[..] else {
            return Err("bad list".into());
        };
        let size = if size == "lite" {
            Size::Lite
        } else {
            Size::Full
        };
        let mut c = Capture::load(Path::new(nam), size)?;
        let want = read_f32(Path::new(reference))?;
        let (mut e, mut s, mut y) = (0f64, 0f64, vec![0.0; a.block]);
        if want.len() != input.len() || want.len() % a.block != 0 {
            return Err(format!("{reference}: wrong length"));
        }
        for (x, w) in input.chunks_exact(a.block).zip(want.chunks_exact(a.block)) {
            c.process(x, &mut y);
            for (y, w) in y.iter().zip(w) {
                e += (*y as f64 - *w as f64).powi(2);
                s += (*w as f64).powi(2);
            }
        }
        all.push((10.0 * (e / s).log10(), c.kind(), nam.into()));
    }
    for kind in ["A1", "A2 Full", "A2 Lite"] {
        let mut k: Vec<_> = all.iter().filter(|r| r.1 == kind).collect();
        k.sort_by(|a, b| b.0.total_cmp(&a.0));
        if let (Some(worst), Some(mid)) = (k.first(), k.get(k.len() / 2)) {
            println!(
                "{kind}: {} captures, median {:.1} dB, worst {:.1} dB ({})",
                k.len(),
                mid.0,
                worst.0,
                worst.2
            );
        }
    }
    if all.iter().any(|r| r.0.is_nan() || r.0 > -90.0) {
        return Err("a capture differs by more than -90 dB".into());
    }
    Ok(())
}

/// A whole preset, with its effects, through the same code that plays live.
fn render_preset(preset: &Path, library: &Path, x: &[f32]) -> Result<Vec<f32>, String> {
    let text = std::fs::read(preset).map_err(|e| format!("{}: {e}", preset.display()))?;
    let v = serde_json::from_slice(&text).map_err(|e| e.to_string())?;
    let p = Preset::parse(&v)?;
    let (mut rig, _dial) = Rig::build(&p, &|f| Ok(library.join(f)))?;
    let [loudness, peak] = rig.test_chord();
    eprintln!(
        "load {:.1} %  chord {loudness:.4} {peak:.3}  master {:.3}",
        100.0 * rig.load,
        rig.even_master().unwrap_or(0.0)
    );
    rt::flush_denormals();
    let mut y = Vec::with_capacity(2 * x.len());
    let (mut l, mut r) = ([0.0; MAX_BLOCK], [0.0; MAX_BLOCK]);
    for x in x.chunks_exact(MAX_BLOCK) {
        if !rig.voice(x, [&mut l, &mut r]) || !rig.space(false, [&mut l, &mut r]) {
            return Err("invalid audio".into());
        }
        for (l, r) in l.iter().zip(&r) {
            y.push(*l);
            if p.stereo == 1.0 {
                y.push(*r);
            }
        }
    }
    Ok(y)
}

/// Input meter. The first second is skipped: the converter is still settling.
fn level(a: &Args) -> Result<(), String> {
    const BLOCK: usize = 64;
    let mut pcm = Duplex::open(&a.device, BLOCK, 8).map_err(|e| e.0)?;
    let mut io = [0i32; BLOCK * 2];
    let db = |v: f64| 20.0 * v.max(1e-9).log10();
    let (mut top, mut clipped) = ([0f64; 2], 0usize);
    pcm.start().map_err(|e| e.0)?;
    let per_line = RATE as usize / BLOCK / 2;
    for line in 0..2 + (a.seconds * 2.0) as usize {
        let (mut peak, mut power) = ([0f64; 2], [0f64; 2]);
        for _ in 0..per_line {
            if !pcm.read(&mut io).map_err(|e| e.0)? {
                pcm.start().map_err(|e| e.0)?;
                continue;
            }
            for s in io.chunks_exact(2) {
                for c in 0..2 {
                    let v = (s[c] as f64 / 2_147_483_648.0).abs();
                    peak[c] = peak[c].max(v);
                    power[c] += v * v;
                    clipped += (line >= 2 && v > 0.999) as usize;
                }
            }
            io.fill(0);
            if !pcm.write(&mut io).map_err(|e| e.0)? {
                pcm.start().map_err(|e| e.0)?;
            }
        }
        if line >= 2 {
            let rms = power.map(|p| db((p / (per_line * BLOCK) as f64).sqrt()));
            println!(
                "left peak {:6.1} rms {:6.1} | right peak {:6.1} rms {:6.1} dBFS",
                db(peak[0]),
                rms[0],
                db(peak[1]),
                rms[1]
            );
            (0..2).for_each(|c| top[c] = top[c].max(peak[c]));
        }
    }
    println!(
        "highest peak: left {:.1}, right {:.1} dBFS; clipped samples: {clipped}",
        db(top[0]),
        db(top[1])
    );
    Ok(())
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (command, rest) = args.split_first().ok_or(USAGE)?;
    if command == "check" {
        return sutge_amp::serve::check(rest);
    }
    if command == "serve" {
        catch_signals();
        return sutge_amp::serve::run(rest, &STOP);
    }
    let a = parse(rest)?;
    if command != "live" {
        rt::flush_denormals();
    }
    match command.as_str() {
        "info" => {
            for f in &a.files {
                let c = Capture::load(Path::new(f), Size::Full)?;
                println!(
                    "{}  input {:?} dBu  loudness {:?}  {f}",
                    c.kind(),
                    c.input_level_dbu,
                    c.loudness
                );
            }
            Ok(())
        }
        "render" => {
            let [input, output] = a.files.as_slice() else {
                return Err(USAGE.into());
            };
            let mut x = read_f32(Path::new(input))?;
            x.resize(x.len().next_multiple_of(a.block), 0.0);
            if let Some(p) = &a.preset {
                x = render_preset(p, &a.library, &x)?;
            } else {
                let mut chain = Chain::new(&a)?;
                x.chunks_exact_mut(a.block).for_each(|b| chain.process(b));
            }
            let b: Vec<u8> = x.iter().flat_map(|v| v.to_le_bytes()).collect();
            std::fs::write(output, b).map_err(|e| format!("{output}: {e}"))
        }
        "parity" => parity(&a),
        "bench" => bench(&a),
        "level" => level(&a),
        _ => Err(USAGE.into()),
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
