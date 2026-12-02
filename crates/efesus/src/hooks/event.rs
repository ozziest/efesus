use std::future::Future;
use std::panic::AssertUnwindSafe;
use std::sync::Arc;

use futures::FutureExt;

use super::BoxFuture;
use crate::error::TaskResult;

/// Something that can run as an event. Every `async fn(ctx: C) -> TaskResult` is one.
pub trait Event<C>: Send + Sync + 'static {
    fn call(&self, ctx: C) -> BoxFuture<TaskResult>;
    fn name(&self) -> &'static str;
}

impl<C, F, Fut> Event<C> for F
where
    C: Send + 'static,
    F: Fn(C) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = TaskResult> + Send + 'static,
{
    fn call(&self, ctx: C) -> BoxFuture<TaskResult> {
        Box::pin(self(ctx))
    }

    fn name(&self) -> &'static str {
        std::any::type_name::<F>()
    }
}

/// Starts an event on its own task. Errors and panics are logged; nothing reaches the response.
pub(crate) fn spawn<C: Send + 'static>(event: Arc<dyn Event<C>>, ctx: C) {
    let name = event.name();
    // `AssertUnwindSafe`: if the event panics, its context copy is dropped and never reused.
    let fut = AssertUnwindSafe(event.call(ctx)).catch_unwind();
    tokio::spawn(async move {
        match fut.await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => tracing::error!(target: "efesus", event = name, %error, "event failed"),
            Err(_) => tracing::error!(target: "efesus", event = name, "event panicked"),
        }
    });
}
