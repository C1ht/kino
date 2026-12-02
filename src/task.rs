//! Tiny promise type: run a closure on a worker thread, poll the result from
//! the UI thread. The egui context is poked when the result lands.

use eframe::egui;
use std::sync::{Arc, Mutex};

pub struct Task<T> {
    slot: Arc<Mutex<Option<T>>>,
    taken: bool,
}

impl<T: Send + 'static> Task<T> {
    pub fn spawn(ctx: &egui::Context, f: impl FnOnce() -> T + Send + 'static) -> Self {
        let slot = Arc::new(Mutex::new(None));
        let s2 = slot.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let v = f();
            *s2.lock().unwrap() = Some(v);
            ctx.request_repaint();
        });
        Task { slot, taken: false }
    }

    /// Take the result once it's ready (returns Some exactly once).
    pub fn poll(&mut self) -> Option<T> {
        if self.taken {
            return None;
        }
        let v = self.slot.lock().unwrap().take();
        if v.is_some() {
            self.taken = true;
        }
        v
    }

    pub fn done(&self) -> bool {
        self.taken
    }
}

/// A value that is loading, loaded, or failed.
pub enum Load<T> {
    Idle,
    Loading(Task<Result<T, String>>),
    Ready(T),
    Failed(String),
}

impl<T: Send + 'static> Load<T> {
    pub fn start(ctx: &egui::Context, f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Self {
        Load::Loading(Task::spawn(ctx, f))
    }

    /// Advance Loading → Ready/Failed. Returns true if it just finished.
    pub fn update(&mut self) -> bool {
        if let Load::Loading(t) = self {
            if let Some(r) = t.poll() {
                *self = match r {
                    Ok(v) => Load::Ready(v),
                    Err(e) => Load::Failed(e),
                };
                return true;
            }
        }
        false
    }

    pub fn ready(&self) -> Option<&T> {
        match self {
            Load::Ready(v) => Some(v),
            _ => None,
        }
    }

    pub fn ready_mut(&mut self) -> Option<&mut T> {
        match self {
            Load::Ready(v) => Some(v),
            _ => None,
        }
    }

    pub fn is_loading(&self) -> bool {
        matches!(self, Load::Loading(_) | Load::Idle)
    }

    pub fn error(&self) -> Option<&str> {
        match self {
            Load::Failed(e) => Some(e),
            _ => None,
        }
    }
}

/// Fire-and-forget background job.
pub fn bg(f: impl FnOnce() + Send + 'static) {
    std::thread::spawn(f);
}
