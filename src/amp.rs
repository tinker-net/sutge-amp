//! The amplifier as its controls see it: four sounds, a library and an engine.
use crate::device::{Config, Device, BLOCKS};
use crate::dial::Dial;
use crate::dsp::metronome;
use crate::engine::{Controls, Engine};
use crate::library::{is, renamed, Library};
use crate::preset::{Knobs, Preset};
use crate::{assets, disk, rig::Rig};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const SLOTS: usize = 4;
/// Scenes that one preset may have.
pub const SCENES: usize = 4;
pub const MAX_PICTURE: usize = 2 << 20;
/// Drawings that the page makes by itself, without a picture.
const DRAWN: &[&str] = &[
    "blackface",
    "silverface",
    "tweed",
    "vox",
    "orange",
    "plexi",
    "matchless",
    "dumble",
    "hiewatt",
    "boutique",
    "generic",
    "mesa",
    "gibson",
    "pedal",
    "rat",
    "ts808",
    "centaur",
    "bluesbreaker",
    "tonebender",
    "bigmuff",
    "ramshead",
    "kingsleypage",
    "twinbender",
    "octavio",
    "morningglory",
    "distortionplus",
];

/// Other versions of one preset: a clean, a crunch, a solo. Each is a whole
/// sound. None at all, or two or more; the one in use is also in `presets`.
#[derive(Clone, Default)]
struct Scenes {
    list: Vec<Preset>,
    at: usize,
}
impl Scenes {
    /// From what is saved beside the preset. A damaged scene is left out, and
    /// the one in use is always what the preset says.
    fn load(v: &Value, now: &Preset) -> Self {
        let saved = v["scenes"].as_array().map_or(&[][..], Vec::as_slice);
        let at = v["scene"].as_u64().unwrap_or(0) as usize;
        let mut s = Self::default();
        for (i, v) in saved.iter().enumerate().take(SCENES) {
            if i == at {
                s.at = s.list.len();
                s.list.push(now.clone());
            } else if let Ok(p) = Preset::parse(v) {
                s.list.push(p);
            }
        }
        if at >= saved.len().min(SCENES) || s.list.len() < 2 {
            s = Self::default();
        }
        s
    }
}

/// What has to be written to disk after a quiet second.
#[derive(Default)]
struct Unsaved {
    presets: bool,
    settings: bool,
    since: Option<Instant>,
}

/// Knobs still for this long: time to find MASTER again.
const STILL: Duration = Duration::from_millis(500);
fn rounded(m: [f32; 2]) -> [f64; 2] {
    m.map(|v| (v as f64 * 1e6).round() / 1e6)
}
/// A sound whose MASTER has to be found again.
pub struct Retune {
    slot: usize,
    preset: Preset,
    files: BTreeMap<String, PathBuf>,
}
impl Retune {
    pub fn find(&self) -> Option<[f64; 2]> {
        let file = |f: &str| self.files.get(f).cloned().ok_or("no file".to_string());
        let (mut rig, _) = Rig::build(&self.preset, &file).ok()?;
        rig.even_master().map(rounded)
    }
}

pub struct Amp {
    pub data: PathBuf,
    pub library: Library,
    pub controls: Arc<Controls>,
    pub device: Arc<Device>,
    presets: Vec<Preset>,
    scenes: Vec<Scenes>,
    config: Config,
    /// Slot in use, or the one that will sound when the audio is turned on.
    last: usize,
    favorites: BTreeSet<String>,
    /// Chosen lately, the last one first.
    recent: Vec<String>,
    appearance: BTreeMap<String, String>,
    metronome: metronome::Settings,
    /// While tuning: whether to go back to playing afterwards.
    tuner: Option<bool>,
    /// Structure of the rig in the engine, and its knobs.
    loaded: Option<(String, Arc<Dial<Knobs>>)>,
    button_revision: u64,
    instance: String,
    /// When the knobs of each sound last turned, until its MASTER is found.
    turned: [Option<Instant>; SLOTS],
    unsaved: Unsaved,
    signal: Value,
    signal_at: Instant,
    /// When it was measured, nanoseconds worked until then, and the result.
    cpu: (Option<(Instant, u64)>, Option<f64>),
}

fn slot_name(i: usize) -> String {
    (i + 1).to_string()
}
fn slot(v: &Value) -> Result<usize, String> {
    let n: usize = v.as_str().and_then(|s| s.parse().ok()).unwrap_or(0);
    if (1..=SLOTS).contains(&n) {
        Ok(n - 1)
    } else {
        Err("Invalid preset".into())
    }
}
fn string<'a>(v: &'a Value, key: &str) -> Result<&'a str, String> {
    v[key].as_str().ok_or_else(|| format!("Missing {key}"))
}
/// An automatic MASTER does not count: nobody is editing it.
fn revision(p: &Preset) -> String {
    let mut h = DefaultHasher::new();
    let mut p = p.clone();
    if p.master_auto == Some(true) {
        (p.output, p.masters) = (0.0, None);
    }
    json!(p).to_string().hash(&mut h);
    format!("{:016x}", h.finish())
}
fn picture_name(key: &str) -> bool {
    let ok = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    !key.is_empty()
        && key.len() <= 80
        && key != "auto"
        && ok(key.as_bytes()[0])
        && key.bytes().all(|b| ok(b) || b == b'-' || b == b'_')
}

/// Captures and cabinets remembered as recent.
const RECENT: usize = 60;
/// Memory of the amplifier, as it was saved.
struct Memory {
    presets: Vec<Preset>,
    scenes: Vec<Scenes>,
    last: usize,
    block: usize,
    periods: usize,
    favorites: BTreeSet<String>,
    /// Chosen lately, the last one first.
    recent: Vec<String>,
    appearance: BTreeMap<String, String>,
}
impl Memory {
    fn load(data: &Path) -> Self {
        // One bad sound must not take the other three with it.
        let presets = disk::load(&data.join("presets.json"), |v| {
            v.as_object()?;
            Some(
                (0..SLOTS)
                    .map(|i| {
                        let v = &v[slot_name(i)];
                        let p = Preset::parse(v).unwrap_or_default();
                        let s = Scenes::load(v, &p);
                        (p, s)
                    })
                    .unzip(),
            )
        });
        let (presets, scenes) = presets.unwrap_or_else(|| {
            (
                vec![Preset::default(); SLOTS],
                vec![Scenes::default(); SLOTS],
            )
        });
        let s = disk::load(&data.join("settings.json"), |v| {
            v.as_object().map(|_| v.clone())
        })
        .unwrap_or(Value::Null);
        let size = |key: &str| s[key].as_u64().unwrap_or(0) as usize;
        let or = |v: usize, good: bool, other: usize| if good { v } else { other };
        Self {
            presets,
            scenes,
            last: slot(&s["last"]).unwrap_or(0),
            block: or(size("buffer"), BLOCKS.contains(&size("buffer")), 64),
            periods: or(size("periods"), (2..=4).contains(&size("periods")), 3),
            recent: disk::load(&data.join("recent.json"), |v| {
                serde_json::from_value(v.clone()).ok()
            })
            .unwrap_or_default(),
            favorites: disk::load(&data.join("favorites.json"), |v| {
                serde_json::from_value(v.clone()).ok()
            })
            .unwrap_or_default(),
            appearance: disk::load(&data.join("appearance.json"), |v| {
                serde_json::from_value(v.clone()).ok()
            })
            .unwrap_or_default(),
        }
    }
}

/// An engine without any sound loaded, and what it takes to start it.
pub fn silent_engine() -> Result<(Engine, Arc<Controls>), String> {
    let none = |_: &str| Err("no file".to_string());
    let (rig, _) = Rig::build(&Preset::default(), &none)?;
    Ok(Engine::new(rig))
}
/// The buffer kept in the memory at `data`.
pub fn saved_buffer(data: &Path) -> (usize, usize) {
    let m = Memory::load(data);
    (m.block, m.periods)
}

impl Amp {
    pub fn new(data: PathBuf, controls: Arc<Controls>, device: Arc<Device>) -> Self {
        let m = Memory::load(&data);
        let mut config = device
            .config
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        (config.block, config.periods) = (m.block, m.periods);
        let since = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        Self {
            library: Library::new(data.join("library")),
            data,
            controls,
            device,
            presets: m.presets,
            scenes: m.scenes,
            config,
            last: m.last,
            favorites: m.favorites,
            recent: m.recent,
            appearance: m.appearance,
            metronome: Default::default(),
            tuner: None,
            loaded: None,
            button_revision: 0,
            instance: format!("{:x}{:x}", since.as_nanos(), std::process::id()),
            turned: [None; SLOTS],
            unsaved: Default::default(),
            signal: Value::Null,
            signal_at: Instant::now(),
            cpu: (None, None),
        }
    }
    /// Read the memory again, after a backup has replaced it.
    pub fn reload(&mut self) {
        let (controls, device) = (self.controls.clone(), self.device.clone());
        *self = Self::new(std::mem::take(&mut self.data), controls, device);
        *self.device.config.lock().unwrap_or_else(|e| e.into_inner()) = self.config.clone();
    }

    // ---- Audio on and off ----

    pub fn on(&self) -> bool {
        self.device.on.load(Relaxed)
    }
    fn active(&self) -> Option<usize> {
        (self.on() && self.tuner.is_none()).then_some(self.last)
    }
    fn wait(&self, limit: Duration, done: impl Fn() -> bool) -> bool {
        let until = Instant::now() + limit;
        while !done() {
            if Instant::now() > until {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        true
    }
    pub fn error(&self) -> String {
        let e = self.device.error.lock();
        e.unwrap_or_else(|e| e.into_inner()).clone()
    }
    fn open(&self) -> Result<(), String> {
        let d = &self.device;
        d.on.store(true, Relaxed);
        self.wait(Duration::from_secs(4), || {
            d.running.load(Relaxed) || !self.error().is_empty()
        });
        if d.running.load(Relaxed) {
            return Ok(());
        }
        let e = self.error();
        d.on.store(false, Relaxed);
        Err(if e.is_empty() {
            "The sound card did not start".into()
        } else {
            e
        })
    }
    fn close(&self) {
        self.device.on.store(false, Relaxed);
        self.wait(Duration::from_secs(2), || {
            !self.device.running.load(Relaxed)
        });
    }
    pub fn stop(&mut self) {
        self.metronome.on = false;
        self.controls.metronome.set(self.metronome);
        self.close();
        self.end_tuner();
    }
    fn end_tuner(&mut self) {
        self.tuner = None;
        self.controls.tuner.store(false, Relaxed);
    }

    /// Give the engine this sound. When only knobs differ nothing is loaded.
    fn play(&mut self, p: &Preset) -> Result<(), String> {
        let structure = p.structure();
        if let Some((s, dial)) = &self.loaded {
            if *s == structure {
                dial.set(p.knobs());
                return Ok(());
            }
        }
        let library = &self.library;
        let (rig, dial) = Rig::build(p, &|name| library.file(name))?;
        self.controls.change(rig);
        self.loaded = Some((structure, dial));
        Ok(())
    }
    fn remember(&mut self, i: usize, p: Preset) {
        if self.presets[i] != p {
            self.presets[i] = p;
            self.unsaved.presets = true;
        }
        self.keep_scene(i);
        if self.last != i {
            self.last = i;
            self.unsaved.settings = true;
        }
        self.unsaved.since = Some(Instant::now());
    }
    /// The scene in use is always the preset as it is now.
    fn keep_scene(&mut self, i: usize) {
        let s = &mut self.scenes[i];
        if let Some(p) = s.list.get_mut(s.at) {
            p.clone_from(&self.presets[i]);
        }
    }
    /// Play another scene of a preset. If it cannot be loaded nothing changes.
    fn scene(&mut self, i: usize, to: usize) -> Result<(), String> {
        let from = self.scenes[i].at;
        let p = self.scenes[i].list.get(to).ok_or("Invalid scene")?.clone();
        // Left while its MASTER was still to be found: it is found on return.
        if to != from && self.turned[i].take().is_some() {
            self.scenes[i].list[from].masters = None;
        }
        self.scenes[i].at = to;
        let done = if p.master_auto == Some(true) && p.masters.is_none() {
            self.edit(i, p)
        } else {
            self.set(i, p)
        };
        match done {
            Ok(()) => {
                self.unsaved.presets = true;
                self.button_revision += 1;
            }
            Err(_) => self.scenes[i].at = from,
        }
        done
    }
    /// With an automatic MASTER, finds it when the sound is another one. When
    /// only knobs have turned it is found again a moment later: see `retune`.
    fn even(&mut self, i: usize, mut p: Preset) -> Result<Preset, String> {
        if p.master_auto != Some(true) || !p.sounds() {
            p.masters = None;
            return Ok(p);
        }
        let old = &self.presets[i];
        let same = old.master_auto == p.master_auto && old.structure() == p.structure();
        if let Some(m) = old.masters.filter(|_| same) {
            if old.loudness() != p.loudness() {
                self.turned[i] = Some(Instant::now());
            }
            p.set_masters(m);
            return Ok(p);
        }
        let library = &self.library;
        let (mut rig, dial) = Rig::build(&p, &|name| library.file(name))?;
        if let Some(m) = rig.even_master() {
            p.set_masters(rounded(m));
            rig.set_knobs(p.knobs());
        }
        self.turned[i] = None;
        if self.on() {
            dial.set(p.knobs());
            self.controls.change(rig);
            self.loaded = Some((p.structure(), dial));
        }
        Ok(p)
    }
    /// A sound whose knobs have turned and are now still, to find its MASTER
    /// again. That takes a while: do it without holding the amplifier.
    pub fn retune(&mut self) -> Option<Retune> {
        let still = |t: &Option<Instant>| t.is_some_and(|t| t.elapsed() > STILL);
        let slot = self.turned.iter().position(still)?;
        self.turned[slot] = None;
        let preset = self.presets[slot].clone();
        let files = preset.files().into_iter();
        let files = files.filter_map(|f| self.library.file(&f).ok().map(|path| (f, path)));
        Some(Retune {
            slot,
            files: files.collect(),
            preset,
        })
    }
    /// Use what was found, unless the sound is no longer that one.
    pub fn retuned(&mut self, r: &Retune, m: [f64; 2]) {
        // The scene may have been left meanwhile: it is still the one it was.
        for p in &mut self.scenes[r.slot].list {
            if p.masters.is_some() && p.loudness() == r.preset.loudness() {
                p.set_masters(m);
                self.unsaved.presets = true;
                self.unsaved.since = Some(Instant::now());
            }
        }
        let mut p = self.presets[r.slot].clone();
        if p.masters.is_none() || p.loudness() != r.preset.loudness() || p.masters == Some(m) {
            return;
        }
        p.set_masters(m);
        if let Some((s, dial)) = &self.loaded {
            if r.slot == self.last && *s == p.structure() {
                dial.set(p.knobs());
            }
        }
        self.presets[r.slot] = p;
        self.keep_scene(r.slot);
        self.unsaved.presets = true;
        self.unsaved.since = Some(Instant::now());
        self.button_revision += 1;
    }
    /// Change a sound and make it the one in use. If it cannot be loaded
    /// nothing changes: neither what is heard nor what is saved.
    fn edit(&mut self, i: usize, p: Preset) -> Result<(), String> {
        let known = self.presets[i].files();
        for f in p.files() {
            if !known.contains(&f) {
                self.library.file(&f)?;
            }
        }
        let p = self.even(i, p)?;
        self.set(i, p)
    }
    fn set(&mut self, i: usize, p: Preset) -> Result<(), String> {
        if self.on() {
            self.play(&p)?;
        }
        self.remember(i, p);
        Ok(())
    }
    fn start(&mut self) -> Result<(), String> {
        let p = self.even(self.last, self.presets[self.last].clone())?;
        self.play(&p)?;
        self.remember(self.last, p);
        self.end_tuner();
        if self.on() {
            Ok(())
        } else {
            self.open()
        }
    }

    // ---- The button ----

    pub fn button(&mut self, action: &str) -> Result<(), String> {
        match action {
            "stomp" => {
                let mut p = self.presets[self.last].clone();
                let (model, on) = p.stomp();
                if model.is_empty() {
                    return Err("Select a capture for the assigned Stomp pedal first".into());
                }
                p.set_stomp(!on);
                self.edit(self.last, p)?;
            }
            "next" => {
                let i = (self.last + 1) % SLOTS;
                self.edit(i, self.presets[i].clone())?;
            }
            _ if self.on() => self.stop(),
            _ => self.start()?,
        }
        self.button_revision += 1;
        Ok(())
    }

    // ---- The page ----

    /// Whether the page was looking at the current version of the sound.
    pub fn is_current(&self, v: &Value) -> Result<bool, String> {
        let i = slot(&v["slot"])?;
        Ok(v["revision"] == revision(&self.presets[i]).as_str())
    }

    pub fn command(&mut self, name: &str, v: &Value) -> Result<(), String> {
        match name {
            // Back to a sound as it was, MASTER included.
            "edit" if v["exact"] == true => {
                let (i, p) = (slot(&v["slot"])?, Preset::parse(&v["preset"])?);
                if p.master_auto == Some(true) && p.masters.is_none() {
                    self.edit(i, p)?
                } else {
                    self.set(i, p)?
                }
            }
            "edit" | "save" => self.edit(slot(&v["slot"])?, Preset::parse(&v["preset"])?)?,
            "apply" => {
                self.edit(slot(&v["slot"])?, Preset::parse(&v["preset"])?)?;
                self.start()?;
            }
            "controls" => {
                let i = slot(&v["slot"])?;
                if self.active() != Some(i) {
                    return Err("Select the running preset first".into());
                }
                let mut now = json!(self.presets[i]);
                let changes = v["controls"].as_object().ok_or("Missing controls")?;
                for (k, v) in changes {
                    now[k] = v.clone();
                }
                if changes.contains_key("output") {
                    now["master_auto"] = false.into();
                }
                self.edit(i, Preset::parse(&now)?)?;
            }
            // Another scene, a new one like the one in use, or one less.
            "scene" => {
                let i = slot(&v["slot"])?;
                let at = v["at"].as_u64().map(|n| n as usize);
                let count = self.scenes[i].list.len();
                match v["do"].as_str() {
                    Some("add") => {
                        if count == SCENES {
                            return Err(format!("A preset has up to {SCENES} scenes"));
                        }
                        let p = self.presets[i].clone();
                        let list = &mut self.scenes[i].list;
                        if count == 0 {
                            list.push(p.clone());
                        }
                        list.push(p);
                        self.scenes[i].at = self.scenes[i].list.len() - 1;
                        self.unsaved.presets = true;
                        self.unsaved.since = Some(Instant::now());
                        self.button_revision += 1;
                    }
                    Some("remove") => {
                        let at = at.filter(|a| *a < count).ok_or("Invalid scene")?;
                        if at == self.scenes[i].at {
                            self.scene(i, if at == 0 { 1 } else { at - 1 })?;
                        }
                        let s = &mut self.scenes[i];
                        s.list.remove(at);
                        s.at -= (s.at > at) as usize;
                        if s.list.len() < 2 {
                            *s = Scenes::default();
                        }
                        self.unsaved.presets = true;
                        self.unsaved.since = Some(Instant::now());
                        self.button_revision += 1;
                    }
                    _ => self.scene(i, at.ok_or("Invalid scene")?)?,
                }
            }
            "stop" => self.stop(),
            "tuner" => match self.tuner {
                Some(true) => self.end_tuner(),
                Some(false) => self.stop(),
                None => {
                    let playing = self.on();
                    self.tuner = Some(playing);
                    self.controls.tuner.store(true, Relaxed);
                    if !playing {
                        if let Err(e) = self.open() {
                            self.end_tuner();
                            return Err(e);
                        }
                    }
                }
            },
            "metronome" => {
                let old = self.metronome;
                let get = |key: &str, old: u32, low: u64, high: u64| match &v[key] {
                    Value::Null => Ok(old),
                    v => v
                        .as_u64()
                        .filter(|n| (low..=high).contains(n))
                        .map(|n| n as u32)
                        .ok_or(format!("Invalid {key}")),
                };
                let new = metronome::Settings {
                    on: v["enabled"].as_bool().unwrap_or(old.on),
                    bpm: get("bpm", old.bpm, 30, 300)?,
                    beats: get("beats", old.beats, 1, 12)?,
                    volume: (v["volume"].as_f64().unwrap_or(old.volume as f64) as f32)
                        .clamp(0.0, 0.5),
                };
                if new.on && self.active().is_none() {
                    return Err("Turn Audio ON to hear the metronome".into());
                }
                self.metronome = new;
                self.controls.metronome.set(new);
            }
            "settings" => {
                let n = |k: &str| v[k].as_u64().unwrap_or(0) as usize;
                let (block, periods) = (n("buffer"), n("periods"));
                if !BLOCKS.contains(&block) || !(2..=4).contains(&periods) {
                    return Err("Invalid audio settings".into());
                }
                let old = self.config.clone();
                let new = Config {
                    block,
                    periods,
                    ..old.clone()
                };
                let on = self.on();
                if on {
                    self.close();
                }
                let put = |c: &Config| {
                    let place = self.device.config.lock();
                    *place.unwrap_or_else(|e| e.into_inner()) = c.clone()
                };
                put(&new);
                if on {
                    if let Err(e) = self.open() {
                        put(&old);
                        let _ = self.open();
                        return Err(e);
                    }
                }
                self.config = new;
                self.unsaved.settings = true;
                self.unsaved.since = Some(Instant::now());
            }
            "favorite" => {
                let path = string(v, "path")?;
                if v["enabled"].as_bool().ok_or("Invalid favorite")? {
                    self.library.file(path)?;
                    self.favorites.insert(path.into());
                } else {
                    self.favorites.remove(path);
                }
                self.save_file("favorites.json", json!(self.favorites))?;
            }
            "recent" => {
                let path = string(v, "path")?;
                self.library.file(path)?;
                self.recent.retain(|f| f != path);
                self.recent.insert(0, path.into());
                self.recent.truncate(RECENT);
                self.save_file("recent.json", json!(self.recent))?;
            }
            "appearance" => {
                let values = v["values"].as_object().ok_or("Invalid appearance map")?;
                let merge = v["merge"] == true;
                let mut new = self.appearance.clone();
                for (name, key) in values {
                    let key = key.as_str().unwrap_or("");
                    if key != "auto" && !DRAWN.contains(&key) && self.picture(key).is_none() {
                        return Err("Unknown artwork".into());
                    }
                    let there = is(name, "nam") && self.library.file(name).is_ok();
                    if !there && !merge {
                        return Err("Capture not found".into());
                    }
                    if there && !(merge && new.contains_key(name)) {
                        new.insert(name.clone(), key.into());
                    }
                }
                self.save_file("appearance.json", json!(new))?;
                self.appearance = new;
            }
            "folder" => self.library.create_folder(string(v, "path")?)?,
            "rename" => {
                let (old, kind) = (string(v, "path")?, string(v, "kind")?);
                let new = self.library.rename(old, string(v, "name")?, kind)?;
                self.follow(old, &new)?;
            }
            "move" => {
                let (old, kind) = (string(v, "path")?, string(v, "kind")?);
                let new = self.library.shift(old, string(v, "destination")?, kind)?;
                self.follow(old, &new)?;
            }
            "delete" => {
                let (path, kind) = (string(v, "path")?, string(v, "kind")?);
                let inside = |f: &str| renamed(f, path, "").is_some();
                let used: Vec<String> = (0..SLOTS)
                    .filter(|&i| {
                        let mut all = self.scenes[i].list.iter().chain([&self.presets[i]]);
                        all.any(|p| p.files().iter().any(|f| inside(f)))
                    })
                    .map(slot_name)
                    .collect();
                if !used.is_empty() {
                    return Err(format!(
                        "Used by preset(s) {}. Change those presets before removing this item.",
                        used.join(", ")
                    ));
                }
                self.library.delete(path, kind)?;
                self.favorites.retain(|f| !inside(f));
                self.recent.retain(|f| !inside(f));
                self.appearance.retain(|f, _| !inside(f));
                self.save_file("favorites.json", json!(self.favorites))?;
                self.save_file("recent.json", json!(self.recent))?;
                self.save_file("appearance.json", json!(self.appearance))?;
            }
            _ => return Err("Not found".into()),
        }
        Ok(())
    }
    /// Files moved: every mention of them moves too. What sounds goes on.
    fn follow(&mut self, old: &str, new: &str) -> Result<(), String> {
        let to = |f: &String| renamed(f, old, new).unwrap_or_else(|| f.clone());
        let before = self.presets[self.last].structure();
        let scenes = self.scenes.iter_mut().flat_map(|s| &mut s.list);
        for p in self.presets.iter_mut().chain(scenes) {
            p.files_mut().for_each(|f| *f = to(f));
        }
        if let Some((s, _)) = self.loaded.as_mut().filter(|(s, _)| *s == before) {
            *s = self.presets[self.last].structure();
        }
        self.favorites = self.favorites.iter().map(to).collect();
        self.recent = self.recent.iter().map(to).collect();
        self.appearance = std::mem::take(&mut self.appearance)
            .into_iter()
            .map(|(f, k)| (to(&f), k))
            .collect();
        self.unsaved.presets = true;
        self.save_now()?;
        self.save_file("favorites.json", json!(self.favorites))?;
        self.save_file("recent.json", json!(self.recent))?;
        self.save_file("appearance.json", json!(self.appearance))
    }

    // ---- Pictures ----

    pub fn picture(&self, key: &str) -> Option<Vec<u8>> {
        if !picture_name(key) {
            return None;
        }
        let own = self.data.join("amp-art").join(format!("{key}.webp"));
        if own.is_file() {
            return std::fs::read(own).ok();
        }
        let found = assets::ARTWORK.iter().find(|(k, _)| *k == key);
        found.map(|(_, b)| b.to_vec())
    }
    pub fn add_picture(&mut self, key: &str, b: &[u8]) -> Result<(), String> {
        let webp = b.len() > 20
            && b.len() <= MAX_PICTURE
            && b.starts_with(b"RIFF")
            && &b[8..15] == b"WEBPVP8";
        if !webp || !picture_name(key) {
            return Err("Expected a valid WebP picture".into());
        }
        let dir = self.data.join("amp-art");
        let new = dir.join(format!("{key}.part"));
        std::fs::create_dir_all(&dir)
            .and_then(|_| std::fs::write(&new, b))
            .and_then(|_| std::fs::rename(&new, dir.join(format!("{key}.webp"))))
            .map_err(|e| e.to_string())
    }
    /// Names with a version, so that browsers know when to load them again.
    pub fn pictures(&self) -> BTreeMap<String, String> {
        let built = assets::ARTWORK
            .iter()
            .map(|(k, b)| (k.to_string(), format!("builtin-{}", b.len())));
        let mut all: BTreeMap<_, _> = built.collect();
        let own = std::fs::read_dir(self.data.join("amp-art"));
        for e in own.into_iter().flatten().flatten() {
            let name = e.file_name().into_string().unwrap_or_default();
            let time = e.metadata().and_then(|m| m.modified()).ok();
            let time = time.and_then(|t| t.duration_since(UNIX_EPOCH).ok());
            if let (Some(k), Some(t)) = (name.strip_suffix(".webp"), time) {
                if picture_name(k) {
                    all.insert(k.into(), format!("local-{}", t.as_nanos()));
                }
            }
        }
        all
    }

    // ---- Memory ----

    fn save_file(&self, name: &str, v: Value) -> Result<(), String> {
        disk::save(&self.data.join(name), &v).map_err(|e| format!("{name}: {e}"))
    }
    /// Write what is pending. The files are small: it takes milliseconds.
    pub fn save_now(&mut self) -> Result<(), String> {
        if self.unsaved.presets {
            // Scenes go inside their preset: one file, written at once.
            let all = self.presets.iter().zip(&self.scenes).enumerate();
            let all = all.map(|(i, (p, s))| {
                let mut v = json!(p);
                if !s.list.is_empty() {
                    v["scenes"] = json!(s.list);
                    v["scene"] = s.at.into();
                }
                (slot_name(i), v)
            });
            let all: serde_json::Map<_, _> = all.collect();
            self.save_file("presets.json", all.into())?;
            self.unsaved.presets = false;
        }
        if self.unsaved.settings {
            let c = &self.config;
            let v = json!({"buffer": c.block, "periods": c.periods, "last": slot_name(self.last)});
            self.save_file("settings.json", v)?;
            self.unsaved.settings = false;
        }
        self.unsaved.since = None;
        Ok(())
    }
    /// Housekeeping, several times a second.
    pub fn tick(&mut self) {
        self.controls.collect();
        // Wait for a quiet second, so that a moving knob is saved once.
        if self
            .unsaved
            .since
            .is_some_and(|t| t.elapsed() > Duration::from_secs(1))
        {
            if let Err(e) = self.save_now() {
                eprintln!("{e}");
                self.unsaved.since = Some(Instant::now() + Duration::from_secs(10));
            }
        }
        if self.signal_at.elapsed() > Duration::from_secs(5) {
            self.signal_at = Instant::now();
            let m = &self.controls.meters;
            let [into, out, ir, before] = m.inside();
            self.signal = if self.device.running.load(Relaxed) {
                json!({"nam_input_peak": into, "nam_output_peak": out, "ir_output_peak": ir,
                    "preclamp_peak": before, "adc_clip_total": m.input_clips.load(Relaxed),
                    "dac_clip_total": m.output_clips.load(Relaxed)})
            } else {
                Value::Null
            };
            self.measure_cpu();
        }
    }
    /// Share of all the processors in use since the last time. From the time each
    /// one has really worked: `/proc/stat` only looks every 4 ms, which is six
    /// blocks of audio, so it sees always the same moment of them.
    fn measure_cpu(&mut self) {
        let text = std::fs::read_to_string("/proc/schedstat").unwrap_or_default();
        let worked: Vec<u64> = text
            .lines()
            .filter(|l| l.starts_with("cpu"))
            .filter_map(|l| l.split(' ').nth(7)?.parse().ok())
            .collect();
        let (now, sum) = (Instant::now(), worked.iter().sum::<u64>());
        let used = self
            .cpu
            .0
            .filter(|_| !worked.is_empty())
            .map(|(at, before)| {
                let all = (now - at).as_nanos() as f64 * worked.len() as f64;
                (1000.0 * sum.saturating_sub(before) as f64 / all).round() / 10.0
            });
        self.cpu = (Some((now, sum)), used);
    }

    // ---- What the page shows ----

    pub fn button_status(&self) -> Value {
        let slots = |f: &dyn Fn(&Preset) -> Value| -> Value {
            let m: serde_json::Map<_, _> = self
                .presets
                .iter()
                .enumerate()
                .map(|(i, p)| (slot_name(i), f(p)))
                .collect();
            m.into()
        };
        // Enough to name them and to know which files are in use.
        let of = |s: &Scenes| {
            let list = s.list.iter();
            let list = list.map(|p| {
                let sound = if p.second.is_empty() {
                    &p.model
                } else {
                    &p.second
                };
                json!({"sound": sound, "files": p.files()})
            });
            json!({"at": s.at, "list": list.collect::<Vec<_>>()})
        };
        let scenes = self.scenes.iter().enumerate();
        let scenes = scenes.map(|(i, s)| (slot_name(i), of(s)));
        json!({
            "scenes": scenes.collect::<serde_json::Map<_, _>>(),
            "revisions": slots(&|p| revision(p).into()),
            "presets": slots(&|p| json!(p)),
            "active": self.active().map(slot_name),
            "settings": {"buffer": self.config.block, "periods": self.config.periods,
                "last": slot_name(self.last)},
            "running": self.on(),
            "button_revision": self.button_revision,
        })
    }
    fn telemetry(&self) -> Value {
        let d = &self.device;
        let on = d.running.load(Relaxed);
        let ms = |frames: usize| frames as f64 / 48.0;
        let temp = std::fs::read_to_string("/sys/class/thermal/thermal_zone0/temp")
            .ok()
            .and_then(|t| t.trim().parse::<f64>().ok())
            .map(|t| (t / 100.0).round() / 10.0);
        let wait = |i: usize| {
            let f = d.waiting[i].load(Relaxed);
            (on && f >= 0).then_some(ms(f.max(0) as usize))
        };
        let xruns = d.xruns.load(Relaxed);
        // The buffer grows by itself when the one asked for is not enough.
        let c = &self.config;
        let block = d.block.load(Relaxed) as usize;
        let (block, total) = match block * d.periods.load(Relaxed) as usize {
            // While it is off, what it will have.
            _ if !on => (c.block, c.block * c.periods),
            0 => (c.block, c.block * c.periods),
            total => (block, total),
        };
        json!({
            "cpu": self.cpu.1, "temp": temp, "buffer": c.block, "periods": total.div_ceil(c.block),
            "period_ms": ms(block), "buffer_ms": ms(total),
            "capture_delay_ms": wait(0), "playback_delay_ms": wait(1),
            // The first measure takes five seconds.
            "dsp": (on && d.mean_us.load(Relaxed) > 0).then(|| json!({"mean_us": d.mean_us.load(Relaxed),
                "max_us": d.slowest_us.load(Relaxed), "deadline_us": 1000.0 * ms(block),
                "late": d.late.load(Relaxed)})),
            "xruns": on.then_some(xruns), "xruns_total": xruns,
            "realtime": d.realtime.load(Relaxed),
            "faults": self.controls.meters.faults.load(Relaxed),
        })
    }
    fn tuner_reading(&self) -> Value {
        let r = self.tuner.and(self.controls.meters.pitch());
        let (hz, sure) = r.unwrap_or_default();
        json!({"valid": r.is_some(), "hz": hz, "confidence": sure})
    }
    pub fn status(&mut self) -> Value {
        let mut v = self.button_status();
        let mut logs = vec![];
        let e = self.error();
        if !e.is_empty() {
            logs.push(e);
        }
        if self.on() {
            let d = &self.device;
            logs.push(format!(
                "Audio: {} us mean, {} us slowest, real-time {}",
                d.mean_us.load(Relaxed),
                d.slowest_us.load(Relaxed),
                d.realtime.load(Relaxed)
            ));
        }
        let index = self.library.index();
        v["files"] = json!(index.files);
        v["folders"] = json!(index.folders);
        v["instance"] = self.instance.as_str().into();
        v["telemetry"] = self.telemetry();
        v["poweroff_enabled"] = true.into();
        v["favorites"] = json!(self.favorites);
        v["recent"] = json!(self.recent);
        v["amp_art"] = json!(self.pictures());
        v["appearance"] = json!(self.appearance);
        v["logs"] = json!(logs);
        v["tuner"] = self.tuner_reading();
        let m = &self.metronome;
        v["metronome"] = json!({"enabled": m.on, "bpm": m.bpm, "beats": m.beats, "volume": (m.volume as f64 * 1e4).round() / 1e4});
        let signal = if self.on() {
            &self.signal
        } else {
            &Value::Null
        };
        v["signal"] = json!({"diagnostics": signal});
        v
    }
    /// Meters, many times a second. `seen` is what the page already knows.
    pub fn levels(&self, seen: (&str, &str)) -> Value {
        let on = self.device.running.load(Relaxed);
        let m = &self.controls.meters;
        let (input, output) = if on { m.levels() } else { (0.0, 0.0) };
        let mut v = json!({
            "valid": on, "input": input, "output": output,
            "input_clips": m.input_clips.load(Relaxed),
            "gate_key": m.gate().0, "gate_open": m.gate().1, "pitch": self.tuner_reading(),
            "metro_beat": if on { m.beat() } else { 0 }, "instance": self.instance,
        });
        if seen != (self.instance.as_str(), &self.button_revision.to_string()) {
            v["button"] = self.button_status();
        }
        v
    }
}
