use std::sync::Arc;

use super::{Detach, Event, event};
use crate::trace;

/// Work the wrapper starts only after a successful response and commit.
pub type Deferred = Box<dyn FnOnce() + Send + 'static>;

/// The `after_commit_event` list of an endpoint.
pub struct CommitEvents<C>(Vec<Arc<dyn Event<C>>>);

impl<C> Clone for CommitEvents<C> {
    fn clone(&self) -> Self {
        CommitEvents(self.0.clone())
    }
}

impl<C> Default for CommitEvents<C> {
    fn default() -> Self {
        CommitEvents(Vec::new())
    }
}

impl<C: Detach> CommitEvents<C> {
    pub fn push(&mut self, event: impl Event<C>) {
        self.0.push(Arc::new(event));
    }

    pub fn step_names(&self) -> Vec<String> {
        self.0.iter().map(|e| trace::event_label("after_commit", e.name())).collect()
    }

    /// Captures a pool-handle copy of the final context. The wrapper calls the result after the
    /// commit; nothing starts if the request fails.
    pub fn defer(&self, ctx: &C) -> Option<Deferred> {
        if self.0.is_empty() {
            return None;
        }
        let events = self.0.clone();
        let ctx = ctx.detach();
        Some(Box::new(move || {
            for e in events {
                trace::step(trace::event_label("after_commit", e.name()));
                event::spawn(e, ctx.detach());
            }
        }))
    }
}
