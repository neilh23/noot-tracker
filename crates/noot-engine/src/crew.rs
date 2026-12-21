//! Threads that help the audio thread with the modules that can run at the same time.

use std::cell::UnsafeCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*};
use std::thread::JoinHandle;
use std::time::Duration;

/// A job is cut into parts, numbered from 0. This does one of them.
type Part<'a> = &'a (dyn Fn(usize) + Sync);

/// What every thread sees of the job that is being done. `next` holds the number of the job
/// (32 bits), how many parts it has (16) and the next part that nobody does yet (16), all in
/// one, so that a thread that takes a part can not take it from another job than it thinks.
struct Shared {
    next: AtomicU64,
    /// The parts that are not done yet.
    left: AtomicUsize,
    job: UnsafeCell<Option<Part<'static>>>,
    /// Counts up when a block starts to need the threads, and again when it is made: while it
    /// is odd they work.
    blocks: AtomicU64,
    over: AtomicBool,
}

// `job` is written only while no part of a job is left, and read only by a thread that has a
// part of the job to do.
unsafe impl Sync for Shared {}
unsafe impl Send for Shared {}

impl Shared {
    /// Does one part of the job, if there is one that nobody does.
    fn help(&self) -> bool {
        let now = self.next.load(Acquire);
        let (parts, part) = (now >> 16 & 0xFFFF, now & 0xFFFF);
        if part >= parts || self.next.compare_exchange(now, now + 1, AcqRel, Relaxed).is_err() {
            return part < parts;
        }
        unsafe { (*self.job.get()).unwrap()(part as usize) };
        self.left.fetch_sub(1, Release);
        true
    }
}

/// The threads sleep between two blocks of sound, and wait for work without sleeping while a
/// block is made.
pub struct Crew {
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
}

impl Crew {
    /// `ready` is run by each thread when it starts. One for which it is false goes home: a
    /// thread without real-time priority would keep the audio thread waiting.
    #[allow(clippy::disallowed_methods, clippy::disallowed_macros)]
    pub fn new(threads: usize, ready: fn() -> bool) -> Self {
        let shared = Arc::new(Shared {
            next: AtomicU64::new(0),
            left: AtomicUsize::new(0),
            job: UnsafeCell::new(None),
            blocks: AtomicU64::new(0),
            over: AtomicBool::new(false),
        });
        let start = |n: usize| {
            let shared = shared.clone();
            let work = move || {
                if !ready() {
                    return;
                }
                while !shared.over.load(Acquire) {
                    let block = shared.blocks.load(Acquire);
                    if block.is_multiple_of(2) {
                        std::thread::park();
                        continue;
                    }
                    while shared.blocks.load(Acquire) == block {
                        if !shared.help() {
                            std::hint::spin_loop();
                        }
                    }
                    // The system ends a program with a real-time thread that does not sleep for
                    // a fifth of a second. So each thread sleeps once for every block, also
                    // where the next block has started already.
                    std::thread::sleep(Duration::from_micros(10));
                }
            };
            std::thread::Builder::new().name(format!("audio {}", n + 2)).spawn(work).unwrap()
        };
        Self { threads: (0..threads).map(start).collect(), shared: shared.clone() }
    }

    pub(crate) fn wake(&self) {
        if self.shared.blocks.load(Relaxed).is_multiple_of(2) {
            self.shared.blocks.fetch_add(1, Release);
            self.threads.iter().for_each(|thread| thread.thread().unpark());
        }
    }

    pub(crate) fn rest(&self) {
        if !self.shared.blocks.load(Relaxed).is_multiple_of(2) {
            self.shared.blocks.fetch_add(1, Release);
        }
    }

    /// Does every part of a job, with the help of the threads that are awake, and returns
    /// when all of it is done.
    pub(crate) fn run(&mut self, parts: usize, job: Part<'_>) {
        let parts = parts.min(0xFFFF);
        // The job outlives every use of it: nothing of it is left when this returns.
        unsafe { *self.shared.job.get() = Some(std::mem::transmute::<Part<'_>, Part<'static>>(job)) };
        self.shared.left.store(parts, Relaxed);
        let number = (self.shared.next.load(Relaxed) >> 32).wrapping_add(1);
        self.shared.next.store(number << 32 | (parts as u64) << 16, Release);
        while self.shared.help() {}
        while self.shared.left.load(Acquire) > 0 {
            std::hint::spin_loop();
        }
    }
}

impl Drop for Crew {
    fn drop(&mut self) {
        self.rest();
        self.shared.over.store(true, Release);
        for thread in self.threads.drain(..) {
            thread.thread().unpark();
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Crew;
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    #[test]
    fn every_part_of_every_job_is_done_once_however_many_threads_help() {
        for threads in [0, 1, 3] {
            let mut crew = Crew::new(threads, || true);
            let done: Vec<AtomicUsize> = (0..40).map(|_| AtomicUsize::new(0)).collect();
            for job in 0..20_000 {
                if job % 100 == 0 {
                    crew.rest();
                    crew.wake();
                }
                let parts = job % 41;
                crew.run(parts, &|part| _ = done[part].fetch_add(1, Relaxed));
                assert!(done[..parts].iter().all(|done| done.swap(0, Relaxed) == 1), "job {job}");
            }
        }
    }

    #[test]
    fn the_work_is_done_without_the_threads_that_are_not_ready() {
        let mut crew = Crew::new(2, || false);
        crew.wake();
        let done = AtomicUsize::new(0);
        crew.run(10, &|_| _ = done.fetch_add(1, Relaxed));
        assert_eq!(done.into_inner(), 10);
    }
}
