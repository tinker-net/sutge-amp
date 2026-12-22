//! The NEON engine against a plain f64 model of the same networks, with
//! random weights, so the suite needs no commercial capture.
use serde_json::json;
use sutge_amp::nam::{a1, a2, Capture, Size};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        ((self.0 >> 40) as f64 / (1u64 << 23) as f64 - 1.0) as f32
    }
}

struct RefLayer {
    k: usize,
    d: usize,
    c: usize,
    w: Vec<f64>,
    past: Vec<Vec<f64>>,
}
impl RefLayer {
    fn len(c: usize, k: usize) -> usize {
        c * c * (k + 1) + 3 * c
    }
    /// One sample, straight from the definition.
    fn step(&mut self, h: &mut [f64], x: f64, head: &mut [f64], act: fn(f64) -> f64) {
        let (c, k) = (self.c, self.k);
        self.past.push(h.to_vec());
        let now = self.past.len() - 1;
        let (bias, mixin) = (c * c * k, c * c * k + c);
        let (res, res_bias) = (mixin + c, mixin + c + c * c);
        let a: Vec<f64> = (0..c)
            .map(|o| {
                let mut z = self.w[bias + o] + self.w[mixin + o] * x;
                for t in 0..k {
                    if let Some(at) = now.checked_sub((k - 1 - t) * self.d) {
                        for i in 0..c {
                            z += self.w[(o * c + i) * k + t] * self.past[at][i];
                        }
                    }
                }
                act(z)
            })
            .collect();
        for o in 0..c {
            head[o] += a[o];
            h[o] +=
                self.w[res_bias + o] + (0..c).map(|i| self.w[res + o * c + i] * a[i]).sum::<f64>();
        }
    }
}
fn take(w: &mut &[f32], n: usize) -> Vec<f64> {
    let (a, b) = w.split_at(n);
    *w = b;
    a.iter().map(|v| *v as f64).collect()
}
fn layers(w: &mut &[f32], c: usize, shape: &[(usize, usize)]) -> Vec<RefLayer> {
    let make = |&(k, d): &(usize, usize)| RefLayer {
        k,
        d,
        c,
        w: take(w, RefLayer::len(c, k)),
        past: vec![],
    };
    shape.iter().map(make).collect()
}
fn mix(m: &[f64], x: &[f64]) -> Vec<f64> {
    m.chunks(x.len())
        .map(|r| r.iter().zip(x).map(|(a, b)| a * b).sum())
        .collect()
}

fn ref_a1(mut w: &[f32], input: &[f32]) -> Vec<f64> {
    let w = &mut w;
    let shape: Vec<_> = (0..10).map(|i| (3, 1 << i)).collect();
    let expand = take(w, 16);
    let mut s1 = layers(w, 16, &shape);
    let (h1, reduce) = (take(w, 128), take(w, 128));
    let mut s2 = layers(w, 8, &shape);
    let (h2, tail) = (take(w, 8), take(w, 2));
    input
        .iter()
        .map(|&x| {
            let x = x as f64;
            let (mut h, mut head) = (mix(&expand, &[x]), vec![0.0; 16]);
            s1.iter_mut()
                .for_each(|l| l.step(&mut h, x, &mut head, f64::tanh));
            let (mut h, mut head) = (mix(&reduce, &h), mix(&h1, &head));
            s2.iter_mut()
                .for_each(|l| l.step(&mut h, x, &mut head, f64::tanh));
            tail[1] * (tail[0] + mix(&h2, &head)[0])
        })
        .collect()
}
fn ref_a2(mut w: &[f32], c: usize, input: &[f32]) -> Vec<f64> {
    let w = &mut w;
    let shape: Vec<_> = a2::KERNELS.into_iter().zip(a2::DILATIONS).collect();
    let expand = take(w, c);
    let mut s = layers(w, c, &shape);
    let (taps, tail) = (take(w, 16 * c), take(w, 2));
    let mut heads: Vec<Vec<f64>> = vec![vec![0.0; c]; 15];
    let leaky = |z: f64| if z >= 0.0 { z } else { 0.01f32 as f64 * z };
    input
        .iter()
        .map(|&x| {
            let x = x as f64;
            let (mut h, mut head) = (mix(&expand, &[x]), vec![0.0; c]);
            s.iter_mut()
                .for_each(|l| l.step(&mut h, x, &mut head, leaky));
            heads.push(head);
            let last = &heads[heads.len() - 16..];
            let y: f64 = (0..c)
                .map(|i| (0..16).map(|k| taps[i * 16 + k] * last[k][i]).sum::<f64>())
                .sum();
            tail[1] * (tail[0] + y)
        })
        .collect()
}

fn a1_json(w: &[f32]) -> serde_json::Value {
    let d: Vec<usize> = (0..10).map(|i| 1 << i).collect();
    let l = |c: usize| json!({"channels": c, "kernel_size": 3, "dilations": d, "activation": "Tanh", "gated": false});
    json!({"architecture": "WaveNet", "config": {"layers": [l(16), l(8)]}, "weights": w, "sample_rate": 48000})
}
fn a2_json(full: &[f32], lite: &[f32]) -> serde_json::Value {
    let m = |c: usize, w: &[f32]| {
        json!({"architecture": "WaveNet", "sample_rate": 48000, "weights": w,
        "metadata": {"input_level_dbu": 15.0},
        "config": {"layers": [{"channels": c, "bottleneck": c, "kernel_sizes": a2::KERNELS.to_vec(),
            "dilations": a2::DILATIONS.to_vec(), "activation": {"type": "LeakyReLU", "negative_slope": 0.01}}]}})
    };
    json!({"architecture": "SlimmableContainer", "config": {"submodels": [
        {"max_value": 0.5, "model": m(3, lite)}, {"max_value": 1, "model": m(8, full)}]}})
}
fn signal(n: usize) -> Vec<f32> {
    let mut r = Rng(9);
    (0..n)
        .map(|i| 0.5 * (i as f32 * 0.02).sin() + 0.2 * r.next())
        .collect()
}
/// Silence first, so the reference also starts from its settled state.
fn check(json: &serde_json::Value, size: Size, settle: usize, want: impl Fn(&[f32]) -> Vec<f64>) {
    let x = signal(8000);
    let mut padded = vec![0.0; settle];
    padded.extend(&x);
    let want = &want(&padded)[settle..];
    for block in [8, 16, 32, 64] {
        let mut c = Capture::parse(json.to_string().as_bytes(), size).unwrap();
        let mut y = vec![0.0; x.len()];
        for (x, y) in x.chunks(block).zip(y.chunks_mut(block)) {
            c.process(x, y);
        }
        let mean = want.iter().sum::<f64>() / want.len() as f64;
        let e: f64 = want
            .iter()
            .zip(&y)
            .map(|(a, b)| (a - *b as f64).powi(2))
            .sum();
        let s: f64 = want.iter().map(|a| (a - mean).powi(2)).sum();
        let db = 10.0 * (e / s).log10();
        println!("{} block {block}: {db:.1} dB", c.kind());
        assert!(db < -100.0, "{} block {block}: {db:.1} dB", c.kind());
    }
}

#[test]
fn a1_matches_the_reference() {
    let mut r = Rng(1);
    let w: Vec<f32> = (0..a1::WEIGHTS).map(|_| 0.2 * r.next()).collect();
    check(&a1_json(&w), Size::Full, a1::RECEPTIVE, |x| ref_a1(&w, x));
}
#[test]
fn a2_matches_the_reference() {
    let mut r = Rng(2);
    let full: Vec<f32> = (0..a2::Full::WEIGHTS).map(|_| 0.12 * r.next()).collect();
    let lite: Vec<f32> = (0..a2::Lite::WEIGHTS).map(|_| 0.2 * r.next()).collect();
    assert_eq!((full.len(), lite.len()), (12_146, 1_871));
    let j = a2_json(&full, &lite);
    check(&j, Size::Full, a2::RECEPTIVE, |x| ref_a2(&full, 8, x));
    check(&j, Size::Lite, a2::RECEPTIVE, |x| ref_a2(&lite, 3, x));
    assert_eq!(
        Capture::parse(j.to_string().as_bytes(), Size::Full)
            .unwrap()
            .input_level_dbu,
        Some(15.0)
    );
}
#[test]
fn refuses_what_it_does_not_support() {
    let w = vec![0.0; a1::WEIGHTS];
    let mut j = a1_json(&w);
    j["sample_rate"] = json!(44_100);
    assert!(Capture::parse(j.to_string().as_bytes(), Size::Full).is_err());
    let mut j = a1_json(&w[1..]);
    assert!(Capture::parse(j.to_string().as_bytes(), Size::Full).is_err());
    j = a1_json(&w);
    j["config"]["layers"][0]["activation"] = json!("ReLU");
    assert!(Capture::parse(j.to_string().as_bytes(), Size::Full).is_err());
    assert!(
        Capture::parse(b"{}", Size::Full).is_err() && Capture::parse(b"[", Size::Full).is_err()
    );
}
