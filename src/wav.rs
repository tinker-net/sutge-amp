//! Mono WAV reader for impulse responses, with conversion to 48 kHz.
use crate::RATE;
use std::path::Path;

pub fn load_ir(path: &Path) -> Result<Vec<f32>, String> {
    let raw = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let (rate, x) = parse(&raw).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(if rate == RATE { x } else { resample(&x, rate) })
}

pub fn parse(b: &[u8]) -> Result<(u32, Vec<f32>), String> {
    if b.len() < 12 || &b[..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err("not a WAV file".into());
    }
    let u16at = |p: usize| u16::from_le_bytes([b[p], b[p + 1]]);
    let u32at = |p: usize| u32::from_le_bytes([b[p], b[p + 1], b[p + 2], b[p + 3]]);
    let (mut p, mut format) = (12usize, None);
    while p + 8 <= b.len() {
        let (id, size, at) = (&b[p..p + 4], u32at(p + 4) as usize, p + 8);
        let end = at
            .checked_add(size)
            .filter(|&e| e <= b.len())
            .ok_or("truncated WAV")?;
        if id == b"fmt " && size >= 16 {
            let mut code = u16at(at);
            if code == 0xFFFE && size >= 26 {
                code = u16at(at + 24);
            }
            format = Some((code, u16at(at + 2), u32at(at + 4), u16at(at + 14)));
        } else if id == b"data" {
            let (code, channels, rate, bits) = format.ok_or("WAV data before format")?;
            if channels != 1 {
                return Err("an IR must be mono".into());
            }
            if !(8_000..=384_000).contains(&rate) {
                return Err("unsupported sample rate".into());
            }
            let d = &b[at..end];
            let int = |s: &[u8]| {
                let mut v = [0u8; 4];
                v[4 - s.len()..].copy_from_slice(s);
                (i32::from_le_bytes(v) as f64 / 2_147_483_648.0) as f32
            };
            let x: Vec<f32> = match (code, bits) {
                (1, 16 | 24 | 32) => d.chunks_exact(bits as usize / 8).map(int).collect(),
                (3, 32) => d
                    .chunks_exact(4)
                    .map(|s| f32::from_le_bytes(s.try_into().unwrap()))
                    .collect(),
                _ => return Err("unsupported WAV encoding".into()),
            };
            if x.is_empty() || x.iter().any(|v| !v.is_finite()) {
                return Err("empty or invalid audio".into());
            }
            return Ok((rate, x));
        }
        p = end + (size & 1);
    }
    Err("no audio data in WAV".into())
}

/// Windowed-sinc conversion that keeps the frequency response of an IR: the
/// samples are scaled by the rate ratio, as the convolution sums more of them.
fn resample(x: &[f32], rate: u32) -> Vec<f32> {
    const HALF: f64 = 64.0;
    let ratio = RATE as f64 / rate as f64;
    let cutoff = ratio.min(1.0);
    let reach = HALF / cutoff;
    let pi = std::f64::consts::PI;
    (0..(x.len() as f64 * ratio).ceil() as usize)
        .map(|i| {
            let t = i as f64 / ratio;
            let from = (t - reach).ceil().max(0.0) as usize;
            let to = ((t + reach).floor() as usize).min(x.len() - 1);
            let sum: f64 = (from..=to)
                .map(|j| {
                    let d = t - j as f64;
                    let a = pi * d * cutoff;
                    let sinc = if a.abs() < 1e-12 { 1.0 } else { a.sin() / a };
                    x[j] as f64 * cutoff * sinc * (0.5 + 0.5 * (pi * d / reach).cos())
                })
                .sum();
            (sum / ratio) as f32
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn magnitude(x: &[f32], hz: f64, rate: f64) -> f64 {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, v) in x.iter().enumerate() {
            let a = 2.0 * std::f64::consts::PI * hz * i as f64 / rate;
            re += *v as f64 * a.cos();
            im += *v as f64 * a.sin();
        }
        re.hypot(im)
    }
    #[test]
    fn resampling_keeps_the_response() {
        let x: Vec<f32> = (0..2000)
            .map(|i| {
                if i < 100 {
                    0.0
                } else {
                    (-(i as f32 - 100.0) / 90.0).exp() * (i as f32 * 0.3).sin()
                }
            })
            .collect();
        for rate in [44_100, 96_000] {
            let y = resample(&x, rate);
            for hz in [80.0, 1000.0, 5000.0, 10_000.0] {
                let d = 20.0 * (magnitude(&y, hz, 48e3) / magnitude(&x, hz, rate as f64)).log10();
                assert!(d.abs() < 0.02, "{rate} Hz IR at {hz} Hz: {d:.4} dB");
            }
        }
    }
    #[test]
    fn rejects_garbage() {
        assert!(parse(b"RIFF").is_err());
        assert!(parse(&[0; 64]).is_err());
        let mut w = b"RIFF\0\0\0\0WAVEdata".to_vec();
        w.extend(u32::MAX.to_le_bytes());
        assert!(parse(&w).is_err());
    }
}
