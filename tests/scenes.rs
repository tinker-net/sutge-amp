//! Scenes: versions of one preset, saved with it, that never get mixed up.
mod common;
use common::{a1_json, Rng};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use sutge_amp::amp::{silent_engine, Amp};
use sutge_amp::device::{spawn, Config};
use sutge_amp::nam::a1;

struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("sutge-{name}-{}", std::process::id()));
        std::fs::create_dir_all(d.join("library")).unwrap();
        for (file, seed) in [("clean.nam", 1), ("lead.nam", 2)] {
            let mut r = Rng(seed);
            let w: Vec<f32> = (0..a1::WEIGHTS).map(|_| 0.1 * r.next()).collect();
            std::fs::write(d.join("library").join(file), a1_json(&w).to_string()).unwrap();
        }
        Self(d)
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn amp(data: &Path) -> Amp {
    let (engine, controls) = silent_engine().unwrap();
    let config = Config {
        name: "null".into(),
        block: 64,
        periods: 3,
    };
    let (device, _) = spawn(engine, config, false).unwrap();
    Amp::new(data.into(), controls, device)
}
fn edit(a: &mut Amp, changes: Value) {
    let mut p = a.button_status()["presets"]["1"].clone();
    for (k, v) in changes.as_object().unwrap() {
        p[k] = v.clone();
    }
    a.command("edit", &json!({"slot": "1", "preset": p}))
        .unwrap();
}
fn scene(a: &mut Amp, v: Value) -> Result<(), String> {
    let mut v = v;
    v["slot"] = "1".into();
    a.command("scene", &v)
}
fn now(a: &Amp) -> (String, f64, usize, usize) {
    let v = a.button_status();
    let (p, s) = (&v["presets"]["1"], &v["scenes"]["1"]);
    (
        p["second"].as_str().unwrap().into(),
        p["delay"].as_f64().unwrap(),
        s["at"].as_u64().unwrap() as usize,
        s["list"].as_array().unwrap().len(),
    )
}

#[test]
fn each_scene_keeps_its_own_sound_also_after_a_restart() {
    let d = Folder::new("scenes");
    let mut a = amp(&d.0);
    edit(&mut a, json!({"second": "clean.nam"}));
    scene(&mut a, json!({"do": "add"})).unwrap();
    edit(&mut a, json!({"second": "lead.nam", "delay": 0.4}));
    scene(&mut a, json!({"at": 0})).unwrap();
    assert_eq!(now(&a), ("clean.nam".into(), 0.0, 0, 2));
    edit(&mut a, json!({"delay": 0.2}));
    scene(&mut a, json!({"at": 1})).unwrap();
    assert_eq!(now(&a), ("lead.nam".into(), 0.4, 1, 2));
    a.save_now().unwrap();

    let mut a = amp(&d.0);
    assert_eq!(now(&a), ("lead.nam".into(), 0.4, 1, 2));
    scene(&mut a, json!({"at": 0})).unwrap();
    assert_eq!(now(&a), ("clean.nam".into(), 0.2, 0, 2));

    // A file of a scene that is not in use is in use all the same.
    let gone = a.command("delete", &json!({"path": "lead.nam", "kind": "file"}));
    assert!(gone.unwrap_err().contains("Used by"));
    let name = json!({"path": "lead.nam", "kind": "file", "name": "solo.nam"});
    a.command("rename", &name).unwrap();
    scene(&mut a, json!({"at": 1})).unwrap();
    assert_eq!(now(&a).0, "solo.nam");
}

#[test]
fn a_scene_that_cannot_be_loaded_changes_nothing() {
    let d = Folder::new("broken-scene");
    let mut a = amp(&d.0);
    edit(&mut a, json!({"second": "clean.nam", "master_auto": true}));
    scene(&mut a, json!({"do": "add"})).unwrap();
    edit(&mut a, json!({"second": "lead.nam"}));
    // Its MASTER is still to be found, so that it has to be loaded.
    edit(&mut a, json!({"input": 0.5}));
    scene(&mut a, json!({"at": 0})).unwrap();
    std::fs::remove_file(d.0.join("library/lead.nam")).unwrap();
    a.library.create_folder("changed").unwrap();
    assert!(scene(&mut a, json!({"at": 1})).is_err());
    assert_eq!(now(&a), ("clean.nam".into(), 0.0, 0, 2));
}

#[test]
fn removing_and_limits() {
    let d = Folder::new("few-scenes");
    let mut a = amp(&d.0);
    for _ in 0..3 {
        scene(&mut a, json!({"do": "add"})).unwrap();
        let n = now(&a).2;
        edit(&mut a, json!({"delay": 0.1 * n as f64}));
    }
    assert!(scene(&mut a, json!({"do": "add"})).is_err());
    assert!(scene(&mut a, json!({"at": 4})).is_err());
    // One before the one in use: that goes on.
    scene(&mut a, json!({"do": "remove", "at": 1})).unwrap();
    assert_eq!((now(&a).2, now(&a).3), (2, 3));
    assert!((now(&a).1 - 0.3).abs() < 1e-9);
    // The one in use: the one before takes its place.
    scene(&mut a, json!({"do": "remove", "at": 2})).unwrap();
    assert!((now(&a).1 - 0.2).abs() < 1e-9 && now(&a).2 == 1);
    // The first, in use: the next one does.
    scene(&mut a, json!({"at": 0})).unwrap();
    scene(&mut a, json!({"do": "remove", "at": 0})).unwrap();
    assert!((now(&a).1 - 0.2).abs() < 1e-9 && (now(&a).2, now(&a).3) == (0, 0));
}
