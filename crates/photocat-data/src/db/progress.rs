//! Indexing progress: atomics, so the GUI thread can read it while a pass runs.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// The phase a multi-phase pass is in (M32.2): the label the pass translated for the owner and the
/// phase's own counters, so the progress line can say “Photos 1/2 · 1 972/1 972” while the run's
/// own counters keep counting files.
#[derive(Clone, Debug, Default)]
pub struct Phase {
    pub label: String,
    pub done: usize,
    pub total: usize,
}

/// Indexing progress (atomics, so the GUI thread can read it).
#[derive(Default)]
pub struct Progress {
    done: AtomicUsize,
    total: AtomicUsize,
    errors: AtomicUsize,
    finished: AtomicBool,
    cancel: AtomicBool,
    msg: Mutex<String>,
    phase: Mutex<Option<Phase>>,
}

impl Progress {
    pub fn set_total(&self, n: usize) {
        self.total.store(n, Ordering::Relaxed);
    }
    /// Start over (for instance, when moving to the next candidate model).
    pub fn reset(&self) {
        self.done.store(0, Ordering::Relaxed);
        self.cancel.store(false, Ordering::Relaxed);
        self.total.store(0, Ordering::Relaxed);
        self.errors.store(0, Ordering::Relaxed);
        self.finished.store(false, Ordering::Relaxed);
        *self.phase.lock().unwrap() = None;
    }
    pub fn tick(&self) {
        self.done.fetch_add(1, Ordering::Relaxed);
        if let Some(p) = self.phase.lock().unwrap().as_mut() {
            p.done += 1;
        }
    }

    /// Move to the next phase of the pass (M32.2): its name and its own counters; the run's
    /// counters keep counting from where they were.
    pub fn start_phase(&self, label: impl Into<String>, total: usize) {
        *self.phase.lock().unwrap() = Some(Phase {
            label: label.into(),
            done: 0,
            total,
        });
    }

    /// The phase and its counters, if the pass has phases.
    pub fn phase(&self) -> Option<Phase> {
        self.phase.lock().unwrap().clone()
    }
    pub fn error(&self) {
        self.errors.fetch_add(1, Ordering::Relaxed);
    }
    pub fn finish(&self) {
        self.finished.store(true, Ordering::Relaxed);
    }
    /// Ask the pass to stop: the workers check the flag between files.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
    pub fn set_msg(&self, s: impl Into<String>) {
        *self.msg.lock().unwrap() = s.into();
    }
    pub fn total(&self) -> usize {
        self.total.load(Ordering::Relaxed)
    }
    pub fn done(&self) -> usize {
        self.done.load(Ordering::Relaxed)
    }
    pub fn errors(&self) -> usize {
        self.errors.load(Ordering::Relaxed)
    }
    pub fn finished(&self) -> bool {
        self.finished.load(Ordering::Relaxed)
    }
    pub fn msg(&self) -> String {
        self.msg.lock().unwrap().clone()
    }
}
