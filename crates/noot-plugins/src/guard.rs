//! Runs the code of a plugin so that a crash in it ends only that plugin.
//!
//! What it was about to do is left half done: memory that it had is not given back, and a lock
//! that it held stays shut. So nothing of it may be called again. Only a process of its own
//! could hold a plugin that spoils the memory of others.

use std::ffi::{c_int, c_void};
use std::sync::Once;

unsafe extern "C" {
    fn noot_guard_set_up();
    fn noot_guarded(work: unsafe extern "C" fn(*mut c_void), what: *mut c_void) -> c_int;
}

struct Job<F, T> {
    work: Option<F>,
    made: Option<T>,
}

unsafe extern "C" fn go<F: FnOnce() -> T, T>(job: *mut c_void) {
    let job = unsafe { &mut *job.cast::<Job<F, T>>() };
    job.made = job.work.take().map(|work| work());
}

/// Gives what `work` gives, or None if it crashed.
pub fn run<T, F: FnOnce() -> T>(work: F) -> Option<T> {
    static SET_UP: Once = Once::new();
    SET_UP.call_once(|| unsafe { noot_guard_set_up() });
    let mut job = Job { work: Some(work), made: None };
    match unsafe { noot_guarded(go::<F, T>, (&raw mut job).cast()) } {
        0 => job.made,
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::run;

    #[test]
    fn what_goes_well_gives_its_result_and_a_crash_gives_none_each_time() {
        assert_eq!(run(|| 3), Some(3));
        for _ in 0..3 {
            assert_eq!(run(|| unsafe { std::ptr::without_provenance_mut::<u8>(1).write_volatile(0) }), None);
            assert_eq!(run(|| -> i32 { std::process::abort() }), None);
        }
        assert_eq!(run(|| run(|| -> i32 { std::process::abort() }).is_none()), Some(true), "one in another");
        assert_eq!(run(|| 4), Some(4));
    }

    #[test]
    fn a_stack_that_is_full_is_a_crash_like_any_other() {
        #[allow(unconditional_recursion)]
        fn deeper(depth: u64) -> u64 {
            let room = std::hint::black_box([depth; 64]);
            deeper(depth + 1) + room[(depth % 64) as usize]
        }
        assert_eq!(std::thread::spawn(|| run(|| deeper(0))).join().unwrap(), None);
    }

    #[test]
    fn a_crash_of_the_program_itself_still_ends_it() {
        run(|| ());
        let nowhere = std::ptr::without_provenance_mut::<u8>(1);
        let crashed = unsafe {
            match libc::fork() {
                0 => {
                    nowhere.write_volatile(0);
                    libc::_exit(0)
                }
                child => {
                    let mut status = 0;
                    libc::waitpid(child, &mut status, 0);
                    libc::WIFSIGNALED(status)
                }
            }
        };
        assert!(crashed);
    }
}
