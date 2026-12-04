//! How much work the engine may do on one Query.
//!
//! The budget is work done, not time passed: the CPU time the thread has used.
//! A pause that stops the thread, such as the process being descheduled or a
//! virtual machine stopping for a while, does not spend it, so it cannot cost a
//! correct answer; a calculation that would run away (`9^9^9^9`) is still
//! stopped once it has done the budget's worth of work.
//!
//! The engine asks whether the budget is spent very often, so asking reads only
//! the monotonic clock, which is cheap. The thread's CPU time is read when the
//! budget starts, and then only once the budget could be spent: a thread cannot
//! work for longer than the time that passes, so not before as much time has
//! passed as was left of the budget. If some is still left, the CPU time is read
//! again once that much more time has passed.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// The two clocks a [`Budget`] reads, behind one seam so that its rule can be
/// tested with fake clocks.
pub(crate) trait Clocks {
    /// The time passed since a fixed moment, on a monotonic clock.
    fn passed(&self) -> Duration;
    /// The CPU time the current thread has used since a fixed moment, or
    /// nothing if it cannot be read.
    fn worked(&self) -> Option<Duration>;
}

/// The real clocks: a monotonic clock, and the current thread's CPU time.
pub(crate) struct ThisThread {
    start: Instant,
}

impl ThisThread {
    fn new() -> Self {
        Self {
            start: Instant::now(),
        }
    }
}

impl Clocks for ThisThread {
    fn passed(&self) -> Duration {
        self.start.elapsed()
    }

    fn worked(&self) -> Option<Duration> {
        thread_cpu_time()
    }
}

/// An amount of work the thread that starts it may do. Only that thread asks
/// whether it is spent: the CPU time read is the asking thread's.
pub(crate) struct Budget<C: Clocks = ThisThread> {
    clocks: C,
    work: Duration,
    /// The thread's CPU time when the budget was started. Without it the time
    /// passed counts as work.
    worked_at_start: Option<Duration>,
    /// The time passed, in nanoseconds, before which the budget cannot be
    /// spent, so the CPU time is not read. Atomic because the engine requires
    /// what it asks to be shareable between threads.
    read_at: AtomicU64,
}

impl Budget {
    /// Starts a budget of `work` for the current thread.
    pub(crate) fn start(work: Duration) -> Self {
        Self::start_on(ThisThread::new(), work)
    }
}

impl<C: Clocks> Budget<C> {
    /// Starts a budget of `work` measured on `clocks`.
    pub(crate) fn start_on(clocks: C, work: Duration) -> Self {
        let worked_at_start = clocks.worked();
        let read_at = AtomicU64::new(nanos(clocks.passed().saturating_add(work)));
        Self {
            clocks,
            work,
            worked_at_start,
            read_at,
        }
    }

    /// True once the thread has done the budget's worth of work since it was
    /// started.
    pub(crate) fn is_spent(&self) -> bool {
        let passed = self.clocks.passed();
        if nanos(passed) < self.read_at.load(Ordering::Relaxed) {
            return false;
        }
        let (Some(at_start), Some(now)) = (self.worked_at_start, self.clocks.worked()) else {
            return true;
        };
        let left = self.work.saturating_sub(now.saturating_sub(at_start));
        if left.is_zero() {
            return true;
        }
        self.read_at
            .store(nanos(passed.saturating_add(left)), Ordering::Relaxed);
        false
    }
}

fn nanos(time: Duration) -> u64 {
    u64::try_from(time.as_nanos()).unwrap_or(u64::MAX)
}

/// The CPU time the current thread has used, in user and system mode together.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn thread_cpu_time() -> Option<Duration> {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `time` is a `timespec` that outlives the call, which only writes
    // to it.
    if unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut time) } != 0 {
        return None;
    }
    Some(Duration::new(
        time.tv_sec.try_into().ok()?,
        time.tv_nsec.try_into().ok()?,
    ))
}

/// The CPU time the current thread has used, in user and kernel mode together.
/// Windows counts it in whole clock ticks, about 15.6 ms each by default, so
/// the budget is spent to within a tick.
#[cfg(windows)]
fn thread_cpu_time() -> Option<Duration> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};

    let mut created = FILETIME::default();
    let mut exited = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: `GetCurrentThread` returns a pseudo handle for the calling
    // thread, which needs no closing, and each pointer is to a `FILETIME` that
    // outlives the call, which only writes to them.
    let read = unsafe {
        GetThreadTimes(
            GetCurrentThread(),
            &mut created,
            &mut exited,
            &mut kernel,
            &mut user,
        )
    };
    if read == 0 {
        return None;
    }
    // Each counts intervals of 100 nanoseconds.
    let hundreds =
        |time: FILETIME| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    Some(Duration::from_nanos(
        hundreds(kernel)
            .saturating_add(hundreds(user))
            .saturating_mul(100),
    ))
}

/// Elsewhere the CPU time is not read, so the time passed counts as work.
#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn thread_cpu_time() -> Option<Duration> {
    None
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::thread;
    use std::time::{Duration, Instant};

    use super::{Budget, Clocks};

    const WORK: Duration = Duration::from_millis(50);

    fn ms(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    /// Clocks moved by hand. Like a real thread's, the CPU time never runs
    /// ahead of the time passed: working moves both, a stall only the time.
    struct Fake {
        passed: Cell<Duration>,
        worked: Cell<Option<Duration>>,
        /// How many times the CPU time has been read.
        reads: Cell<usize>,
    }

    impl Fake {
        /// The clocks of a thread that has been running for an hour, and
        /// working for a minute of it, before the budget starts: what counts is
        /// the work done since.
        fn new() -> Self {
            Self {
                passed: Cell::new(ms(3_600_000)),
                worked: Cell::new(Some(ms(60_000))),
                reads: Cell::new(0),
            }
        }

        /// The clocks of a computer whose threads' CPU time cannot be read.
        fn without_cpu_time() -> Self {
            let clocks = Self::new();
            clocks.worked.set(None);
            clocks
        }

        /// The thread works for `time`, so as much time passes.
        fn work(&self, time: Duration) {
            self.passed.set(self.passed.get() + time);
            self.worked
                .set(self.worked.get().map(|worked| worked + time));
        }

        /// The thread is stopped for `time`: time passes, and no work is done.
        fn stall(&self, time: Duration) {
            self.passed.set(self.passed.get() + time);
        }
    }

    impl Clocks for &Fake {
        fn passed(&self) -> Duration {
            self.passed.get()
        }

        fn worked(&self) -> Option<Duration> {
            self.reads.set(self.reads.get() + 1);
            self.worked.get()
        }
    }

    #[test]
    fn work_up_to_the_budget_spends_it() {
        let clocks = Fake::new();
        let budget = Budget::start_on(&clocks, WORK);
        clocks.work(ms(49));
        assert!(!budget.is_spent());
        clocks.work(ms(1));
        assert!(budget.is_spent());
    }

    #[test]
    fn a_stall_does_not_spend_the_budget() {
        let clocks = Fake::new();
        let budget = Budget::start_on(&clocks, WORK);
        clocks.work(ms(1));
        clocks.stall(ms(500));
        assert!(!budget.is_spent());
        clocks.work(ms(48));
        assert!(!budget.is_spent());
        clocks.stall(ms(2_000));
        assert!(!budget.is_spent());
    }

    #[test]
    fn what_is_left_after_a_stall_is_spent_by_more_work() {
        let clocks = Fake::new();
        let budget = Budget::start_on(&clocks, WORK);
        clocks.work(ms(30));
        clocks.stall(ms(300));
        assert!(!budget.is_spent());
        clocks.work(ms(19));
        assert!(!budget.is_spent());
        clocks.work(ms(1));
        assert!(budget.is_spent());
    }

    #[test]
    fn the_cpu_time_is_read_only_once_enough_time_has_passed_to_spend_what_is_left() {
        let clocks = Fake::new();
        let budget = Budget::start_on(&clocks, WORK);
        let at_start = clocks.reads.get();
        for _ in 0..49 {
            clocks.work(ms(1));
            assert!(!budget.is_spent());
        }
        assert_eq!(clocks.reads.get(), at_start, "read before 50 ms had passed");

        // 50 ms have passed, but only 49 ms of them were work.
        clocks.stall(ms(1));
        assert!(!budget.is_spent());
        assert_eq!(clocks.reads.get(), at_start + 1);

        // The 1 ms left cannot be spent before another 1 ms has passed.
        clocks.stall(ms(1) / 2);
        assert!(!budget.is_spent());
        assert_eq!(clocks.reads.get(), at_start + 1, "read too early");
        clocks.work(ms(1) / 2);
        assert!(!budget.is_spent());
        assert_eq!(clocks.reads.get(), at_start + 2);
    }

    #[test]
    fn without_the_cpu_time_the_time_passed_decides() {
        let clocks = Fake::without_cpu_time();
        let budget = Budget::start_on(&clocks, WORK);
        clocks.stall(ms(49));
        assert!(!budget.is_spent());
        clocks.stall(ms(1));
        assert!(budget.is_spent());
    }

    #[test]
    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
    fn on_the_real_clocks_sleeping_is_not_work_and_spinning_is() {
        let budget = Budget::start(WORK);
        thread::sleep(WORK * 2);
        assert!(!budget.is_spent(), "sleeping spent the budget");
        let spinning = Instant::now();
        while !budget.is_spent() {
            assert!(
                spinning.elapsed() < Duration::from_secs(10),
                "spinning never spent the budget"
            );
        }
    }
}
