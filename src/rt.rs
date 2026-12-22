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

/// Keep every page in RAM, so the audio thread never waits for one. Under a
/// limited allowance this is refused: later allocations would fail instead.
pub fn lock_memory() -> bool {
    // SAFETY: plain system calls; `limit` is valid for writing.
    unsafe {
        let mut limit: libc::rlimit = std::mem::zeroed();
        let known = libc::getrlimit(libc::RLIMIT_MEMLOCK, &mut limit) == 0;
        let free = known && limit.rlim_cur == libc::RLIM_INFINITY;
        (free || libc::geteuid() == 0) && libc::mlockall(libc::MCL_CURRENT | libc::MCL_FUTURE) == 0
    }
}

pub fn realtime(priority: i32) -> bool {
    // SAFETY: `p` is a valid sched_param for this thread.
    unsafe {
        let mut p: libc::sched_param = std::mem::zeroed();
        p.sched_priority = priority;
        libc::sched_setscheduler(0, libc::SCHED_FIFO, &p) == 0
    }
}

/// Processor time spent by this thread: other programs do not add to it.
pub fn thread_time() -> std::time::Duration {
    let mut t = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: valid output pointer. This clock always exists on Linux.
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) };
    std::time::Duration::new(t.tv_sec as u64, t.tv_nsec as u32)
}

/// Let every other thread go first. For the web and for loading sounds.
pub fn give_way() {
    // SAFETY: plain system call with a valid structure; zero is this thread.
    unsafe {
        let mut p: libc::sched_param = std::mem::zeroed();
        p.sched_priority = 0;
        libc::sched_setscheduler(0, libc::SCHED_IDLE, &p);
    }
}
