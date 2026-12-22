//! The amplifier as its controls see it: sounds, library and settings.
use crate::chain::{Controls, Engine, Rig, RigControls};
use crate::device::Device;
use crate::store::{Sound, State, MAX_SOUNDS};
use crate::{ir::Cabinet, nam::Capture, nam::Size, wav};
use serde_json::{json, Value};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;

pub struct Library(PathBuf);
impl Library {
    pub fn new(root: PathBuf) -> Self {
        Self(root)
    }
    /// Only files inside the library, however the name is written.
    fn find(&self, name: &str) -> Result<PathBuf, String> {
        let wrong = || format!("no está en la biblioteca: {name}");
        if !Path::new(name)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
        {
            return Err(wrong());
        }
        let root = self
            .0
            .canonicalize()
            .map_err(|_| "no se encuentra la biblioteca".to_string())?;
        let path = root.join(name).canonicalize().map_err(|_| wrong())?;
        if path.starts_with(&root) && path.is_file() {
            Ok(path)
        } else {
            Err(wrong())
        }
    }
    /// Captures and IRs, as sorted paths inside the library.
    pub fn list(&self) -> Value {
        fn walk(dir: &Path, root: &Path, depth: u32, nam: &mut Vec<String>, wav: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let (path, kind) = (e.path(), e.file_type());
                if kind.as_ref().is_ok_and(|k| k.is_dir()) && depth < 12 {
                    walk(&path, root, depth + 1, nam, wav);
                } else if kind.is_ok_and(|k| k.is_file()) {
                    let ext = path
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("")
                        .to_lowercase();
                    let list = match ext.as_str() {
                        "nam" => &mut *nam,
                        "wav" => &mut *wav,
                        _ => continue,
                    };
                    list.extend(
                        path.strip_prefix(root)
                            .ok()
                            .and_then(Path::to_str)
                            .map(String::from),
                    );
                }
            }
        }
        let (mut nam, mut wav) = (vec![], vec![]);
        walk(&self.0, &self.0, 0, &mut nam, &mut wav);
        nam.sort();
        wav.sort();
        json!({"nam": nam, "ir": wav})
    }
}

pub struct Amp {
    pub state: State,
    pub controls: Arc<Controls>,
    pub library: Arc<Library>,
    pub device: Option<Arc<Device>>,
    rig: Arc<RigControls>,
    block: usize,
    /// Raised by every change, so that the saver knows.
    pub revision: u64,
    /// Why the sound in use is not the one that was asked for.
    pub warning: String,
}

fn build(
    library: &Library,
    s: &Sound,
    block: usize,
) -> Result<(Box<Rig>, Arc<RigControls>), String> {
    let short = |e: String| e.rsplit('/').next().unwrap_or("").to_string();
    let nam = |name: &str| -> Result<Option<Capture>, String> {
        if name.is_empty() {
            return Ok(None);
        }
        Capture::load(&library.find(name)?, Size::Full)
            .map(Some)
            .map_err(short)
    };
    let cab = if s.ir.is_empty() {
        None
    } else {
        Some(
            wav::load_ir(&library.find(&s.ir)?)
                .and_then(|ir| Cabinet::new(&ir, block))
                .map_err(short)?,
        )
    };
    let c = Arc::new(RigControls::default());
    apply(&c, s);
    Ok((
        Box::new(Rig::new(nam(&s.pedal)?, nam(&s.amp)?, cab, c.clone())),
        c,
    ))
}

fn apply(c: &RigControls, s: &Sound) {
    c.pedal_on.store(s.pedal_on, Relaxed);
    c.input_db.set(s.input_db);
    c.pedal_db.set(s.pedal_db);
    c.level_db.set(s.level_db);
}

impl Amp {
    /// Always gives an amplifier. If the last sound cannot be loaded another
    /// one is used, and if none can, it stays silent and says why.
    pub fn new(mut state: State, library: Library, block: usize) -> (Self, Engine) {
        let mut warning = String::new();
        let order = (0..state.sounds.len()).map(|i| (state.current + i) % state.sounds.len());
        let mut found = None;
        for i in order {
            match build(&library, &state.sounds[i], block) {
                Ok(rig) => {
                    found = Some((i, rig));
                    break;
                }
                Err(e) if warning.is_empty() => warning = e,
                Err(_) => {}
            }
        }
        let silent = found.is_none();
        let (rig, rig_controls) = match found {
            Some((i, rig)) => {
                state.current = i;
                rig
            }
            None => {
                let c = Arc::new(RigControls::default());
                (Box::new(Rig::new(None, None, None, c.clone())), c)
            }
        };
        let (engine, controls) = Engine::new(rig, state.volume_db);
        controls.mute.store(silent, Relaxed);
        let amp = Self {
            state,
            controls,
            library: Arc::new(library),
            device: None,
            rig: rig_controls,
            block,
            revision: 0,
            warning,
        };
        amp.apply_globals();
        (amp, engine)
    }

    fn apply_globals(&self) {
        self.controls.volume_db.set(self.state.volume_db);
        self.controls.gate_db.set(self.state.gate_db);
        self.controls.gate_on.store(self.state.gate_on, Relaxed);
    }
    fn play(&mut self, (rig, controls): (Box<Rig>, Arc<RigControls>)) {
        self.controls.change(rig);
        self.controls.mute.store(false, Relaxed);
        self.rig = controls;
        self.warning.clear();
        self.revision += 1;
    }
    fn position(&self, v: &Value) -> Result<usize, String> {
        let id = v["id"].as_u64();
        let found = self.state.sounds.iter().position(|s| Some(s.id) == id);
        found.ok_or_else(|| "ese sonido ya no existe".into())
    }

    pub fn select(&mut self, position: usize) -> Result<(), String> {
        let rig = build(&self.library, &self.state.sounds[position], self.block)?;
        self.state.current = position;
        self.play(rig);
        Ok(())
    }
    /// The next sound that can be loaded, going round.
    pub fn advance(&mut self) -> Result<(), String> {
        let n = self.state.sounds.len();
        let mut error = None;
        for i in 1..=n {
            match self.select((self.state.current + i) % n) {
                Ok(()) => return Ok(()),
                Err(e) => error = error.or(Some(e)),
            }
        }
        Err(error.unwrap_or_default())
    }
    pub fn stomp(&mut self) {
        let s = &mut self.state.sounds[self.state.current];
        s.pedal_on = !s.pedal_on;
        apply(&self.rig, s);
        self.revision += 1;
    }

    /// Requests from the web page.
    pub fn command(&mut self, name: &str, v: &Value) -> Result<(), String> {
        match name {
            "select" => return self.select(self.position(v)?),
            "next" => return self.advance(),
            "stomp" => self.stomp(),
            "global" => {
                self.state.merge_globals(v);
                self.apply_globals();
            }
            "sound" => {
                let i = self.position(v)?;
                let old = &self.state.sounds[i];
                let mut new = old.clone();
                new.merge(v);
                let files = |s: &Sound| (s.amp.clone(), s.pedal.clone(), s.ir.clone());
                if files(&new) != files(old) {
                    // Load before accepting: a bad file changes nothing.
                    let rig = build(&self.library, &new, self.block)?;
                    if i == self.state.current {
                        self.play(rig);
                    }
                } else if i == self.state.current {
                    apply(&self.rig, &new);
                }
                self.state.sounds[i] = new;
            }
            "add" => {
                if self.state.sounds.len() >= MAX_SOUNDS {
                    return Err(format!("no caben más de {MAX_SOUNDS} sonidos"));
                }
                let mut s = self.state.sounds[self.position(v)?].clone();
                s.id = self.state.sounds.iter().map(|s| s.id).max().unwrap_or(0) + 1;
                s.name = format!("{} (copia)", s.name.chars().take(50).collect::<String>());
                self.state.sounds.push(s);
                return self.select(self.state.sounds.len() - 1);
            }
            "move" => {
                let i = self.position(v)?;
                let to = if v["up"] == true {
                    i.checked_sub(1)
                } else {
                    Some(i + 1)
                };
                let Some(to) = to.filter(|&t| t < self.state.sounds.len()) else {
                    return Ok(());
                };
                self.state.sounds.swap(i, to);
                if self.state.current == i {
                    self.state.current = to;
                } else if self.state.current == to {
                    self.state.current = i;
                }
            }
            "delete" => {
                let i = self.position(v)?;
                if self.state.sounds.len() == 1 {
                    return Err("tiene que quedar al menos un sonido".into());
                }
                if i == self.state.current {
                    self.advance()?;
                    if i == self.state.current {
                        return Err("los demás sonidos no se pueden cargar".into());
                    }
                }
                self.state.sounds.remove(i);
                if self.state.current > i {
                    self.state.current -= 1;
                }
            }
            _ => return Err("orden desconocida".into()),
        }
        self.revision += 1;
        Ok(())
    }

    pub fn status(&self) -> Value {
        let db = |v: f32| (20.0 * v.max(1e-5).log10()).round();
        let mut v = self.state.json();
        let (input, output) = self.controls.peaks();
        v["in_db"] = db(input).into();
        v["out_db"] = db(output).into();
        v["rounded"] = self.controls.rounded.load(Relaxed).into();
        v["faults"] = self.controls.faults.load(Relaxed).into();
        v["gate_open"] = self.controls.gate_open.load(Relaxed).into();
        v["warning"] = self.warning.clone().into();
        if let Some(d) = &self.device {
            v["on"] = d.on.load(Relaxed).into();
            v["running"] = d.running.load(Relaxed).into();
            v["realtime"] = d.realtime.load(Relaxed).into();
            v["xruns"] = d.xruns.load(Relaxed).into();
            v["slowest_us"] = d.slowest_us.swap(0, Relaxed).into();
            v["buffer"] = json!([self.block, d.periods.load(Relaxed)]);
            v["error"] = d
                .error
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone()
                .into();
        }
        v
    }

    /// What the scripts of the Pisound button expect. They were written for the
    /// previous SUTGE and work with both.
    pub fn button_status(&self) -> Value {
        let running = self.device.as_ref().is_some_and(|d| d.on.load(Relaxed));
        let now = (self.state.current + 1).to_string();
        let presets: serde_json::Map<_, _> = self
            .state
            .sounds
            .iter()
            .zip(1..)
            .map(|(s, i)| {
                (
                    i.to_string(),
                    json!({"nam1_enabled": s.pedal_on, "stomp_target": "nam1", "pedals": []}),
                )
            })
            .collect();
        json!({"running": running, "active": running.then_some(&now), "settings": {"last": now}, "presets": presets})
    }
}
