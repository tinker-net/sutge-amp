//! What a file says about itself, for the information panels.
use serde_json::{json, Map, Value};
use std::io::Read;
use std::path::Path;

/// Input and output levels that a capture declares, in dBu.
pub fn levels(raw: &[u8]) -> Result<crate::level::Declared, String> {
    #[derive(serde::Deserialize)]
    struct File {
        metadata: Option<Value>,
        config: Option<Value>,
    }
    let f: File = serde_json::from_slice(raw).map_err(|e| e.to_string())?;
    let config = f.config.unwrap_or_default();
    let full = config["submodels"].as_array().and_then(|s| s.last());
    let inner = full.map(|s| &s["model"]["metadata"]);
    let outer = f.metadata.unwrap_or_default();
    Ok(["input_level_dbu", "output_level_dbu"].map(|k| {
        let v = outer[k].as_f64().or_else(|| inner?[k].as_f64());
        v.map(|v| v as f32)
    }))
}

/// How much a capture breaks up, from 0 to 1, as its trainer measured it.
pub fn drive(file: &Path) -> Option<f64> {
    let good = |m: &Value| m["gain"].as_f64().filter(|g| (0.0..=1.0).contains(g));
    // Most files say it at the start, long before the weights.
    let mut f = std::fs::File::open(file).ok()?;
    let mut head = vec![];
    f.by_ref().take(16384).read_to_end(&mut head).ok()?;
    if let Some(m) = own_metadata(&head) {
        return good(&m);
    }
    #[derive(serde::Deserialize)]
    struct File {
        metadata: Option<Value>,
    }
    f.read_to_end(&mut head).ok()?;
    let f: File = serde_json::from_slice(&head).ok()?;
    good(&f.metadata?)
}
/// Whether a capture brings a lighter version of itself. It says so at the start.
pub fn lite(file: &Path) -> bool {
    let mut head = vec![];
    std::fs::File::open(file)
        .and_then(|f| f.take(16384).read_to_end(&mut head))
        .is_ok_and(|_| head.windows(20).any(|w| w == b"\"SlimmableContainer\""))
}
/// The metadata of the file itself, not that of a model inside, if it is here.
fn own_metadata(head: &[u8]) -> Option<Value> {
    let (mut depth, mut quoted, mut i) = (0, false, 0);
    while i < head.len() {
        match head[i] {
            b'\\' if quoted => i += 1,
            b'"' => {
                let rest = &head[i..];
                if !quoted && depth == 1 && rest.starts_with(b"\"metadata\"") {
                    let rest = rest[10..].trim_ascii_start().strip_prefix(b":")?;
                    let mut v = serde_json::Deserializer::from_slice(rest).into_iter();
                    return v.next()?.ok();
                }
                quoted = !quoted;
            }
            b'{' | b'[' if !quoted => depth += 1,
            b'}' | b']' if !quoted => depth -= 1,
            _ => {}
        }
        i += 1;
    }
    None
}

fn clean(v: &Value, depth: u32) -> Value {
    match v {
        _ if depth > 5 => "[nested data]".into(),
        Value::String(s) => s.chars().take(4096).collect::<String>().into(),
        Value::Array(a) => a.iter().take(64).map(|v| clean(v, depth + 1)).collect(),
        Value::Object(o) => o
            .iter()
            .take(64)
            .map(|(k, v)| (k.chars().take(128).collect(), clean(v, depth + 1)))
            .collect::<Map<_, _>>()
            .into(),
        v => v.clone(),
    }
}

/// Everything but the weights.
pub fn capture(raw: &[u8]) -> Result<Value, String> {
    let v: Value = serde_json::from_slice(raw).map_err(|_| "Invalid NAM capture")?;
    let describe = |m: &Value| -> Map<String, Value> {
        ["version", "architecture", "sample_rate", "metadata"]
            .into_iter()
            .filter_map(|k| Some((k.to_string(), clean(m.get(k)?, 0))))
            .collect()
    };
    if !v.is_object() {
        return Err("Invalid NAM capture".into());
    }
    let mut out = describe(&v);
    if let Some(subs) = v["config"]["submodels"].as_array() {
        let list = subs.iter().take(32).map(|s| {
            let mut d = describe(&s["model"]);
            d.insert("max_value".into(), clean(&s["max_value"], 0));
            Value::from(d)
        });
        out.insert("submodels".into(), list.collect());
    }
    Ok(out.into())
}

fn text(raw: &[u8]) -> Option<String> {
    let raw = raw.split(|b| *b == 0).next()?;
    let s = std::str::from_utf8(raw).ok()?;
    let words: Vec<_> = s.split_whitespace().collect();
    let s: String = words.join(" ").chars().take(512).collect();
    (s.chars().any(char::is_alphanumeric) && !s.chars().any(char::is_control)).then_some(s)
}

pub fn ir(b: &[u8]) -> Result<Value, String> {
    let u32at = |p: usize| -> Option<usize> {
        Some(u32::from_le_bytes(b.get(p..p + 4)?.try_into().ok()?) as usize)
    };
    let u16at =
        |p: usize| -> Option<u16> { Some(u16::from_le_bytes(b.get(p..p + 2)?.try_into().ok()?)) };
    if b.len() < 12 || &b[..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err("Invalid RIFF WAV".into());
    }
    let (mut p, mut format, mut size, mut meta) = (12, None, None, Map::new());
    while let Some(n) = u32at(p + 4) {
        let (id, at) = (&b[p..p + 4], p + 8);
        let Some(data) = at.checked_add(n).and_then(|end| b.get(at..end)) else {
            return Err("Truncated WAV chunk".into());
        };
        match id {
            b"fmt " if n >= 16 => {
                let mut code = u16at(at).unwrap_or(0);
                if code == 0xFFFE && n >= 26 {
                    code = u16at(at + 24).unwrap_or(0);
                }
                let v = (u16at(at + 2), u32at(at + 4), u16at(at + 12), u16at(at + 14));
                if let (Some(channels), Some(rate), Some(align), Some(bits)) = v {
                    format = Some((code, channels, rate, align as usize, bits));
                }
            }
            b"data" if size.is_none() => size = Some(n),
            b"LIST" if data.starts_with(b"INFO") => {
                let mut i = 4;
                while let Some(len) = u32at(at + i + 4).filter(|len| i + 8 + len <= n) {
                    let name = match &data[i..i + 4] {
                        b"INAM" => "name",
                        b"IART" => "author",
                        b"ICMT" => "comment",
                        b"ICRD" => "date",
                        b"IPRD" => "product",
                        b"ISFT" => "software",
                        b"ICOP" => "copyright",
                        _ => "",
                    };
                    if let Some(t) = text(&data[i + 8..i + 8 + len]).filter(|_| !name.is_empty()) {
                        meta.insert(name.into(), t.into());
                    }
                    i += 8 + len + (len & 1);
                }
            }
            b"bext" if n >= 330 => {
                for (name, range) in [
                    ("description", 0..256),
                    ("originator", 256..288),
                    ("date", 320..330),
                ] {
                    if let Some(t) = text(&data[range]) {
                        meta.entry(name).or_insert(t.into());
                    }
                }
            }
            _ => {}
        }
        p = at + n + (n & 1);
    }
    let ((code, channels, rate, align, bits), size) =
        format.zip(size).ok_or("Missing WAV format or data")?;
    if channels == 0 || rate == 0 || align == 0 {
        return Err("Invalid WAV format".into());
    }
    let frames = size / align;
    let taps = (frames * crate::RATE as usize).div_ceil(rate);
    let fits = channels == 1
        && (8_000..=384_000).contains(&rate)
        && (1..=crate::ir::MAX_TAPS).contains(&taps)
        && matches!(code, 1 | 3);
    let encoding = match code {
        1 => "PCM",
        3 => "IEEE float",
        _ => "Unsupported",
    };
    Ok(json!({
        "sample_rate": rate, "bits": bits, "channels": channels, "frames": frames,
        "duration_ms": 1000.0 * frames as f64 / rate as f64, "encoding": encoding,
        "engine_rate": crate::RATE, "engine_frames": fits.then_some(taps),
        "engine_duration_ms": fits.then_some(taps as f64 / 48.0),
        "compatible": fits, "metadata": meta,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drive_is_that_of_the_file() {
        let p = std::env::temp_dir().join(format!("sutge-drive-{}.nam", std::process::id()));
        let long = "0,".repeat(20000);
        for (text, is) in [
            (
                r#"{"metadata": {"gain": 0.4}, "weights": [1]}"#.into(),
                Some(0.4),
            ),
            (r#"{"a\"}": 1, "metadata" : {"gain": 1}}"#.into(), Some(1.0)),
            // The model inside comes first, but it is not the one asked for.
            (
                r#"{"config": {"metadata": {"gain": 0.1}}, "metadata": {"gain": 0.7}}"#.into(),
                Some(0.7),
            ),
            (
                format!(r#"{{"weights": [{long}0], "metadata": {{"gain": 0.2}}}}"#),
                Some(0.2),
            ),
            (r#"{"metadata": {"gain": null}}"#.into(), None),
            (r#"{"metadata": {"gain": 7}}"#.into(), None),
            (r#"{"metadata": null}"#.into(), None),
            ("nothing".into(), None),
        ] {
            let text: String = text;
            std::fs::write(&p, &text).unwrap();
            assert_eq!(drive(&p), is, "{}", &text[..text.len().min(70)]);
        }
        std::fs::remove_file(p).unwrap();
    }
}
