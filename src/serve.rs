//! `sutge serve`: the whole amplifier as an appliance.
use crate::amp::{Amp, Library};
use crate::http::{self, Request, Response};
use crate::store::{self, Sound, State};
use crate::{device, rt};
use serde_json::Value;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const PAGE: &str = include_str!("web.html");

fn lock(amp: &Mutex<Amp>) -> MutexGuard<'_, Amp> {
    // A request that panicked must not take the controls away from the rest.
    amp.lock().unwrap_or_else(|e| e.into_inner())
}

/// First sounds, for an empty memory. Those whose files are missing are left out.
fn first_sounds(library: &std::path::Path) -> Vec<Sound> {
    const PEDAL: &str = "Pedals/Amalgam Pedal Set I/PEDAL IBNZ 808 Drive BAL.nam";
    const OPEN: &str = "IRs/York Audio/FTWN 212 D120/Mixes/YA FTWN 212 D120 Mix 01.wav";
    const CLOSED: &str = "IRs/York Audio/ORNG 412 V30/Mixes/YA ORNG 412 V30 Mix 09.wav";
    let a2 = "Amps/Amalgam Audio/A2";
    let list = [
        (
            "Limpio",
            format!("{a2}/Fender Super Reverb 1965 A2/FNDR BFSR VB Clean2 WRM DI.nam"),
            OPEN,
        ),
        (
            "Al borde",
            format!("{a2}/VOX AC30 Top Boost 1964/VX TB30 BR Edge0 BAL DI.nam"),
            OPEN,
        ),
        (
            "Crunch",
            format!("{a2}/VOX AC30 Top Boost 1964/VX TB30 BR Crunch2 SCP DI.nam"),
            CLOSED,
        ),
        (
            "Saturado",
            "Amps/Amalgam Audio/A1/Orange Rockerverb 100 2003/ORNG RV100 OD Dimed BAL DI.nam"
                .into(),
            CLOSED,
        ),
    ];
    let there = |p: &str| library.join(p).is_file();
    list.into_iter()
        .filter(|(_, amp, ir)| there(amp) && there(ir))
        .map(|(name, amp, ir)| Sound {
            name: name.into(),
            amp,
            ir: ir.into(),
            pedal: if there(PEDAL) {
                PEDAL.into()
            } else {
                String::new()
            },
            pedal_on: false,
            ..Default::default()
        })
        .collect()
}

fn handle(amp: &Mutex<Amp>, q: Request) -> Response {
    let ok = |v: &Value| Response::json(200, v);
    let Some(name) = q.path.strip_prefix("/api/") else {
        return match (q.path.as_str(), q.post) {
            ("/", false) => Response {
                status: 200,
                kind: "text/html; charset=utf-8",
                body: PAGE.into(),
            },
            _ => Response::error(404, "no existe"),
        };
    };
    if !q.post {
        return match name {
            "status" => ok(&lock(amp).status()),
            "button-status" => ok(&lock(amp).button_status()),
            "library" => {
                let library = lock(amp).library.clone();
                ok(&library.list())
            }
            _ => Response::error(404, "no existe"),
        };
    }
    let body = if q.body.is_empty() {
        Ok(Value::Null)
    } else {
        serde_json::from_slice(&q.body)
    };
    let Ok(body) = body else {
        return Response::error(400, "petición incorrecta");
    };
    let mut a = lock(amp);
    // The button and the web share these; its scripts expect their own answer.
    let button = body.is_null();
    let result = match name {
        "audio-toggle" => {
            if let Some(d) = &a.device {
                d.on.fetch_xor(true, Relaxed);
            }
            Ok(())
        }
        "poweroff" => {
            let done = std::process::Command::new("sudo")
                .args(["-n", "/usr/bin/systemctl", "--no-block", "poweroff"])
                .status();
            if done.is_ok_and(|s| s.success()) {
                Ok(())
            } else {
                Err("no se ha podido apagar".into())
            }
        }
        _ => a.command(name, &body),
    };
    match result {
        Ok(()) if button => ok(&a.button_status()),
        Ok(()) => ok(&a.status()),
        Err(e) => Response::error(409, &e),
    }
}

pub fn run(args: &[String], stop: &AtomicBool) -> Result<(), String> {
    let home =
        PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set")?).join(".local/share");
    let (mut data, mut library) = (home.join("sutge-amp"), home.join("sutge/library"));
    let (mut port, mut mute) = (8080u16, false);
    let mut config = device::Config {
        name: "hw:CARD=pisound,DEV=0".into(),
        block: 32,
        periods: 4,
    };
    let mut it = args.iter();
    while let Some(k) = it.next() {
        if k == "--mute" {
            mute = true;
            continue;
        }
        let v = it.next().ok_or(format!("missing value for {k}"))?;
        let number = || {
            v.parse::<u16>()
                .map_err(|_| format!("invalid value for {k}: {v}"))
        };
        match k.as_str() {
            "--port" => port = number()?,
            "--data" => data = v.into(),
            "--library" => library = v.into(),
            "--device" => config.name = v.clone(),
            "--block" => config.block = number()? as usize,
            "--periods" => config.periods = number()? as usize,
            _ => return Err(format!("unknown option {k}")),
        }
    }
    if ![16, 32, 64].contains(&config.block) || !(2..=8).contains(&config.periods) {
        return Err("block must be 16, 32 or 64, and periods 2 to 8".into());
    }
    std::fs::create_dir_all(&data).map_err(|e| format!("{}: {e}", data.display()))?;
    let file = data.join("state.json");
    let state = store::load(&file).unwrap_or_else(|| State::new(first_sounds(&library)));
    let (mut amp, engine) = Amp::new(state, Library::new(library), config.block);
    if mute {
        amp.controls.silence.store(true, Relaxed);
    }
    if !rt::lock_memory() {
        eprintln!("warning: memory is not locked");
    }
    let (device, audio) = device::spawn(engine, config, true).map_err(|e| e.to_string())?;
    amp.device = Some(device.clone());
    let controls = amp.controls.clone();
    let amp = Arc::new(Mutex::new(amp));

    // The web comes last and may fail: the guitar sounds without it.
    let shared = amp.clone();
    std::thread::Builder::new()
        .name("web".into())
        .spawn(move || {
            let name = std::fs::read_to_string("/etc/hostname")
                .unwrap_or_default()
                .trim()
                .to_string();
            loop {
                match TcpListener::bind(("0.0.0.0", port)) {
                    Ok(l) => {
                        println!("http://{name}.local:{port}");
                        http::serve(l, name.clone(), {
                            let amp = shared.clone();
                            move |q| handle(&amp, q)
                        });
                    }
                    Err(e) => eprintln!("web: port {port}: {e}"),
                }
                std::thread::sleep(Duration::from_secs(3));
            }
        })
        .map_err(|e| e.to_string())?;

    let (mut saved, mut seen, mut changed) = (0, 0, Instant::now());
    let (mut beat, mut alive) = (0, Instant::now());
    while !stop.load(Relaxed) {
        std::thread::sleep(Duration::from_millis(50));
        controls.collect();
        let revision = lock(&amp).revision;
        if revision != seen {
            (seen, changed) = (revision, Instant::now());
        }
        // Wait for a quiet second, so a moving slider is saved once.
        if saved != seen && changed.elapsed() > Duration::from_secs(1) {
            let state = lock(&amp).state.clone();
            match store::save(&file, &state) {
                Ok(()) => saved = seen,
                Err(e) => {
                    eprintln!("state: {e}");
                    changed = Instant::now() + Duration::from_secs(10);
                }
            }
        }
        // systemd starts us again: better a one-second gap than silence.
        let now = device.beat.load(Relaxed);
        if now != beat {
            (beat, alive) = (now, Instant::now());
        } else if audio.is_finished() || alive.elapsed() > Duration::from_secs(10) {
            return Err("the audio thread has stopped".into());
        }
    }
    let amp = lock(&amp);
    if amp.revision != saved {
        store::save(&file, &amp.state).map_err(|e| format!("state: {e}"))?;
    }
    // Fade out before leaving.
    device.on.store(false, Relaxed);
    let limit = Instant::now() + Duration::from_millis(500);
    while device.running.load(Relaxed) && Instant::now() < limit {
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}
