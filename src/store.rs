//! What the amplifier remembers, and how it survives a power cut.
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const MAX_SOUNDS: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    pub id: u64,
    pub name: String,
    /// Paths inside the library. Empty means none.
    pub amp: String,
    pub pedal: String,
    pub ir: String,
    pub pedal_on: bool,
    pub input_db: f32,
    pub pedal_db: f32,
    pub level_db: f32,
}
impl Default for Sound {
    fn default() -> Self {
        Self {
            id: 0,
            name: "Sonido".into(),
            amp: String::new(),
            pedal: String::new(),
            ir: String::new(),
            pedal_on: true,
            input_db: 0.0,
            pedal_db: 0.0,
            level_db: 0.0,
        }
    }
}

fn number(v: &Value, key: &str, low: f32, high: f32, to: &mut f32) {
    if let Some(n) = v[key].as_f64() {
        *to = (n as f32).clamp(low, high);
    }
}

impl Sound {
    /// Take the fields present in `v`; wrong types are ignored.
    pub fn merge(&mut self, v: &Value) {
        for (key, field, max) in [
            ("name", &mut self.name, 60),
            ("amp", &mut self.amp, 1000),
            ("pedal", &mut self.pedal, 1000),
            ("ir", &mut self.ir, 1000),
        ] {
            if let Some(s) = v[key].as_str() {
                *field = s.chars().filter(|c| !c.is_control()).take(max).collect();
            }
        }
        self.pedal_on = v["pedal_on"].as_bool().unwrap_or(self.pedal_on);
        number(v, "input_db", -40.0, 40.0, &mut self.input_db);
        number(v, "pedal_db", -40.0, 40.0, &mut self.pedal_db);
        number(v, "level_db", -40.0, 20.0, &mut self.level_db);
    }
    pub fn json(&self) -> Value {
        json!({"id": self.id, "name": self.name, "amp": self.amp, "pedal": self.pedal, "ir": self.ir,
            "pedal_on": self.pedal_on, "input_db": self.input_db, "pedal_db": self.pedal_db, "level_db": self.level_db})
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    /// Position of the sound in use.
    pub current: usize,
    pub volume_db: f32,
    pub gate_on: bool,
    pub gate_db: f32,
    /// Never empty.
    pub sounds: Vec<Sound>,
}

impl State {
    pub fn new(mut sounds: Vec<Sound>) -> Self {
        if sounds.is_empty() {
            sounds.push(Sound::default());
        }
        sounds.iter_mut().zip(1..).for_each(|(s, id)| s.id = id);
        Self {
            current: 0,
            volume_db: -20.0,
            gate_on: false,
            gate_db: -55.0,
            sounds,
        }
    }
    pub fn merge_globals(&mut self, v: &Value) {
        number(v, "volume_db", -60.0, 0.0, &mut self.volume_db);
        number(v, "gate_db", -80.0, -30.0, &mut self.gate_db);
        self.gate_on = v["gate_on"].as_bool().unwrap_or(self.gate_on);
    }
    pub fn json(&self) -> Value {
        json!({"version": 1, "current": self.current, "volume_db": self.volume_db, "gate_on": self.gate_on,
            "gate_db": self.gate_db, "sounds": self.sounds.iter().map(Sound::json).collect::<Vec<_>>()})
    }
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let v: Value = serde_json::from_slice(bytes).ok()?;
        if v["version"] != 1 {
            return None;
        }
        let read = |v| {
            let mut s = Sound::default();
            s.merge(v);
            s
        };
        let list = v["sounds"].as_array().filter(|l| !l.is_empty())?;
        let mut state = Self::new(list.iter().take(MAX_SOUNDS).map(read).collect());
        state.merge_globals(&v);
        state.current = (v["current"].as_u64().unwrap_or(0) as usize).min(state.sounds.len() - 1);
        Some(state)
    }
}

fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut p = path.as_os_str().to_owned();
    p.push(suffix);
    p.into()
}

/// The last good state: the file, or the copy kept from the save before it.
pub fn load(path: &Path) -> Option<State> {
    if let Some(s) = fs::read(path).ok().and_then(|b| State::parse(&b)) {
        return Some(s);
    }
    if path.exists() {
        eprintln!(
            "state: {} is damaged; using the previous copy",
            path.display()
        );
        let _ = fs::rename(path, beside(path, ".damaged"));
    }
    State::parse(&fs::read(beside(path, ".previous")).ok()?)
}

/// At every instant of this function there is a whole state on disk.
pub fn save(path: &Path, state: &State) -> io::Result<()> {
    let new = beside(path, ".new");
    let mut f = File::create(&new)?;
    f.write_all(&serde_json::to_vec_pretty(&state.json())?)?;
    f.sync_all()?;
    match fs::rename(path, beside(path, ".previous")) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    fs::rename(&new, path)?;
    File::open(path.parent().unwrap_or(Path::new(".")))?.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sutge-{name}-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        d
    }
    #[test]
    fn survives_a_cut_at_any_byte() {
        let d = folder("cut");
        let path = d.join("state.json");
        let mut old = State::new(vec![Sound {
            name: "Uno".into(),
            ..Default::default()
        }]);
        save(&path, &old).unwrap();
        old.volume_db = -7.0;
        save(&path, &old).unwrap();
        let whole = fs::read(&path).unwrap();
        for n in (0..whole.len() - 1).step_by(7) {
            fs::write(&path, &whole[..n]).unwrap();
            let s = load(&path).expect("previous copy");
            assert_eq!(s.sounds[0].name, "Uno");
        }
        // Cut between the two renames: only the copy is left.
        let _ = fs::remove_file(&path);
        assert!(load(&path).is_some());
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn hostile_values_are_tamed() {
        let s = State::parse(br#"{"version":1,"current":99,"volume_db":500,"gate_db":"x","sounds":[{"name":7,"level_db":1e300,"amp":"a\u0000b"},5]}"#).unwrap();
        assert_eq!((s.current, s.volume_db, s.gate_db), (1, 0.0, -55.0));
        assert_eq!(
            (s.sounds[0].level_db, s.sounds[0].amp.as_str()),
            (20.0, "ab")
        );
        for bad in [
            "",
            "[]",
            "null",
            "{}",
            r#"{"version":1,"sounds":[]}"#,
            r#"{"version":2,"sounds":[{}]}"#,
        ] {
            assert!(State::parse(bad.as_bytes()).is_none(), "{bad}");
        }
    }
    #[test]
    fn round_trip() {
        let mut s = State::new(vec![
            Sound::default(),
            Sound {
                ir: "a/b.wav".into(),
                ..Default::default()
            },
        ]);
        s.current = 1;
        assert_eq!(State::parse(s.json().to_string().as_bytes()), Some(s));
    }
}
