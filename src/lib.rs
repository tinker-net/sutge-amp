//! SUTGE Amp engine: NAM A1/A2 captures and cabinet IRs, nothing generic.
#[cfg(not(target_arch = "aarch64"))]
compile_error!("SUTGE Amp only targets the Raspberry Pi 5 (aarch64)");

pub mod amp;
pub mod chain;
pub mod device;
pub mod http;
pub mod ir;
pub mod nam;
pub mod pcm;
pub mod rt;
pub mod serve;
pub mod store;
pub mod wav;

pub const RATE: u32 = 48_000;
/// Largest audio period. Periods are multiples of [`FRAME_STEP`].
pub const MAX_BLOCK: usize = 64;
pub const FRAME_STEP: usize = 8;
