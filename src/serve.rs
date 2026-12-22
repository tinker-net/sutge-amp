//! `sutge serve`: the whole amplifier as an appliance. It starts silent, with
//! everything ready to sound when it is asked to.
use crate::amp::{saved_buffer, silent_engine, Amp, MAX_PICTURE};
use crate::cloud::Cloud;
use crate::http::{self, Content, Request, Response};
use crate::{assets, backup, device, info, rt};
use serde_json::{json, Value};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const MAX_FILE: usize = 32 << 20;

struct App {
    amp: Mutex<Amp>,
    cloud: Mutex<Cloud>,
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
        "tone3000/download" => {
            let v = q.json()?;
            let d = lock(&app.cloud).download(&v)?;
            let mut amp = lock(&app.amp);
            if amp.library.file(&d.name).is_err() {
                amp.library.create_folder("TONE3000")?;
                amp.library.upload(&d.name, &d.data)?;
            }
            return ok(json!({"file": d.name}));
        }
        _ => {}
    }
    if let Some(op) = name.strip_prefix("tone3000/") {
        let v = q.json()?;
        return ok(lock(&app.cloud).action(op, &v)?);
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

pub fn run(args: &[String], stop: &AtomicBool) -> Result<(), String> {
    let home =
        PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set")?).join(".local/share");
    let (mut data, mut adopt) = (home.join("sutge-amp"), home.join("sutge"));
    let (mut port, mut mute) = (8080u16, false);
    let mut name = "hw:CARD=pisound,DEV=0".to_string();
    let mut it = args.iter();
    while let Some(k) = it.next() {
        if k == "--mute" {
            mute = true;
            continue;
        }
        let v = it.next().ok_or(format!("missing value for {k}"))?;
        match k.as_str() {
            "--port" => port = v.parse().map_err(|_| format!("invalid port {v}"))?,
            "--data" => data = v.into(),
            "--adopt" => adopt = v.into(),
            "--device" => name = v.clone(),
            _ => return Err(format!("unknown option {k}")),
        }
    }
    std::fs::create_dir_all(&data).map_err(|e| format!("{}: {e}", data.display()))?;
    if backup::adopt(&adopt, &data)? {
        println!("sounds and library brought from {}", adopt.display());
    }
    std::fs::create_dir_all(data.join("library")).map_err(|e| e.to_string())?;
    if !rt::lock_memory() {
        eprintln!("warning: memory is not locked");
    }
    let (engine, controls) = silent_engine()?;
    controls.silence.store(mute, Relaxed);
    let (block, periods) = saved_buffer(&data);
    let config = device::Config {
        name,
        block,
        periods,
    };
    let (device, audio) = device::spawn(engine, config, false).map_err(|e| e.to_string())?;
    let app = Arc::new(App {
        cloud: Mutex::new(Cloud::new(&data)),
        amp: Mutex::new(Amp::new(data, controls, device.clone())),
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
    while !stop.load(Relaxed) {
        std::thread::sleep(Duration::from_millis(50));
        lock(&app.amp).tick();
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
