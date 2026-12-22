//! `.nam` captures. Exactly two shapes are accepted, A1 standard and A2;
//! anything else is refused with a clear message instead of a slow path.
pub mod a1;
pub mod a2;
pub mod kernel;

use crate::{FRAME_STEP, MAX_BLOCK, RATE};
use serde_json::Value;
use std::path::Path;

/// Which network of an A2 capture to run. A1 has only one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Full,
    Lite,
}

enum Net {
    A1(Box<a1::A1>),
    Full(Box<a2::Full>),
    Lite(Box<a2::Lite>),
}

pub struct Capture {
    net: Net,
    /// Analogue level, in dBu, that the capture expects at digital full scale.
    pub input_level_dbu: Option<f32>,
    pub output_level_dbu: Option<f32>,
    pub loudness: Option<f32>,
}

impl Capture {
    pub fn load(path: &Path, size: Size) -> Result<Self, String> {
        let text = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&text, size).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn parse(json: &[u8], size: Size) -> Result<Self, String> {
        let root: Value =
            serde_json::from_slice(json).map_err(|e| format!("not a capture: {e}"))?;
        let model = match root["architecture"].as_str() {
            Some("WaveNet") => &root,
            Some("SlimmableContainer") => {
                let subs = root["config"]["submodels"]
                    .as_array()
                    .ok_or("no submodels")?;
                // Submodels go from the smallest to the largest.
                match size {
                    Size::Lite => subs.first(),
                    Size::Full => subs.last(),
                }
                .map(|s| &s["model"])
                .ok_or("no submodels")?
            }
            other => return Err(format!("unsupported architecture {other:?}")),
        };
        if let Some(sr) = model["sample_rate"].as_f64() {
            if sr != RATE as f64 {
                return Err(format!("capture made at {sr} Hz; only 48 kHz is supported"));
            }
        }
        let weights = model["weights"]
            .as_array()
            .ok_or("no weights")?
            .iter()
            .map(|v| v.as_f64().map(|v| v as f32).filter(|v| v.is_finite()))
            .collect::<Option<Vec<f32>>>()
            .ok_or("invalid weight")?;
        let layers = model["config"]["layers"].as_array().ok_or("no layers")?;
        let net = if is_a1(layers) && weights.len() == a1::WEIGHTS {
            Net::A1(Box::new(a1::A1::new(&weights)))
        } else if is_a2(layers, 8) && weights.len() == a2::Full::WEIGHTS {
            Net::Full(Box::new(a2::Full::new(&weights)))
        } else if is_a2(layers, 3) && weights.len() == a2::Lite::WEIGHTS {
            Net::Lite(Box::new(a2::Lite::new(&weights)))
        } else {
            return Err("only A1 standard and A2 captures are supported".into());
        };
        let meta = |key: &str| {
            [&root, model]
                .iter()
                .find_map(|m| m["metadata"][key].as_f64())
                .map(|v| v as f32)
                .filter(|v| v.is_finite())
        };
        let mut c = Capture {
            net,
            input_level_dbu: meta("input_level_dbu"),
            output_level_dbu: meta("output_level_dbu"),
            loudness: meta("loudness"),
        };
        c.settle();
        Ok(c)
    }

    pub fn kind(&self) -> &'static str {
        match self.net {
            Net::A1(_) => "A1",
            Net::Full(_) => "A2 Full",
            Net::Lite(_) => "A2 Lite",
        }
    }

    /// Forget everything at once. Quick enough for the audio thread, but the
    /// output is only right again after a receptive field of audio.
    pub fn clear(&mut self) {
        match &mut self.net {
            Net::A1(m) => m.clear(),
            Net::Full(m) => m.clear(),
            Net::Lite(m) => m.clear(),
        }
    }

    /// Return to the state left by a long silence.
    pub fn settle(&mut self) {
        self.clear();
        let n = match self.net {
            Net::A1(_) => a1::RECEPTIVE,
            _ => a2::RECEPTIVE,
        };
        let (zero, mut sink) = ([0.0; MAX_BLOCK], [0.0; MAX_BLOCK]);
        for _ in 0..n.div_ceil(MAX_BLOCK) {
            self.process(&zero, &mut sink);
        }
    }

    /// Process one block. Allocates nothing and never blocks.
    pub fn process(&mut self, input: &[f32], out: &mut [f32]) {
        let n = input.len();
        assert!(n == out.len() && n <= MAX_BLOCK && n % FRAME_STEP == 0);
        match &mut self.net {
            Net::A1(m) => m.process(input, out),
            Net::Full(m) => m.process(input, out),
            Net::Lite(m) => m.process(input, out),
        }
    }
}

fn ints(v: &Value) -> Vec<usize> {
    let a = v.as_array().map(Vec::as_slice).unwrap_or(&[]);
    a.iter().map(|v| v.as_u64().unwrap_or(0) as usize).collect()
}

fn is_a1(layers: &[Value]) -> bool {
    let dilations: Vec<usize> = (0..10).map(|i| 1 << i).collect();
    layers.len() == 2
        && layers.iter().zip([16, 8]).all(|(l, channels)| {
            l["channels"] == channels
                && l["kernel_size"] == 3
                && l["activation"] == "Tanh"
                && l["gated"] != true
                && ints(&l["dilations"]) == dilations
        })
}

fn is_a2(layers: &[Value], channels: usize) -> bool {
    let leaky = |a: &Value| {
        a["type"] == "LeakyReLU"
            && a["negative_slope"]
                .as_f64()
                .is_some_and(|s| (s - 0.01).abs() < 1e-9)
    };
    layers.len() == 1 && {
        let l = &layers[0];
        let a = &l["activation"];
        l["channels"] == channels
            && l["bottleneck"]
                .as_u64()
                .is_none_or(|b| b as usize == channels)
            && ints(&l["dilations"]) == a2::DILATIONS
            && ints(&l["kernel_sizes"]) == a2::KERNELS
            && a.as_array()
                .map_or_else(|| leaky(a), |v| v.iter().all(leaky))
    }
}
