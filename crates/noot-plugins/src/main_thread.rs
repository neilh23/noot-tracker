//! The main thread of the plugins. Each format insists that most calls come from one thread,
//! always the same. The thread that draws is that one. A job on another thread, such as a
//! render, hands the calls it needs to it.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{ThreadId, current};

type Work = Box<dyn FnOnce() + Send>;

#[derive(Clone)]
pub struct Main {
    thread: ThreadId,
    send: Sender<Work>,
}

thread_local! {
    static HERE: (Main, Receiver<Work>) = {
        let (send, work) = channel();
        (Main { thread: current().id(), send }, work)
    };
    static FOLLOWED: std::cell::RefCell<Option<Main>> = const { std::cell::RefCell::new(None) };
}

impl Main {
    /// This thread, as the main thread of the plugins it makes.
    pub fn here() -> Self {
        HERE.with(|(here, _)| here.clone())
    }

    /// From now on, what this thread makes belongs to that main thread.
    pub fn follow(self) {
        FOLLOWED.set(Some(self));
    }

    /// The main thread of what is made on this thread: the one it follows, or itself.
    pub(crate) fn of_this_thread() -> Self {
        FOLLOWED.with_borrow(|followed| followed.clone()).unwrap_or_else(Self::here)
    }

    /// Has the main thread do something, and waits for the answer. None if it has gone.
    pub(crate) fn ask<T: Send + 'static>(&self, work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
        if self.thread == current().id() {
            return Some(work());
        }
        let (give, answer) = channel();
        let work = move || _ = give.send(work());
        self.send.send(Box::new(work)).ok()?;
        answer.recv().ok()
    }

    /// Has the main thread do something when it gets to it.
    pub(crate) fn tell(&self, work: impl FnOnce() + Send + 'static) {
        match self.thread == current().id() {
            true => work(),
            false => _ = self.send.send(Box::new(work)),
        }
    }
}

/// Does what the other threads have asked of this one.
pub(crate) fn do_what_was_asked() {
    while let Some(work) = HERE.with(|(_, work)| work.try_recv().ok()) {
        work();
    }
}
