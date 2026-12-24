//! `sutge serve`: the whole amplifier as an appliance. It starts silent, with
//! everything ready to sound when it is asked to.
use crate::amp::{saved_buffer, silent_engine, Amp, MAX_PICTURE};
use crate::http::{self, Content, Request, Response};
use crate::{assets, backup, device, info, level, library, preset::Preset, rt};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

const MAX_FILE: usize = 32 << 20;

/// When a file changed, how much it breaks up and whether it has a Lite.
type Known = (Option<SystemTime>, Option<f64>, bool);

struct App {
    amp: Mutex<Amp>,
    /// What is known of each capture, while its file does not change.
    captures: Mutex<HashMap<PathBuf, Known>>,
}
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // A request that panicked must not take the controls away from the rest.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// A file that disappears by itself.
struct Temporary(PathBuf);
impl Temporary {
    fn new(data: &Path) -> Self {
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        Self(data.with_file_name(format!("sutge-{n}.tar.gz")))
    }
}
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn get(app: &App, q: &Request) -> Response {
    let bytes = |kind, b| Response::new(kind, Content::Static(b));
    let missing = || Response::error(404, "Not found");
    match q.path.as_str() {
        "/" => bytes("text/html; charset=utf-8", assets::PAGE),
        "/logo.png" => bytes("image/png", assets::LOGO),
        "/favicon.svg" | "/favicon.ico" => bytes("image/svg+xml", assets::ICON),
        "/inter.woff2" => bytes("font/woff2", assets::FONT),
        cab if cab.starts_with("/cab-") => match assets::CABS.iter().find(|c| c.0 == cab) {
            Some(c) => bytes("image/webp", c.1),
            None => missing(),
        },
        "/api/status" => {
            let v = lock(&app.amp).status();
            Response::json(200, &v)
        }
        "/api/button-status" => {
            let v = lock(&app.amp).button_status();
            Response::json(200, &v)
        }
        "/api/levels" => {
            let seen = (q.query("instance"), q.query("button_revision"));
            let v = lock(&app.amp).levels((&seen.0, &seen.1));
            Response::json(200, &v)
        }
        // What the maker says of each capture: written by tools/sheets.py.
        "/api/sheets" => {
            let file = lock(&app.amp).data.join("sheets.json");
            let v = std::fs::read(file).ok();
            let v = v.and_then(|b| serde_json::from_slice::<Value>(&b).ok());
            Response::json(200, &v.unwrap_or_else(|| json!({"captures": {}})))
        }
        "/api/drive" => Response::json(200, &captures(app).0.into()),
        "/api/lite" => Response::json(200, &captures(app).1.into()),
        "/api/version" => Response::json(
            200,
            &json!({"edition": "SUTGE Amp", "version": env!("CARGO_PKG_VERSION"),
                "commit": env!("SUTGE_COMMIT")}),
        ),
        p => match p.strip_prefix("/api/amp-art/") {
            Some(key) => match lock(&app.amp).picture(key) {
                Some(b) => Response::new("image/webp", Content::Bytes(b)),
                None => missing(),
            },
            None => missing(),
        },
    }
}

/// How much every capture of the library breaks up, and which have a lighter version.
fn captures(app: &App) -> (serde_json::Map<String, Value>, Vec<Value>) {
    let (root, files) = {
        let mut amp = lock(&app.amp);
        (amp.library.root.clone(), amp.library.index().files.clone())
    };
    let mut known = lock(&app.captures);
    let mut out = serde_json::Map::new();
    let mut light = vec![];
    for f in files.into_iter().filter(|f| library::is(f, "nam")) {
        let p = root.join(&f);
        let date = p.metadata().and_then(|m| m.modified()).ok();
        let (v, lite) = match known.get(&p) {
            Some((d, v, lite)) if *d == date => (*v, *lite),
            _ => {
                let (v, lite) = (info::drive(&p), info::lite(&p));
                known.insert(p, (date, v, lite));
                (v, lite)
            }
        };
        if lite {
            light.push(f.clone().into());
        }
        if let Some(v) = v {
            out.insert(f, ((v * 1000.0).round() / 1000.0).into());
        }
    }
    (out, light)
}

fn power(operation: &str) -> Result<(), String> {
    let run = |check: &[&str]| {
        Command::new("sudo")
            .arg("-n")
            .args(check)
            .args(["/usr/bin/systemctl", "--no-block", operation])
            .output()
            .is_ok_and(|o| o.status.success())
    };
    if run(&["-l"]) && run(&[]) {
        Ok(())
    } else {
        Err(format!("Power action not permitted: {operation}"))
    }
}

fn post(app: &App, q: &mut Request) -> Result<Response, String> {
    let path = q.path.clone();
    let name = path.strip_prefix("/api/").unwrap_or("");
    let ok = |v: Value| Ok(Response::json(200, &v));
    // What takes long is done without holding the amplifier.
    match name {
        "ir-info" | "capture-info" => {
            let v = q.json()?;
            let file = lock(&app.amp)
                .library
                .file(v["model"].as_str().unwrap_or(""))?;
            let raw = std::fs::read(file).map_err(|e| e.to_string())?;
            return ok(if name == "ir-info" {
                info::ir(&raw)?
            } else {
                info::capture(&raw)?
            });
        }
        // How the level of a preset would be corrected.
        "level" => {
            let p = Preset::parse(&q.json()?["preset"])?;
            let chain = p.stages();
            let mut files = vec![];
            for s in &chain {
                files.push(lock(&app.amp).library.file(&s.path)?);
            }
            let mut declared = vec![];
            for f in files {
                let raw = std::fs::read(f).map_err(|e| e.to_string())?;
                declared.push(info::levels(&raw)?);
            }
            let plan = level::plan(&chain.iter().zip(declared).collect::<Vec<_>>());
            return ok(match plan {
                Some(p) => json!({"known": true, "estimated": p.estimated,
                    "db": 20.0 * p.guitar.log10()}),
                None => json!({"known": false, "captures": chain.len()}),
            });
        }
        _ => {}
    }
    if name == "backup/export" || name == "backup/restore" {
        let mut amp = lock(&app.amp);
        if amp.on() {
            return Err("Turn Audio OFF first".into());
        }
        let file = Temporary::new(&amp.data);
        if name == "backup/export" {
            amp.save_now()?;
            backup::export(&amp.data, &file.0)?;
            let f = std::fs::File::open(&file.0).map_err(|e| e.to_string())?;
            let mut r = Response::new("application/gzip", Content::File(f));
            r.download = Some("sutge-backup.tar.gz");
            return Ok(r);
        }
        if !q.replace {
            return Err("Explicit restore confirmation required".into());
        }
        let mut f = std::fs::File::create(&file.0).map_err(|e| e.to_string())?;
        q.copy_body(backup::MAX, &mut f)?;
        drop(f);
        let old = backup::restore(&amp.data, &file.0)?;
        amp.reload();
        let old = old.file_name().map(|n| n.to_string_lossy().into_owned());
        return ok(json!({"previous_data": old}));
    }
    // Bodies are read before taking the amplifier: a slow phone must not hold
    // the button.
    let body = match name {
        "upload" => q.body(MAX_FILE)?,
        n if n.starts_with("amp-art/") => q.body(MAX_PICTURE)?,
        _ => vec![],
    };
    let v = if body.is_empty() {
        q.json()?
    } else {
        Value::Null
    };
    let mut amp = lock(&app.amp);
    match name {
        "stomp" | "next" | "audio-toggle" => {
            if !q.local {
                return Err("Local button endpoint only".into());
            }
            amp.button(name)?;
            return ok(amp.button_status());
        }
        "poweroff" | "reboot" => {
            if v["confirm"] != name {
                return Err("Explicit power confirmation required".into());
            }
            amp.save_now()?;
            amp.stop();
            power(name)?;
            return ok(json!({"operation": name, "accepted": true}));
        }
        "upload" => amp.library.upload(&q.query("name"), &body)?,
        n if n.starts_with("amp-art/") => amp.add_picture(&n[8..], &body)?,
        "edit" | "save" | "apply" | "controls" if !amp.is_current(&v)? => {
            let mut e = json!({"error":
                "Preset changed or is out of date. The latest preset has been loaded."});
            e["state"] = amp.status();
            return Ok(Response::json(409, &e));
        }
        _ => amp.command(name, &v)?,
    }
    ok(amp.status())
}

struct Options {
    data: PathBuf,
    adopt: PathBuf,
    port: u16,
    mute: bool,
    device: String,
}
fn options(args: &[String]) -> Result<Options, String> {
    let home =
        PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set")?).join(".local/share");
    let mut o = Options {
        data: home.join("sutge-amp"),
        adopt: home.join("sutge"),
        port: 8080,
        mute: false,
        device: "hw:CARD=pisound,DEV=0".into(),
    };
    let mut it = args.iter();
    while let Some(k) = it.next() {
        if k == "--mute" {
            o.mute = true;
            continue;
        }
        let v = it.next().ok_or(format!("missing value for {k}"))?;
        match k.as_str() {
            "--port" => o.port = v.parse().map_err(|_| format!("invalid port {v}"))?,
            "--data" => o.data = v.into(),
            "--adopt" => o.adopt = v.into(),
            "--device" => o.device = v.clone(),
            _ => return Err(format!("unknown option {k}")),
        }
    }
    Ok(o)
}

/// Everything but the web: memory, engine and sound card, all still silent.
fn prepare(o: Options) -> Result<(Amp, JoinHandle<()>), String> {
    let data = o.data;
    std::fs::create_dir_all(&data).map_err(|e| format!("{}: {e}", data.display()))?;
    if backup::adopt(&o.adopt, &data)? {
        println!("sounds and library brought from {}", o.adopt.display());
    }
    std::fs::create_dir_all(data.join("library")).map_err(|e| e.to_string())?;
    if !rt::lock_memory() {
        eprintln!("warning: memory is not locked");
    }
    let (engine, controls) = silent_engine()?;
    controls.silence.store(o.mute, Relaxed);
    let (block, periods) = saved_buffer(&data);
    let config = device::Config {
        name: o.device,
        block,
        periods,
    };
    let (device, audio) = device::spawn(engine, config, false).map_err(|e| e.to_string())?;
    Ok((Amp::new(data, controls, device), audio))
}

/// `sutge check`: play sounds of the library on the real card, always muted, first
/// each one for a while and then in quick changes, and count cuts. Saves
/// nothing. It fails if the engine is too slow, or if cuts are frequent; a rare
/// one in which the system kept the engine waiting is only reported, because
/// any version would have it.
pub fn check(args: &[String]) -> Result<(), String> {
    let mut o = options(args)?;
    o.mute = true;
    let (mut amp, _audio) = prepare(o)?;
    // Sounds from all over the library, whatever the presets happen to hold.
    let index = amp.library.index().clone();
    let of = |kind: &str| -> Vec<String> {
        let all = index.files.iter();
        all.filter(|f| crate::library::is(f, kind))
            .cloned()
            .collect()
    };
    let (captures, cabinets) = (of("nam"), of("wav"));
    let pick = |all: &[String], i: usize, n: usize| -> String {
        all.get((2 * i + 1) * all.len() / (2 * n))
            .cloned()
            .unwrap_or_default()
    };
    let mut sounds = vec![];
    for i in 0..6 {
        let mut p = json!({
            "model": pick(&captures, 2 * i, 12), "second": pick(&captures, 2 * i + 1, 12),
            "ir": pick(&cabinets, i, 6), "stereo": i % 2,
            "chorus": 0.5, "modulation_type": 1 + i % 4,
            "delay": 0.4, "delay_type": i % 3,
            "reverb": 0.3, "reverb_type": 3 + i % 3,
        });
        // Two amplifiers at once in some of them.
        if i % 3 == 2 && !captures.is_empty() {
            p["amp_b"] = json!({"model": pick(&captures, i, 6), "enabled": true});
            p["routing"] = "parallel".into();
        }
        sounds.push((format!("sound {}", i + 1), p));
    }

    let mut guilty = false;
    let mut play = |p: &Value, ms: u64| -> Result<u32, String> {
        let before = amp.device.xruns.load(Relaxed);
        amp.command("apply", &json!({"slot": "1", "preset": p}))?;
        let mut seen = before;
        for i in 0..ms / 50 {
            std::thread::sleep(Duration::from_millis(50));
            let now = amp.device.xruns.load(Relaxed);
            if now != seen {
                seen = now;
                let [all, wall, cpu]: [u32; 3] = [0, 1, 2].map(|i| amp.device.cut[i].load(Relaxed));
                // A block of 64 at the smallest buffer has 1333 us. After a cut the
                // driver of the card holds a processor for 50 ms, and the system
                // charges them to whoever was there: that is not the engine.
                guilty |= cpu > 1300 && !(50_000..53_000).contains(&cpu);
                println!("  cut {} ms after the change: {all} us between blocks, {wall} us in the engine, {cpu} us of processor", 50 * i);
            }
            // Not `tick`: it would save these sounds over the real ones.
            amp.controls.collect();
        }
        Ok(amp.device.xruns.load(Relaxed) - before)
    };
    let mut cuts = 0;
    for (name, p) in &sounds {
        let n = play(p, 5_500).map_err(|e| format!("{name}: {e}"))?;
        cuts += n;
        println!("{name}: {n} cuts");
    }
    let mut n = 0;
    for (_, p) in sounds.iter().cycle().take(40) {
        n += play(p, 600)?;
    }
    println!("40 quick changes: {n} cuts");
    cuts += n;
    let d = amp.device.clone();
    println!(
        "{} x {} frames, real-time {}, blocks: {} us mean, {} us slowest",
        d.block.load(Relaxed),
        d.periods.load(Relaxed),
        d.realtime.load(Relaxed),
        d.mean_us.load(Relaxed),
        d.slowest_us.load(Relaxed),
    );
    amp.stop();
    if guilty {
        return Err(format!("{cuts} cuts, and the engine was too slow"));
    }
    match cuts {
        0 => Ok(()),
        1 | 2 => {
            println!("warning: the system kept the audio waiting {cuts} times");
            Ok(())
        }
        n => Err(format!("{n} cuts in the audio")),
    }
}

pub fn run(args: &[String], stop: &AtomicBool) -> Result<(), String> {
    let o = options(args)?;
    let port = o.port;
    let (amp, audio) = prepare(o)?;
    let device = amp.device.clone();
    let app = Arc::new(App {
        amp: Mutex::new(amp),
        captures: Mutex::default(),
    });

    let shared = app.clone();
    std::thread::Builder::new()
        .name("web".into())
        .spawn(move || {
            let name = std::fs::read_to_string("/etc/hostname").unwrap_or_default();
            let name = name.trim().to_string();
            loop {
                match TcpListener::bind(("0.0.0.0", port)) {
                    Ok(l) => {
                        println!("http://{name}.local:{port}");
                        let app = shared.clone();
                        http::serve(l, name.clone(), move |q| {
                            if !q.post {
                                return get(&app, q);
                            }
                            post(&app, q).unwrap_or_else(|e| {
                                let status = if e == "Not found" { 404 } else { 400 };
                                Response::error(status, &e)
                            })
                        });
                    }
                    Err(e) => eprintln!("web: port {port}: {e}"),
                }
                std::thread::sleep(Duration::from_secs(3));
            }
        })
        .map_err(|e| e.to_string())?;

    let (mut beat, mut alive) = (0, Instant::now());
    let mut logged = 0;
    while !stop.load(Relaxed) {
        std::thread::sleep(Duration::from_millis(50));
        let mut amp = lock(&app.amp);
        amp.tick();
        let xruns = amp.device.xruns.load(Relaxed);
        if xruns != logged {
            logged = xruns;
            let [all, wall, cpu]: [u32; 3] = [0, 1, 2].map(|i| amp.device.cut[i].load(Relaxed));
            eprintln!("cut {xruns}: {all} us between blocks, {wall} us in the engine, {cpu} us of processor");
        }
        let retune = amp.retune();
        drop(amp);
        if let Some(r) = retune {
            if let Some(m) = r.find() {
                lock(&app.amp).retuned(&r, m);
            }
        }
        // systemd starts us again: better a short gap than silence.
        let now = device.beat.load(Relaxed);
        if now != beat {
            (beat, alive) = (now, Instant::now());
        } else if audio.is_finished() || alive.elapsed() > Duration::from_secs(10) {
            return Err("the audio thread has stopped".into());
        }
    }
    let mut amp = lock(&app.amp);
    amp.stop();
    amp.save_now()
}
