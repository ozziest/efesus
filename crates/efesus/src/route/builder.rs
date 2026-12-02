use std::sync::Arc;

use axum::http::Method;

use super::RouteHandler;
use crate::context::RequestCtx;
use crate::hooks::{Hook, Slot};

/// A custom route being configured. Finish it with `.handler(f)`.
pub struct RouteBuilder<S> {
    method: Method,
    path: &'static str,
    transaction: bool,
    middleware: Slot<RequestCtx<S>>,
}

/// A finished custom route: method, path, wrapper settings and the handler.
pub struct CustomRoute<S> {
    pub(crate) method: Method,
    pub(crate) path: &'static str,
    pub(crate) transaction: bool,
    pub(crate) middleware: Slot<RequestCtx<S>>,
    pub(crate) handler: Arc<dyn RouteHandler<S>>,
    /// `.doc(..)`: the OpenAPI operation. `None`: listed as `Custom endpoint (<handler>)`.
    pub(crate) doc: Option<crate::documentation::RouteDocument>,
}

impl<S: Send + Sync + 'static> RouteBuilder<S> {
    pub(crate) fn new(method: Method, path: &'static str) -> Self {
        Self { method, path, transaction: false, middleware: Slot::new("middleware") }
    }

    /// Same middleware shape as on endpoints; runs after the resource's (if any). Appends.
    pub fn middleware(mut self, middleware: impl Hook<RequestCtx<S>>) -> Self {
        self.middleware.push_hook(middleware);
        self
    }

    /// Runs the handler in one transaction (`ctx.db`): committed when the response status is
    /// < 400, rolled back otherwise.
    pub fn transaction(mut self) -> Self {
        self.transaction = true;
        self
    }

    /// `async fn(ctx: RequestCtx) -> Result<Response, Halt>`.
    pub fn handler(self, handler: impl RouteHandler<S>) -> CustomRoute<S> {
        CustomRoute {
            method: self.method,
            path: self.path,
            transaction: self.transaction,
            middleware: self.middleware,
            handler: Arc::new(handler),
            doc: None,
        }
    }
}

impl<S: Send + Sync + 'static> CustomRoute<S> {
    /// A `GET path` route answered by Efesus itself (OpenAPI, route list).
    pub(crate) fn efesus_json(path: &'static str, name: &'static str, body: serde_json::Value) -> Self {
        CustomRoute {
            method: Method::GET,
            path,
            transaction: false,
            middleware: Slot::new("middleware"),
            handler: Arc::new(super::StaticJson { name, body: Arc::new(body) }),
            doc: None,
        }
    }

    /// A `GET path` route answering with a fixed HTML page (the docs UI).
    pub(crate) fn efesus_html(
        path: &'static str,
        name: &'static str,
        html: String,
        headers: Vec<(&'static str, String)>,
    ) -> Self {
        CustomRoute {
            method: Method::GET,
            path,
            transaction: false,
            middleware: Slot::new("middleware"),
            handler: Arc::new(super::StaticPage { name, html: Arc::new(html), headers: Arc::new(headers) }),
            doc: None,
        }
    }
}

impl<S: 'static> CustomRoute<S> {
    pub fn handler_name(&self) -> &'static str {
        self.handler.name()
    }

    /// Documents the route in the OpenAPI document (replaces).
    pub fn doc(mut self, document: crate::documentation::RouteDocument) -> Self {
        self.doc = Some(document);
        self
    }
}
