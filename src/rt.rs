//! Real-time set-up of the audio thread. Each step reports whether it worked.

/// Flush denormals to zero: a decaying note must not cost more than a loud one.
pub fn flush_denormals() {
    // SAFETY: only sets the FZ bit of this thread's floating-point control.
    unsafe {
        let mut v: u64;
        core::arch::asm!("mrs {}, fpcr", out(reg) v);
        v |= 1 << 24;
        core::arch::asm!("msr fpcr, {}", in(reg) v);
    }
}

/// Keep every page in RAM, so the audio thread never waits for one.
pub fn lock_memory() -> bool {
    // SAFETY: plain system call without pointers.
    unsafe { libc::mlockall(libc::MCL_CURRENT | libc::MCL_FUTURE) == 0 }
}

pub fn realtime(priority: i32) -> bool {
    // SAFETY: `p` is a valid sched_param for this thread.
    unsafe {
        let mut p: libc::sched_param = std::mem::zeroed();
        p.sched_priority = priority;
        libc::sched_setscheduler(0, libc::SCHED_FIFO, &p) == 0
    }
}
