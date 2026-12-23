//! Backup and restore of everything the amplifier remembers, as one archive.
//! `tar` does the work; what comes in is checked before it replaces anything.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const MAX: usize = 8 << 30;
const ROOTS: [&str; 7] = [
    "library",
    "presets.json",
    "settings.json",
    "favorites.json",
    "appearance.json",
    "sheets.json",
    "amp-art",
];

fn tar(args: &[&str], dir: &Path) -> Result<String, String> {
    let out = Command::new("tar")
        .args(args)
        .current_dir(dir)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("tar: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let e = String::from_utf8_lossy(&out.stderr);
        Err(format!("tar: {}", e.lines().next().unwrap_or("failed")))
    }
}

pub fn export(data: &Path, archive: &Path) -> Result<(), String> {
    let archive = archive.to_str().ok_or("Invalid path")?;
    // Fast compression: the amplifier waits for it.
    let mut args = vec![
        "--create",
        "--use-compress-program=gzip -1",
        "--file",
        archive,
        "--",
    ];
    args.extend(ROOTS.iter().filter(|r| data.join(r).exists()));
    if args.len() == 5 {
        return Err("There is nothing to save yet".into());
    }
    tar(&args, data).map(|_| ())
}

/// Replaces the memory with the one in the archive. The old one is kept beside
/// it, with the name that is returned.
pub fn restore(data: &Path, archive: &Path) -> Result<PathBuf, String> {
    let file = archive.to_str().ok_or("Invalid path")?;
    let names = tar(
        &[
            "--list",
            "--gzip",
            "--quoting-style=literal",
            "--file",
            file,
        ],
        data,
    )?;
    let known = |n: &str| {
        let mut parts = n.trim_end_matches('/').split('/');
        let root = parts.next().unwrap_or("");
        (ROOTS.contains(&root) || ["manifest.json", "trash"].contains(&root))
            && parts.all(|p| !["", ".", ".."].contains(&p))
    };
    if names.is_empty() || !names.lines().all(known) {
        return Err("This is not a SUTGE backup".into());
    }
    // Only files and folders: no links or devices.
    let list = tar(&["--list", "--verbose", "--gzip", "--file", file], data)?;
    if !list.lines().all(|l| l.starts_with(['-', 'd'])) {
        return Err("Unsupported entry in the backup".into());
    }
    let size = |l: &str| {
        l.split_whitespace()
            .nth(2)
            .and_then(|s| s.parse::<usize>().ok())
    };
    if list.lines().filter_map(size).sum::<usize>() > MAX {
        return Err("The backup is too large".into());
    }
    let beside =
        |suffix: &str| data.with_file_name(format!("sutge-{suffix}-{}", std::process::id()));
    let (new, stamp) = (beside("restoring"), std::time::SystemTime::now());
    let stamp = stamp
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let old = data.with_file_name(format!("sutge-amp.before-restore-{stamp}"));
    let _ = fs::remove_dir_all(&new);
    fs::create_dir_all(&new).map_err(|e| e.to_string())?;
    let result = (|| {
        let target = new.to_str().ok_or("Invalid path")?;
        let args = [
            "--extract",
            "--gzip",
            "--no-same-owner",
            "--no-same-permissions",
        ];
        tar(
            &[&args[..], &["--file", file, "--directory", target]].concat(),
            data,
        )?;
        let presets =
            fs::read(new.join("presets.json")).map_err(|_| "The backup has no presets")?;
        let v: serde_json::Value = serde_json::from_slice(&presets)
            .map_err(|_| "The presets of the backup are damaged")?;
        for i in 1..=crate::amp::SLOTS {
            crate::preset::Preset::parse(&v[i.to_string()])?;
        }
        let _ = fs::remove_file(new.join("manifest.json"));
        fs::create_dir_all(new.join("library")).map_err(|e| e.to_string())?;
        fs::rename(data, &old).map_err(|e| e.to_string())?;
        fs::rename(&new, data).map_err(|e| {
            let _ = fs::rename(&old, data);
            e.to_string()
        })
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&new);
    }
    result.map(|_| old)
}

/// First start: bring what SUTGE 0.8 had, without touching it. Captures share
/// their place on disk with the originals, as they are never written to.
pub fn adopt(old: &Path, data: &Path) -> Result<bool, String> {
    if data.join("library").exists() || !old.join("presets.json").is_file() {
        return Ok(false);
    }
    let new = data.join("library.part");
    let _ = fs::remove_dir_all(&new);
    let library = old.join("library");
    if library.is_dir() {
        let ok = Command::new("cp")
            .args(["--archive", "--link", "--"])
            .args([&library, &new])
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            return Err("the library could not be copied".into());
        }
    } else {
        fs::create_dir_all(&new).map_err(|e| e.to_string())?;
    }
    for r in [
        "presets.json",
        "settings.json",
        "favorites.json",
        "appearance.json",
    ] {
        if old.join(r).is_file() && !data.join(r).exists() {
            fs::copy(old.join(r), data.join(r)).map_err(|e| format!("{r}: {e}"))?;
        }
    }
    let art = data.join("amp-art");
    fs::create_dir_all(&art).map_err(|e| e.to_string())?;
    for e in fs::read_dir(old.join("amp-art"))
        .into_iter()
        .flatten()
        .flatten()
    {
        fs::copy(e.path(), art.join(e.file_name())).map_err(|e| e.to_string())?;
    }
    // Last: its presence says that everything else is in place.
    fs::rename(&new, data.join("library")).map_err(|e| e.to_string())?;
    Ok(true)
}
