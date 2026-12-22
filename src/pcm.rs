//! Full-duplex Pisound stream through libasound: S32, stereo, 48 kHz.
use crate::RATE;
use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void, CStr, CString};

type Pcm = *mut c_void;
#[link(name = "asound")]
extern "C" {
    fn snd_pcm_open(pcm: *mut Pcm, name: *const c_char, stream: c_int, mode: c_int) -> c_int;
    fn snd_pcm_close(pcm: Pcm) -> c_int;
    fn snd_pcm_hw_params_malloc(p: *mut *mut c_void) -> c_int;
    fn snd_pcm_hw_params_free(p: *mut c_void);
    fn snd_pcm_hw_params_any(pcm: Pcm, p: *mut c_void) -> c_int;
    fn snd_pcm_hw_params_set_access(pcm: Pcm, p: *mut c_void, v: c_int) -> c_int;
    fn snd_pcm_hw_params_set_format(pcm: Pcm, p: *mut c_void, v: c_int) -> c_int;
    fn snd_pcm_hw_params_set_channels(pcm: Pcm, p: *mut c_void, v: c_uint) -> c_int;
    fn snd_pcm_hw_params_set_rate(pcm: Pcm, p: *mut c_void, v: c_uint, dir: c_int) -> c_int;
    fn snd_pcm_hw_params_set_period_size(pcm: Pcm, p: *mut c_void, v: c_ulong, dir: c_int)
        -> c_int;
    fn snd_pcm_hw_params_set_buffer_size(pcm: Pcm, p: *mut c_void, v: c_ulong) -> c_int;
    fn snd_pcm_hw_params(pcm: Pcm, p: *mut c_void) -> c_int;
    fn snd_pcm_sw_params_malloc(p: *mut *mut c_void) -> c_int;
    fn snd_pcm_sw_params_free(p: *mut c_void);
    fn snd_pcm_sw_params_current(pcm: Pcm, p: *mut c_void) -> c_int;
    fn snd_pcm_sw_params_set_avail_min(pcm: Pcm, p: *mut c_void, v: c_ulong) -> c_int;
    fn snd_pcm_sw_params_set_start_threshold(pcm: Pcm, p: *mut c_void, v: c_ulong) -> c_int;
    fn snd_pcm_sw_params(pcm: Pcm, p: *mut c_void) -> c_int;
    fn snd_pcm_link(a: Pcm, b: Pcm) -> c_int;
    fn snd_pcm_prepare(pcm: Pcm) -> c_int;
    fn snd_pcm_start(pcm: Pcm) -> c_int;
    fn snd_pcm_drop(pcm: Pcm) -> c_int;
    fn snd_pcm_wait(pcm: Pcm, ms: c_int) -> c_int;
    fn snd_pcm_readi(pcm: Pcm, buf: *mut c_void, frames: c_ulong) -> c_long;
    fn snd_pcm_writei(pcm: Pcm, buf: *const c_void, frames: c_ulong) -> c_long;
    fn snd_pcm_delay(pcm: Pcm, frames: *mut c_long) -> c_int;
    fn snd_strerror(e: c_int) -> *const c_char;
}
const PLAYBACK: c_int = 0;
const CAPTURE: c_int = 1;
const NONBLOCK: c_int = 1;
const RW_INTERLEAVED: c_int = 3;
const S32_LE: c_int = 10;

#[derive(Debug)]
pub struct Error(pub String);
fn check(rc: c_int, what: &str) -> Result<(), Error> {
    if rc >= 0 {
        return Ok(());
    }
    // SAFETY: snd_strerror returns a static string.
    let text = unsafe { CStr::from_ptr(snd_strerror(rc)) }.to_string_lossy();
    Err(Error(format!("{what}: {text}")))
}

struct Handle(Pcm);
// SAFETY: libasound handles may move between threads; they are not shared.
unsafe impl Send for Handle {}
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: opened by `open` and closed only here.
        unsafe { snd_pcm_close(self.0) };
    }
}

fn open(device: &CStr, stream: c_int, period: usize, periods: usize) -> Result<Handle, Error> {
    // SAFETY: every pointer comes from the matching libasound allocator and is
    // freed once; the handle closes itself on early return.
    unsafe {
        let mut raw = std::ptr::null_mut();
        check(
            snd_pcm_open(&mut raw, device.as_ptr(), stream, NONBLOCK),
            "open",
        )?;
        let h = Handle(raw);
        let mut hw = std::ptr::null_mut();
        check(snd_pcm_hw_params_malloc(&mut hw), "hw params")?;
        let set = || {
            check(snd_pcm_hw_params_any(raw, hw), "hw params")?;
            check(
                snd_pcm_hw_params_set_access(raw, hw, RW_INTERLEAVED),
                "access",
            )?;
            check(snd_pcm_hw_params_set_format(raw, hw, S32_LE), "format")?;
            check(snd_pcm_hw_params_set_channels(raw, hw, 2), "channels")?;
            check(snd_pcm_hw_params_set_rate(raw, hw, RATE, 0), "rate")?;
            check(
                snd_pcm_hw_params_set_period_size(raw, hw, period as _, 0),
                "period",
            )?;
            check(
                snd_pcm_hw_params_set_buffer_size(raw, hw, (period * periods) as _),
                "buffer",
            )?;
            check(snd_pcm_hw_params(raw, hw), "apply hw params")
        };
        let result = set();
        snd_pcm_hw_params_free(hw);
        result?;
        let mut sw = std::ptr::null_mut();
        check(snd_pcm_sw_params_malloc(&mut sw), "sw params")?;
        let set = || {
            check(snd_pcm_sw_params_current(raw, sw), "sw params")?;
            check(
                snd_pcm_sw_params_set_avail_min(raw, sw, period as _),
                "avail min",
            )?;
            // Only an explicit start may start the stream.
            check(
                snd_pcm_sw_params_set_start_threshold(raw, sw, c_long::MAX as _),
                "start",
            )?;
            check(snd_pcm_sw_params(raw, sw), "apply sw params")
        };
        let result = set();
        snd_pcm_sw_params_free(sw);
        result?;
        Ok(h)
    }
}

pub struct Duplex {
    cap: Handle,
    play: Handle,
    linked: bool,
    period: usize,
    periods: usize,
    silence: Vec<i32>,
}

impl Duplex {
    pub fn open(device: &str, period: usize, periods: usize) -> Result<Self, Error> {
        let name = CString::new(device).map_err(|_| Error("invalid device name".into()))?;
        let cap = open(&name, CAPTURE, period, periods)?;
        let play = open(&name, PLAYBACK, period, periods)?;
        // SAFETY: both handles are open.
        let linked = unsafe { snd_pcm_link(cap.0, play.0) } == 0;
        Ok(Self {
            cap,
            play,
            linked,
            period,
            periods,
            silence: vec![0; period * 2],
        })
    }
    /// (Re)start both directions with a full buffer of silence to play, so the
    /// latency is the same after every start.
    pub fn start(&mut self) -> Result<(), Error> {
        // SAFETY: handles are open; `silence` holds one stereo period.
        unsafe {
            snd_pcm_drop(self.cap.0);
            check(snd_pcm_prepare(self.cap.0), "prepare capture")?;
            if !self.linked {
                snd_pcm_drop(self.play.0);
                check(snd_pcm_prepare(self.play.0), "prepare playback")?;
            }
            for _ in 0..self.periods {
                let n = snd_pcm_writei(self.play.0, self.silence.as_ptr().cast(), self.period as _);
                if n != self.period as c_long {
                    check(n as c_int, "fill playback")?;
                    return Err(Error("fill playback: short write".into()));
                }
            }
            check(snd_pcm_start(self.cap.0), "start capture")?;
            if !self.linked {
                check(snd_pcm_start(self.play.0), "start playback")?;
            }
        }
        Ok(())
    }
    fn transfer(&mut self, write: bool, buf: &mut [i32]) -> Result<bool, Error> {
        assert_eq!(buf.len(), self.period * 2);
        let pcm = if write { self.play.0 } else { self.cap.0 };
        let mut done = 0;
        while done < self.period {
            let left = (self.period - done) as c_ulong;
            // SAFETY: `done < period`, so the pointer and count stay in `buf`.
            let n = unsafe {
                let p = buf.as_mut_ptr().add(done * 2).cast::<c_void>();
                if write {
                    snd_pcm_writei(pcm, p, left)
                } else {
                    snd_pcm_readi(pcm, p, left)
                }
            };
            match n as c_int {
                n if n > 0 => done += n as usize,
                0 => {}
                e if e == -libc::EAGAIN => {
                    // SAFETY: valid handle. One second without audio is a dead device.
                    match unsafe { snd_pcm_wait(pcm, 1000) } {
                        0 => return Err(Error("the sound card stopped answering".into())),
                        e if e == -libc::EPIPE || e == -libc::ESTRPIPE => return Ok(false),
                        e if e == -libc::EINTR => {}
                        e => check(e, "wait")?,
                    }
                }
                e if e == -libc::EPIPE || e == -libc::ESTRPIPE => return Ok(false),
                e if e == -libc::EINTR => {}
                e => check(e, if write { "playback" } else { "capture" })?,
            }
        }
        Ok(true)
    }
    /// `Ok(false)` reports an xrun: call [`Duplex::start`] again.
    pub fn read(&mut self, buf: &mut [i32]) -> Result<bool, Error> {
        self.transfer(false, buf)
    }
    pub fn write(&mut self, buf: &mut [i32]) -> Result<bool, Error> {
        self.transfer(true, buf)
    }
    /// Frames waiting to be read and to be played.
    pub fn waiting(&self) -> [Option<i64>; 2] {
        [self.cap.0, self.play.0].map(|pcm| {
            let mut d: c_long = 0;
            // SAFETY: valid handle and output pointer.
            (unsafe { snd_pcm_delay(pcm, &mut d) } == 0 && d >= 0).then_some(d as i64)
        })
    }
}
impl Drop for Duplex {
    fn drop(&mut self) {
        // SAFETY: handles are still open here.
        unsafe {
            snd_pcm_drop(self.play.0);
            snd_pcm_drop(self.cap.0);
        }
    }
}
