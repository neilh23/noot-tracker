//! Real-time scheduling for a thread of another program: the program asks for it where the
//! other program cannot, as a program for Windows that Wine runs.

#![cfg(target_os = "linux")]

use noot_io::rt;

/// Whether a user gets real-time scheduling differs from one computer to the next. So the
/// test asks first what a thread of its own gets.
#[test]
fn a_thread_of_another_program_gets_what_a_thread_of_this_program_gets() {
    let own = std::thread::spawn(|| rt::promote() || rt::promote_through_realtimekit(rt::thread_id())).join().unwrap();
    let mut other = std::process::Command::new("sleep").arg("5").spawn().unwrap();
    // The first thread of a process has the number of the process.
    let (process, thread) = (other.id() as i32, other.id() as i32);
    let in_real_time = || unsafe { libc::sched_getscheduler(thread) } & !libc::SCHED_RESET_ON_FORK != libc::SCHED_OTHER;
    assert!(!in_real_time());

    assert_eq!(rt::promote_thread_of(process, thread), own);
    assert_eq!(in_real_time(), own);
    assert_eq!(rt::promote_thread_of(process, thread), own, "a second time changes nothing");

    other.kill().unwrap();
    other.wait().unwrap();
}
