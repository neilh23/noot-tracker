//! Set-up for the thread that runs the audio callback.

use std::time::{Duration, Instant};

/// On a system that is not Linux nothing has been written yet to ask for real-time
/// scheduling: a thread is left as the sound system of that system made it.
#[cfg(not(target_os = "linux"))]
mod elsewhere {
    pub fn promote() -> bool {
        false
    }

    pub fn thread_id() -> i32 {
        0
    }

    pub fn promote_through_realtimekit(_: i32) -> bool {
        false
    }

    pub fn promote_sound_server_threads() -> bool {
        true
    }
}
#[cfg(not(target_os = "linux"))]
pub use elsewhere::*;

/// The real-time priority to ask the system for.
#[cfg(target_os = "linux")]
fn priority() -> libc::sched_param {
    let mut limit = unsafe { std::mem::zeroed::<libc::rlimit>() };
    unsafe { libc::getrlimit(libc::RLIMIT_RTPRIO, &mut limit) };
    let priority = if limit.rlim_cur == 0 { 70 } else { limit.rlim_cur.min(70) };
    libc::sched_param { sched_priority: priority as i32 }
}

/// Asks for real-time scheduling for the calling thread. False if the system refuses.
#[cfg(target_os = "linux")]
pub fn promote() -> bool {
    unsafe { libc::pthread_setschedparam(libc::pthread_self(), libc::SCHED_FIFO, &priority()) == 0 }
}

/// Asks for real-time scheduling for a thread of another program of this user, which cannot
/// ask for itself: a program for Windows that Wine runs. First the system is asked, then
/// RealtimeKit. This waits for an answer, so it is not for the audio thread to call.
#[cfg(target_os = "linux")]
pub fn promote_thread_of(process: i32, thread: i32) -> bool {
    is_realtime(thread)
        || unsafe { libc::sched_setscheduler(thread, libc::SCHED_FIFO, &priority()) } == 0
        || realtimekit(process, thread).is_ok()
}

/// The system's number for the calling thread.
#[cfg(target_os = "linux")]
pub fn thread_id() -> i32 {
    unsafe { libc::gettid() }
}

/// Asks RealtimeKit for real-time scheduling for a thread of this program. RealtimeKit is the
/// desktop service that gives it to programs that may not take it themselves.
/// This waits for an answer, so it is not for the audio thread to call.
#[cfg(target_os = "linux")]
pub fn promote_through_realtimekit(thread: i32) -> bool {
    realtimekit(0, thread).is_ok()
}

/// `process` is the program that the thread is of. 0 is this program.
#[cfg(target_os = "linux")]
fn realtimekit(process: i32, thread: i32) -> zbus::Result<()> {
    const NAME: &str = "org.freedesktop.RealtimeKit1";
    const PATH: &str = "/org/freedesktop/RealtimeKit1";
    zbus::block_on(async {
        let bus = zbus::Connection::system().await?;
        let limit = async |property: &str| -> zbus::Result<i64> {
            let get = (Some(NAME), PATH, Some("org.freedesktop.DBus.Properties"), "Get");
            let reply = bus.call_method(get.0, get.1, get.2, get.3, &(NAME, property)).await?;
            let value: zbus::OwnedVariant = reply.body().deserialize()?;
            value.downcast_ref::<i64>().or_else(|_| value.downcast_ref::<i32>().map(i64::from))
        };
        let (priority, run_time) = (limit("MaxRealtimePriority").await?, limit("RTTimeUSecMax").await?);

        // RealtimeKit refuses a program that has not capped how long its real-time threads may
        // run without a pause. The system stops a thread that goes over.
        unsafe {
            let mut cap = std::mem::zeroed::<libc::rlimit>();
            libc::prlimit(process, libc::RLIMIT_RTTIME, std::ptr::null(), &mut cap);
            cap.rlim_cur = cap.rlim_cur.min(run_time as u64);
            cap.rlim_max = cap.rlim_max.min(run_time as u64);
            libc::prlimit(process, libc::RLIMIT_RTTIME, &cap, std::ptr::null_mut());
        }
        let (to, thread, priority) = (Some(NAME), thread as u64, priority as u32);
        if process == 0 {
            bus.call_method(to, PATH, to, "MakeThreadRealtime", &(thread, priority)).await?;
        } else {
            bus.call_method(to, PATH, to, "MakeThreadRealtimeWithPID", &(process as u64, thread, priority)).await?;
        }
        Ok(())
    })
}

/// PipeWire runs a thread of its own in this program to hand each block on. It asks the desktop
/// for real-time priority for that thread and does not hear a refusal, so a thread that was
/// left behind is asked for again here. False if one could not be promoted.
#[cfg(target_os = "linux")]
pub fn promote_sound_server_threads() -> bool {
    let mut all = true;
    for id in threads() {
        let name = std::fs::read_to_string(format!("/proc/self/task/{id}/comm")).unwrap_or_default();
        if name.starts_with("data-loop") && !is_realtime(id) {
            all &= promote_through_realtimekit(id);
        }
    }
    all
}

/// The system's numbers for the threads of this program. The system's own listing leaves
/// out a thread now and then, when an older thread ends while the listing is being made.
/// So listings are made until two in a row agree.
#[cfg(target_os = "linux")]
fn threads() -> Vec<i32> {
    let listing = || {
        let Ok(threads) = std::fs::read_dir("/proc/self/task") else { return Vec::new() };
        let mut ids: Vec<i32> = threads.flatten().filter_map(|t| t.file_name().to_str()?.parse().ok()).collect();
        ids.sort_unstable();
        ids
    };
    let mut last = listing();
    for _ in 0..10 {
        let next = listing();
        if next == last {
            break;
        }
        last = next;
    }
    last
}

#[cfg(target_os = "linux")]
fn is_realtime(thread: i32) -> bool {
    let policy = unsafe { libc::sched_getscheduler(thread) } & !libc::SCHED_RESET_ON_FORK;
    policy == libc::SCHED_FIFO || policy == libc::SCHED_RR
}

/// The system ends a program that has a real-time thread which does not sleep for a fifth of a
/// second (see `realtimekit`). The audio thread does not, when the project is more than the
/// machine can play. It is better to miss a block, so the thread is made to sleep.
pub struct Rest {
    last: Instant,
}

impl Default for Rest {
    fn default() -> Self {
        Self { last: Instant::now() }
    }
}

impl Rest {
    /// To be called after every block. Sleeps for a moment if that is a while ago. True if so.
    pub fn now_and_then(&mut self) -> bool {
        let due = self.last.elapsed() > Duration::from_millis(50);
        if due {
            std::thread::sleep(Duration::from_micros(1));
            self.last = Instant::now();
        }
        due
    }
}

/// Makes the calling thread treat very small numbers as zero. They are otherwise very slow
/// to work with, and a fading reverb or filter is full of them.
pub fn denormals_off() {
    #[cfg(target_arch = "x86_64")]
    unsafe {
        let mut mxcsr = 0u32;
        std::arch::asm!("stmxcsr [{}]", in(reg) &mut mxcsr);
        mxcsr |= 0x8040; // flush to zero, denormals are zero
        std::arch::asm!("ldmxcsr [{}]", in(reg) &mxcsr);
    }
    #[cfg(target_arch = "aarch64")]
    unsafe {
        let mut fpcr: u64;
        std::arch::asm!("mrs {}, fpcr", out(reg) fpcr);
        fpcr |= 1 << 24; // flush to zero
        std::arch::asm!("msr fpcr, {}", in(reg) fpcr);
    }
}

#[cfg(all(test, any(target_arch = "x86_64", target_arch = "aarch64")))]
mod tests_on_any_system {
    use std::hint::black_box;

    #[test]
    fn very_small_results_become_zero() {
        // The thread of a test is its own, so no other test sees the change.
        let tiny = || black_box(1e-30f32) * black_box(1e-10f32);
        assert!(tiny() > 0.0);
        super::denormals_off();
        assert_eq!(tiny(), 0.0);
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::time::{Duration, Instant};

    #[test]
    fn a_thread_that_was_promoted_runs_under_a_real_time_policy() {
        let policy_of = |promote: fn() -> bool| {
            std::thread::spawn(move || promote().then(|| unsafe { libc::sched_getscheduler(0) })).join().unwrap()
        };
        // A system may refuse either way. Where it agrees, the thread must really have changed.
        if let Some(policy) = policy_of(super::promote) {
            assert_eq!(policy, libc::SCHED_FIFO);
        }
        if let Some(policy) = policy_of(|| super::promote_through_realtimekit(super::thread_id())) {
            assert_eq!(policy & !libc::SCHED_RESET_ON_FORK, libc::SCHED_RR);
        }
    }

    /// The system would end this whole test run if the thread did not sleep: the cap that is set
    /// for RealtimeKit is a fifth of a second.
    #[test]
    fn a_real_time_thread_that_is_never_done_is_not_ended_by_the_system() {
        let busy = std::thread::spawn(|| {
            super::promote_through_realtimekit(super::thread_id());
            let (started, mut rest, mut rests) = (Instant::now(), super::Rest::default(), 0);
            while started.elapsed() < Duration::from_millis(600) {
                // A block that takes 5 ms to make.
                let block = Instant::now();
                while block.elapsed() < Duration::from_millis(5) {}
                rests += rest.now_and_then() as u32;
            }
            rests
        });
        let rests = busy.join().unwrap();
        assert!((6..=12).contains(&rests), "{rests} times in 600 ms");
    }

    #[test]
    fn only_the_sound_servers_threads_are_promoted_with_the_audio_thread() {
        let (ids, list) = std::sync::mpsc::channel();
        let threads = ["data-loop.0", "something-else"].map(|name| {
            let ids = ids.clone();
            let run = move || {
                ids.send((name, super::thread_id())).unwrap();
                std::thread::park();
            };
            std::thread::Builder::new().name(name.into()).spawn(run).unwrap()
        });
        // Whichever thread starts first reports first, so each id comes with its thread's name.
        let ids = [list.recv().unwrap(), list.recv().unwrap()];
        let by_name = |name: &str| ids.iter().find(|(of, _)| *of == name).unwrap().1;

        // Where the system agrees, the thread must really have changed.
        if super::promote_sound_server_threads() {
            assert!(super::is_realtime(by_name("data-loop.0")));
        }
        assert!(!super::is_realtime(by_name("something-else")));
        for thread in threads {
            thread.thread().unpark();
            thread.join().unwrap();
        }
    }

    #[test]
    fn a_thread_is_not_left_out_of_the_list_when_an_older_thread_ends_at_that_moment() {
        for _ in 0..3000 {
            let (end, ended) = std::sync::mpsc::channel::<()>();
            // It ends when `end` is let go of.
            let older = std::thread::spawn(move || {
                let _ = ended.recv();
            });
            let (ids, list) = std::sync::mpsc::channel();
            let steady = std::thread::spawn(move || {
                ids.send(super::thread_id()).unwrap();
                std::thread::park();
            });
            let id = list.recv().unwrap();
            drop(end);
            assert!(super::threads().contains(&id));
            older.join().unwrap();
            steady.thread().unpark();
            steady.join().unwrap();
        }
    }
}
