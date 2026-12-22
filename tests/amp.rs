//! The amplifier behind the web page and the button, with invented captures.
mod common;
use common::{a1_json, Rng};
use serde_json::json;
use std::path::PathBuf;
use std::sync::atomic::Ordering::Relaxed;
use sutge_amp::amp::{Amp, Library};
use sutge_amp::chain::Engine;
use sutge_amp::nam::a1;
use sutge_amp::store::{Sound, State};

struct Bench {
    dir: PathBuf,
    amp: Amp,
    engine: Engine,
}
impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
fn library(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sutge-amp-{name}-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("Amps")).unwrap();
    for (seed, file) in [(1, "one"), (2, "two")] {
        let mut r = Rng(seed);
        let w: Vec<f32> = (0..a1::WEIGHTS).map(|_| 0.05 * r.next()).collect();
        std::fs::write(
            dir.join(format!("Amps/{file}.nam")),
            a1_json(&w).to_string(),
        )
        .unwrap();
    }
    std::fs::write(dir.join("Amps/bad.nam"), "{}").unwrap();
    dir
}
fn sound(amp: &str) -> Sound {
    Sound {
        name: amp.into(),
        amp: amp.into(),
        ..Default::default()
    }
}
fn bench(name: &str, sounds: &[&str]) -> Bench {
    let dir = library(name);
    let state = State::new(sounds.iter().map(|s| sound(s)).collect());
    let (amp, engine) = Amp::new(state, Library::new(dir.clone()), 32);
    Bench { dir, amp, engine }
}
impl Bench {
    fn run(&mut self, blocks: usize) -> f32 {
        let mut peak = 0f32;
        for i in 0..blocks {
            let mut b: [f32; 32] =
                std::array::from_fn(|k| 0.3 * ((i * 32 + k) as f32 * 0.05).sin());
            self.engine.process(&mut b);
            peak = b.iter().fold(peak, |m, v| m.max(v.abs()));
        }
        self.amp.controls.collect();
        peak
    }
}

#[test]
fn nothing_outside_the_library_can_be_opened() {
    let mut b = bench("escape", &["Amps/one.nam"]);
    let before = b.amp.state.clone();
    std::os::unix::fs::symlink("/etc/passwd", b.dir.join("Amps/link.nam")).unwrap();
    for file in [
        "/etc/passwd",
        "../x.nam",
        "Amps/../../x.nam",
        "Amps/link.nam",
        "Amps",
        "./Amps/one.nam",
        "Amps/none.nam",
        "Amps/bad.nam",
    ] {
        assert!(
            b.amp
                .command("sound", &json!({"id": 1, "amp": file}))
                .is_err(),
            "{file}"
        );
        assert_eq!(b.amp.state, before);
    }
}

#[test]
fn starts_with_whatever_can_be_loaded() {
    let mut b = bench(
        "partial",
        &["Amps/none.nam", "Amps/bad.nam", "Amps/two.nam"],
    );
    assert_eq!(b.amp.state.current, 2);
    assert!(!b.amp.warning.is_empty() && b.run(400) > 0.0);
    // Nothing usable: silent, but alive and ready to be repaired.
    let mut b = bench("none", &["Amps/none.nam"]);
    assert_eq!(b.run(400), 0.0);
    b.amp
        .command("sound", &json!({"id": 1, "amp": "Amps/one.nam"}))
        .unwrap();
    assert!(b.run(800) > 0.0 && b.amp.warning.is_empty());
}

#[test]
fn sounds_are_edited_without_losing_the_place() {
    let mut b = bench("edit", &["Amps/one.nam", "Amps/bad.nam", "Amps/two.nam"]);
    b.amp.command("next", &json!(null)).unwrap();
    assert_eq!(b.amp.state.current, 2, "a broken sound is skipped");
    b.amp
        .command("move", &json!({"id": 3, "up": true}))
        .unwrap();
    assert_eq!((b.amp.state.current, b.amp.state.sounds[1].id), (1, 3));
    b.amp.command("add", &json!({"id": 3})).unwrap();
    assert_eq!((b.amp.state.current, b.amp.state.sounds[3].id), (3, 4));
    b.amp.command("delete", &json!({"id": 1})).unwrap();
    assert_eq!(b.amp.state.sounds[b.amp.state.current].id, 4);
    b.amp.command("delete", &json!({"id": 4})).unwrap();
    b.amp.command("delete", &json!({"id": 2})).unwrap();
    assert!(b.amp.command("delete", &json!({"id": 3})).is_err());
    assert!(b.amp.command("select", &json!({"id": 77})).is_err());
    assert!(b.amp.command("select", &json!("x")).is_err());
    assert!(b.amp.command("nonsense", &json!({})).is_err());
    b.run(400);
}

#[test]
fn speaks_the_language_of_the_button() {
    let mut b = bench("button", &["Amps/one.nam", "Amps/two.nam"]);
    b.amp.command("next", &json!(null)).unwrap();
    b.amp.command("stomp", &json!(null)).unwrap();
    let s = b.amp.button_status();
    let now = s["settings"]["last"].as_str().unwrap();
    assert_eq!(now, "2");
    assert_eq!(s["presets"][now]["stomp_target"], "nam1");
    assert_eq!(s["presets"][now]["nam1_enabled"], false);
    assert_eq!(s["presets"]["1"]["nam1_enabled"], true);
}

#[test]
fn a_waiting_change_survives_a_pause() {
    let mut b = bench("pause", &["Amps/one.nam", "Amps/two.nam"]);
    b.amp.command("select", &json!({"id": 2})).unwrap();
    b.engine.restart();
    assert!(b.run(100) > 0.0);
    b.amp.controls.silence.store(true, Relaxed);
    b.run(200);
    assert_eq!(b.run(50), 0.0);
}
