//! Chorus, tremolo, harmonic tremolo and phaser.
use super::{Line, Mix, SR};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Tremolo,
    Harmonic,
    Phaser,
    Chorus,
}

pub struct Modulation {
    kind: Kind,
    line: Line,
    start: f32,
    phase: f32,
    mix: Mix,
    low: f32,
    feedback: f32,
    stages: [f32; 6],
}
impl Modulation {
    /// `phase` separates the two sides of a stereo pair, from 0 to 1.
    pub fn new(kind: Kind, phase: f32) -> Self {
        Self {
            kind,
            line: Line::new(1024),
            start: phase,
            phase,
            mix: Mix::default(),
            low: 0.0,
            feedback: 0.0,
            stages: [0.0; 6],
        }
    }
    pub fn run(&mut self, amount: f32, rate: f32, depth: f32, x: &mut [f32]) {
        for v in x {
            if !self.mix.active(amount, 2400) {
                return;
            }
            let dry = *v;
            let input = if amount > 0.0 { dry } else { 0.0 };
            self.phase = (self.phase + rate / SR).fract();
            let lfo = (TAU * self.phase).sin();
            let wet = match self.kind {
                Kind::Chorus => {
                    let w = self.line.cubic(576.0 + depth * 240.0 * lfo);
                    self.line.write(input);
                    w
                }
                Kind::Tremolo => dry * (1.0 - depth * 0.5 * (1.0 + lfo)),
                Kind::Harmonic => {
                    self.low += 0.088 * (input - self.low);
                    self.low * (1.0 - depth * 0.5 * (1.0 + lfo))
                        + (input - self.low) * (1.0 - depth * 0.5 * (1.0 - lfo))
                }
                Kind::Phaser => {
                    let g = 0.12 + 0.72 * (0.5 + 0.5 * lfo) * depth;
                    let mut s = input + 0.22 * self.feedback;
                    for z in &mut self.stages {
                        let y = *z - g * s;
                        *z = s + g * y;
                        s = y;
                    }
                    self.feedback = s;
                    0.5 * (dry + s)
                }
            };
            *v = dry + self.mix.wet.to(amount) * (wet - dry);
        }
    }
    pub fn clear(&mut self) {
        self.line.clear();
        self.mix = Mix::default();
        self.phase = self.start;
        (self.low, self.feedback, self.stages) = (0.0, 0.0, [0.0; 6]);
    }
}
