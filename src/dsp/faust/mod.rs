//! Reverbs and tape written in Faust and compiled to Rust by `tools/faust.sh`.
//! The sources and their licences are in `dsp/`. Do not edit the output.
use std::sync::Mutex;

/// One processor with a single control. `init` fills tables shared by the
/// type, so two threads must not run it at once.
pub trait Unit: Send {
    fn control(&mut self, v: f32);
    fn clear(&mut self);
    fn stereo(&mut self, input: [&[f32]; 2], out: [&mut [f32]; 2]);
}
static INIT: Mutex<()> = Mutex::new(());

macro_rules! unit {
    ($module:ident, $file:literal, $name:ident) => {
        #[allow(warnings, clippy::all)]
        mod $module {
            type F32 = f32;
            #[derive(Clone, Copy)]
            pub struct ParamIndex(pub i32);
            include!($file);
        }
        pub use $module::$name;
        impl $name {
            pub fn boxed() -> Box<Self> {
                let _one = INIT.lock().unwrap_or_else(|e| e.into_inner());
                let mut u = Box::new($name::new());
                u.init(crate::RATE as i32);
                u
            }
        }
    };
}
macro_rules! reverb {
    ($name:ident, $module:ident) => {
        impl Unit for $name {
            fn control(&mut self, v: f32) {
                self.set_param($module::ParamIndex(0), v);
            }
            fn clear(&mut self) {
                self.instance_clear();
            }
            fn stereo(&mut self, input: [&[f32]; 2], mut out: [&mut [f32]; 2]) {
                self.compute(input[0].len(), &input, &mut out);
            }
        }
    };
}
unit!(hall, "hall.rs", Hall);
unit!(plate, "plate.rs", Plate);
unit!(room, "room.rs", Room);
unit!(tape, "tape.rs", Tape);
reverb!(Hall, hall);
reverb!(Plate, plate);
reverb!(Room, room);

impl Tape {
    pub fn character(&mut self, v: f32) {
        self.set_param(tape::ParamIndex(0), v);
    }
    pub fn one(&mut self, x: f32) -> f32 {
        let mut y = [0.0];
        self.compute(1, &[[x]], &mut [&mut y]);
        y[0]
    }
}
