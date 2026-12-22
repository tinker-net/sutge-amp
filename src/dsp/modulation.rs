//! Chorus, tremolo, harmonic tremolo and phaser.
use super::{Line, Mix, SR};
use std::f32::consts::{PI, TAU};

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
    dark: f32,
    feedback: f32,
    stages: [f32; 4],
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
            dark: 0.0,
            feedback: 0.0,
            stages: [0.0; 4],
        }
    }
    pub fn run(&mut self, amount: f32, rate: f32, depth: f32, x: &mut [f32]) {
        // Only the chorus is a blend. The others are whole from the middle of
        // the control: diluted in the plain guitar they barely exist.
        let amount = match self.kind {
            Kind::Chorus => amount,
            _ => (2.0 * amount).min(1.0),
        };
        // The same detuning at any speed: 20 cents at most, not a seasick wobble.
        let sway = depth * (0.0116 * SR / (TAU * rate.max(0.05))).min(250.0);
        for v in x {
            if !self.mix.active(amount, 2400) {
                return;
            }
            let dry = *v;
            let input = if amount > 0.0 { dry } else { 0.0 };
            self.phase = (self.phase + rate / SR).fract();
            let turn = |offset: f32| (TAU * (self.phase + offset)).sin();
            let lfo = turn(0.0);
            // How closed the tremolo is: rounder than a sine, like a lamp.
            let half = 0.5 + 0.5 * lfo;
            let shut = half * half * (3.0 - 2.0 * half);
            // Gives back some of the loudness that the tremolo takes.
            let lift = 1.0 + 0.2 * depth;
            let wet = match self.kind {
                Kind::Chorus => {
                    // Three voices that drift apart; the bass stays in place.
                    self.low += 0.018 * (input - self.low);
                    self.line.write(input - self.low);
                    let voices = self.line.cubic(337.0 + sway * lfo)
                        + self.line.cubic(463.0 + sway * turn(1.0 / 3.0))
                        + self.line.cubic(619.0 + sway * turn(2.0 / 3.0));
                    self.dark += 0.62 * (0.6 * voices - self.dark);
                    self.low + self.dark
                }
                Kind::Tremolo => dry * lift * (1.0 - depth * shut),
                Kind::Harmonic => {
                    self.low += 0.088 * (input - self.low);
                    lift * (self.low * (1.0 - depth * shut)
                        + (input - self.low) * (1.0 - depth * (1.0 - shut)))
                }
                Kind::Phaser => {
                    // The sweep moves by octaves, as the ear counts.
                    let t = PI / SR * 700.0 * (1.9 * depth * lfo).exp2();
                    let g = (1.0 - t) / (1.0 + t);
                    let mut s = input + 0.35 * self.feedback;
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
        (self.low, self.dark, self.feedback, self.stages) = (0.0, 0.0, 0.0, [0.0; 4]);
    }
}
