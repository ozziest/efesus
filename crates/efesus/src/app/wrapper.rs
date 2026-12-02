//! The shared wrapper every route goes through. The exact list:
//!
//! 1. build the `RequestCtx`
//! 2. run the middlewares: the resource's, then the endpoint's (no transaction yet)
//! 3. open the transaction if the endpoint has `.transaction()`
//! 4. call the handler (a built-in one gets a `ResourceCtx`; a custom one the `RequestCtx`)
//! 5. turn a `Halt` into a response
//! 6. catch a panic from user code → 500 (the server keeps running)
//! 7. commit if status < 400, otherwise roll back
//! 8. start `after_commit_event`s if the response succeeded and the commit worked

use std::panic::AssertUnwindSafe;
use std::sync::Arc;

use futures::FutureExt;

use super::built::Runtime;
use super::route::Route;
use crate::context::RequestCtx;
use crate::db::{Db, TxHandle};
use crate::endpoints::EndpointDef;
use crate::error::Halt;
use crate::handlers::{self, Outcome};
use crate::http::{Request, Response};
use crate::trace;

pub(crate) async fn run_route<S: Send + Sync + 'static>(
    route: &Route<S>,
    runtime: &Runtime<S>,
    req: Request,
) -> Response {
    let language = route.languages.choose(req.header("accept-language"));
    let req = req.with_language(language);
    let mut tx: Option<TxHandle> = None;
    // `AssertUnwindSafe`: after a panic, the request's whole context is dropped and never reused;
    // only the transaction box survives, and it is rolled back below.
    let outcome = AssertUnwindSafe(execute(route, runtime, req, &mut tx)).catch_unwind().await;
    let (response, after_commit) = match outcome {
        Ok(Ok(Outcome { response, after_commit })) => (response, after_commit),
        Ok(Err(halt)) => (halt.into_response(), None),
        Err(panic) => (Halt::internal(format!("handler panicked: {}", panic_message(&panic))).into_response(), None),
    };
    let success = response.status.as_u16() < 400;

    if let Some(handle) = tx {
        match handle.finish(success).await {
            Ok(_) => trace::step(if success { "transaction.commit" } else { "transaction.rollback" }),
            Err(e) => return Halt::internal(format!("transaction finish failed: {e}")).into_response(),
        }
    }
    if success && let Some(start) = after_commit {
        start();
    }
    with_language(response, language)
}

/// JSON responses say which language their messages are in.
fn with_language(response: Response, language: &str) -> Response {
    match response.body {
        crate::http::Body::Json(_) => response.header("content-language", language),
        _ => response,
    }
}

async fn execute<S: Send + Sync + 'static>(
    route: &Route<S>,
    runtime: &Runtime<S>,
    req: Request,
    tx: &mut Option<TxHandle>,
) -> Result<Outcome, Halt> {
    let ctx =
        RequestCtx { req, db: Db::new(runtime.db.clone()), state: Arc::clone(&runtime.state), endpoint: route.info };
    // Before the transaction: a rejected request (401, 403, 429) never opens one.
    let mut ctx = route.middleware.run(ctx).await?;

    if route.endpoint.transaction() {
        let (db, handle) = Db::begin(&runtime.db).await?;
        ctx.db = db;
        *tx = Some(handle);
        trace::step("transaction.open");
    }

    if let EndpointDef::Custom(custom) = &route.endpoint {
        trace::step(trace::hook_label("handler", custom.handler.name()));
        let response = custom.handler.call(ctx).await?;
        return Ok(Outcome { response, after_commit: None });
    }
    let ctx = ctx.into_resource()?;
    match &route.endpoint {
        EndpointDef::Insert(cfg) => handlers::insert(ctx, cfg).await,
        EndpointDef::Paginate(cfg) => handlers::paginate(ctx, cfg).await,
        EndpointDef::ListAll(cfg) => handlers::list_all(ctx, cfg).await,
        EndpointDef::Show(cfg) => handlers::show(ctx, cfg).await,
        EndpointDef::Update(cfg) => handlers::update(ctx, cfg).await,
        EndpointDef::Patch(cfg) => handlers::patch(ctx, cfg).await,
        EndpointDef::Delete(cfg) => handlers::delete(ctx, cfg).await,
        EndpointDef::ForceDelete(cfg) => handlers::force_delete(ctx, cfg).await,
        EndpointDef::Custom(_) => Err(Halt::internal("custom route reached the built-in dispatch")),
    }
}

fn panic_message(panic: &Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = panic.downcast_ref::<&str>() {
        s.to_string()
    } else if let Some(s) = panic.downcast_ref::<String>() {
        s.clone()
    } else {
        "unknown panic payload".to_string()
    }
}
