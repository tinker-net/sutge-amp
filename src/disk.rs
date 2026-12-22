//! Saving in a way that survives a power cut.
use serde_json::Value;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut p = path.as_os_str().to_owned();
    p.push(suffix);
    p.into()
}

/// At every instant of this function there is a whole file on disk.
pub fn save(path: &Path, v: &Value) -> io::Result<()> {
    let new = beside(path, ".new");
    let mut f = File::create(&new)?;
    f.write_all(&serde_json::to_vec_pretty(v)?)?;
    f.sync_all()?;
    match fs::rename(path, beside(path, ".previous")) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    fs::rename(&new, path)?;
    File::open(path.parent().unwrap_or(Path::new(".")))?.sync_all()
}

/// The file, or the copy kept from the save before it. `read` returns nothing
/// for contents that it cannot accept.
pub fn load<T>(path: &Path, read: impl Fn(&Value) -> Option<T>) -> Option<T> {
    let open = |p: &Path| read(&serde_json::from_slice(&fs::read(p).ok()?).ok()?);
    if let Some(v) = open(path) {
        return Some(v);
    }
    if path.exists() {
        eprintln!("{} is damaged; using the previous copy", path.display());
        let _ = fs::rename(path, beside(path, ".damaged"));
    }
    open(&beside(path, ".previous"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn survives_a_cut_at_any_byte() {
        let d = std::env::temp_dir().join(format!("sutge-disk-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let path = d.join("x.json");
        for n in 0..2 {
            save(
                &path,
                &serde_json::json!({"n": n, "name": "Uno", "more": [1, 2, 3]}),
            )
            .unwrap();
        }
        let read = |v: &Value| v["name"].as_str().map(String::from);
        let whole = fs::read(&path).unwrap();
        for n in 0..whole.len() - 1 {
            fs::write(&path, &whole[..n]).unwrap();
            assert_eq!(load(&path, read).as_deref(), Some("Uno"));
        }
        let _ = fs::remove_file(&path);
        assert!(load(&path, read).is_some());
        fs::remove_dir_all(d).unwrap();
    }
}
