use serde_json::json;

pub struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        ((self.0 >> 40) as f64 / (1u64 << 23) as f64 - 1.0) as f32
    }
}
pub fn a1_json(w: &[f32]) -> serde_json::Value {
    let d: Vec<usize> = (0..10).map(|i| 1 << i).collect();
    let l = |c: usize| json!({"channels": c, "kernel_size": 3, "dilations": d, "activation": "Tanh", "gated": false});
    json!({"architecture": "WaveNet", "config": {"layers": [l(16), l(8)]}, "weights": w, "sample_rate": 48000})
}
