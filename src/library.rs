//! The folder of captures and cabinets. Nothing outside it can be reached.
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

#[derive(Default, Clone)]
pub struct Index {
    pub files: Vec<String>,
    pub folders: Vec<String>,
    stamps: Vec<(PathBuf, Option<SystemTime>)>,
    made: Option<Instant>,
}

pub struct Library {
    pub root: PathBuf,
    index: Index,
}

fn stamp(p: &Path) -> Option<SystemTime> {
    fs::metadata(p).and_then(|m| m.modified()).ok()
}
pub fn is(name: &str, extension: &str) -> bool {
    let ext = Path::new(name).extension().and_then(|e| e.to_str());
    ext.is_some_and(|e| e.eq_ignore_ascii_case(extension))
}
fn good_name(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 200
        && !n.starts_with('.')
        && !n.contains(['/', '\\'])
        && !n.chars().any(char::is_control)
}

/// What `old` becomes when `from` is renamed `to`, whether it is that file or
/// something inside that folder.
pub fn renamed(old: &str, from: &str, to: &str) -> Option<String> {
    if old == from {
        return Some(to.into());
    }
    let rest = old.strip_prefix(from)?;
    rest.starts_with('/').then(|| format!("{to}{rest}"))
}

impl Library {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            index: Index::default(),
        }
    }
    /// The place of a name inside the library, whether it exists or not.
    fn place(&self, name: &str) -> Result<PathBuf, String> {
        if name.len() > 1024 || !name.split('/').all(good_name) {
            return Err("Invalid library path".into());
        }
        let mut p = self.root.clone();
        for part in name.split('/') {
            p.push(part);
            if p.is_symlink() {
                return Err("Symlinks are not allowed".into());
            }
        }
        Ok(p)
    }
    pub fn file(&self, name: &str) -> Result<PathBuf, String> {
        let p = self.place(name)?;
        if !(is(name, "nam") || is(name, "wav")) || !p.is_file() {
            let short = name.rsplit('/').next().unwrap_or("");
            return Err(format!("File not found: {short}"));
        }
        Ok(p)
    }
    fn folder(&self, name: &str) -> Result<PathBuf, String> {
        if name.is_empty() {
            return Ok(self.root.clone());
        }
        let p = self.place(name)?;
        if p.is_dir() {
            Ok(p)
        } else {
            Err("Folder not found".into())
        }
    }
    fn item(&self, name: &str, kind: &str) -> Result<PathBuf, String> {
        match kind {
            "file" => self.file(name),
            "folder" if !name.is_empty() => self.folder(name),
            _ => Err("Invalid item".into()),
        }
    }

    /// Every file and folder. Kept until a folder changes.
    pub fn index(&mut self) -> &Index {
        let fresh = self
            .index
            .made
            .is_some_and(|t| t.elapsed() < Duration::from_secs(300))
            && self.index.stamps.iter().all(|(p, s)| stamp(p) == *s);
        if !fresh {
            let mut i = Index {
                made: Some(Instant::now()),
                ..Default::default()
            };
            let mut pending = vec![(self.root.clone(), String::new())];
            while let Some((dir, name)) = pending.pop() {
                i.stamps.push((dir.clone(), stamp(&dir)));
                for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
                    let (Ok(kind), Ok(leaf)) = (e.file_type(), e.file_name().into_string()) else {
                        continue;
                    };
                    if !good_name(&leaf) {
                        continue;
                    }
                    let path = if name.is_empty() {
                        leaf
                    } else {
                        format!("{name}/{leaf}")
                    };
                    if kind.is_dir() && path.matches('/').count() < 20 {
                        i.folders.push(path.clone());
                        pending.push((e.path(), path));
                    } else if kind.is_file() && (is(&path, "nam") || is(&path, "wav")) {
                        i.files.push(path);
                    }
                }
            }
            i.files.sort_by_cached_key(|f| f.to_lowercase());
            i.folders.sort_by_cached_key(|f| f.to_lowercase());
            self.index = i;
        }
        &self.index
    }
    fn changed(&mut self) {
        self.index.made = None;
    }

    pub fn create_folder(&mut self, name: &str) -> Result<(), String> {
        let p = self.place(name)?;
        self.changed();
        fs::create_dir_all(p).map_err(|e| e.to_string())
    }
    /// Checked before it takes a place, so a broken file never enters.
    pub fn upload(&mut self, name: &str, data: &[u8]) -> Result<(), String> {
        let p = self.place(name)?;
        if !p.parent().is_some_and(Path::is_dir) {
            return Err("Create the destination folder first".into());
        }
        if p.exists() {
            return Err("File already exists".into());
        }
        if is(name, "wav") {
            crate::wav::parse(data)?;
        } else if is(name, "nam") {
            crate::nam::Capture::parse(data, crate::nam::Size::Full)?;
        } else {
            return Err("Only .nam and .wav files".into());
        }
        let new = p.with_extension("part");
        self.changed();
        fs::write(&new, data)
            .and_then(|_| fs::rename(&new, &p))
            .map_err(|e| {
                let _ = fs::remove_file(&new);
                e.to_string()
            })
    }
    /// Returns the new name.
    pub fn rename(&mut self, old: &str, name: &str, kind: &str) -> Result<String, String> {
        let from = self.item(old, kind)?;
        let mut name = name.trim().to_string();
        if kind == "file" {
            let ext = from.extension().and_then(|e| e.to_str()).unwrap_or("");
            if !is(&name, ext) {
                name = format!("{name}.{ext}");
            }
        }
        if !good_name(&name) {
            return Err("Invalid new name".into());
        }
        let to = match old.rsplit_once('/') {
            Some((parent, _)) => format!("{parent}/{name}"),
            None => name,
        };
        self.relocate(old, &to, from)
    }
    pub fn shift(&mut self, old: &str, folder: &str, kind: &str) -> Result<String, String> {
        let from = self.item(old, kind)?;
        self.folder(folder)?;
        if folder == old || renamed(folder, old, "").is_some() {
            return Err("Cannot move a folder into itself".into());
        }
        let leaf = old.rsplit('/').next().unwrap_or(old);
        let to = if folder.is_empty() {
            leaf.to_string()
        } else {
            format!("{folder}/{leaf}")
        };
        self.relocate(old, &to, from)
    }
    fn relocate(&mut self, old: &str, new: &str, from: PathBuf) -> Result<String, String> {
        if old == new {
            return Ok(new.into());
        }
        let to = self.place(new)?;
        if to.exists() {
            return Err("Destination already exists".into());
        }
        self.changed();
        fs::rename(from, to).map_err(|e| e.to_string())?;
        Ok(new.into())
    }
    pub fn delete(&mut self, name: &str, kind: &str) -> Result<(), String> {
        let p = self.item(name, kind)?;
        self.changed();
        if kind == "folder" {
            fs::remove_dir_all(p)
        } else {
            fs::remove_file(p)
        }
        .map_err(|e| e.to_string())
    }
}
