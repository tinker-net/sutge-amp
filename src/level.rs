//! How loud the guitar must reach a capture.
//!
//! A capture behaves like the real amplifier only if it gets the level that it
//! was recorded with. Many files declare it: the level in dBu that full scale
//! stands for. The level of the Pisound is known too, so the difference is what
//! has to be corrected. The whole chain works at [`REFERENCE`], and so the amp
//! gets the right level whether a pedal is on or off.
use crate::preset::Stage;

/// Full scale of the Pisound with GAIN at minimum: 2.5 V peak to peak.
pub const CARD: f32 = 1.14;
/// What Amalgam Audio publishes for its captures. Older files do not say it, but
/// 30 amplifiers present in both formats agree within 1 dB on average.
pub const REFERENCE: f32 = 15.0;

/// Levels declared by a file: of its input and of its output.
pub type Declared = [Option<f32>; 2];

/// Gains for a whole chain, linear.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub guitar: f32,
    pub stages: Vec<[f32; 2]>,
    /// Some file did not declare its level.
    pub estimated: bool,
}

pub fn gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// `None` leaves everything as it is: there are no captures, or none of them has
/// a known level. One that does not declare it gets the guitar just as the card
/// gives it, and changes nothing for the others: an amplifier must break up the
/// same with an unknown pedal before it, switched off, or without one.
pub fn plan(chain: &[(&Stage, Declared)]) -> Option<Plan> {
    let mut p = Plan {
        guitar: gain(CARD - REFERENCE),
        stages: vec![],
        estimated: false,
    };
    let mut known = false;
    for (s, declared) in chain {
        let [input, output] = declared.map(|v| v.filter(|v| (-20.0..=40.0).contains(v)));
        let input = match input {
            Some(v) => v,
            None if s.path.to_lowercase().contains("amalgam") => {
                p.estimated = true;
                REFERENCE
            }
            None => {
                let back = if s.amp { 1.0 } else { p.guitar };
                p.stages.push([gain(REFERENCE - CARD), back]);
                continue;
            }
        };
        known = true;
        // Only what a pedal sends to the next one matters: after the
        // amplifier, volume is a matter of taste.
        let output = output.filter(|_| !s.amp).unwrap_or(REFERENCE);
        p.stages
            .push([gain(REFERENCE - input), gain(output - REFERENCE)]);
    }
    known.then_some(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage(path: &str, amp: bool) -> Stage {
        Stage {
            path: path.into(),
            lite: false,
            amp,
            stomp: false,
            cab: 0,
            trims: [0.0; 2],
        }
    }
    fn db(g: f32) -> f32 {
        20.0 * g.log10()
    }

    #[test]
    fn known_estimated_and_unknown() {
        let a2 = stage("Amps/A2/x.nam", true);
        let a1 = stage("Amps/Amalgam Audio/A1/x.nam", true);
        let other = stage("Pedals/y.nam", false);

        let p = plan(&[(&a2, [Some(15.0), Some(14.0)])]).unwrap();
        assert!((db(p.guitar) + 13.86).abs() < 0.01 && !p.estimated);
        assert_eq!(p.stages, [[1.0, 1.0]]);

        // Same level, but not said by the file.
        let q = plan(&[(&a1, [None; 2])]).unwrap();
        assert!(q.estimated && q.guitar == p.guitar && q.stages == p.stages);

        // Another reference is corrected at its own input and output.
        let p = plan(&[(&other, [Some(12.0), Some(9.0)]), (&a1, [None; 2])]).unwrap();
        assert!((db(p.stages[0][0]) - 3.0).abs() < 1e-3);
        assert!((db(p.stages[0][1]) + 6.0).abs() < 1e-3);

        // An unknown pedal hears the guitar as it comes, and the amplifier
        // after it is still right.
        let p = plan(&[(&other, [None; 2]), (&a1, [None; 2])]).unwrap();
        assert!((db(p.guitar * p.stages[0][0])).abs() < 1e-3);
        assert!((db(p.stages[0][0] * p.stages[0][1])).abs() < 1e-3);
        assert_eq!(p.stages[1], q.stages[0]);
        assert_eq!(plan(&[(&other, [Some(f32::NAN), None])]), None);
        assert_eq!(plan(&[]), None);
    }
}
