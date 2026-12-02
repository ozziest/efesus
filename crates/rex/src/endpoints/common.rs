use crate::context::RequestCtx;
use crate::hooks::{CommitEvents, Detach, Event, Hook, Slot};
use crate::parents::Parent;
use crate::view::{Presenter, View};

/// Settings every endpoint type has. `S` is the app state, `F` the endpoint's last context.
pub struct EndpointCommon<S, F> {
    pub(crate) transaction: bool,
    /// Copied from `Resource::under(..)` by `App::build()`; not set on the endpoint.
    pub(crate) parents: Vec<Parent>,
    /// `.view(..)` on endpoints that return rows.
    pub(crate) view: Option<View>,
    /// The resolved output step (endpoint or resource view + version maps), set by `App::build()`.
    pub(crate) presenter: Presenter,
    pub(crate) middleware: Slot<RequestCtx<S>>,
    pub(crate) commit_events: CommitEvents<F>,
}

impl<S: Send + Sync + 'static, F> Default for EndpointCommon<S, F> {
    fn default() -> Self {
        Self {
            transaction: false,
            parents: Vec::new(),
            view: None,
            presenter: Presenter::default(),
            middleware: Slot::new("middleware"),
            commit_events: CommitEvents::default(),
        }
    }
}

impl<S, F> EndpointCommon<S, F> {
    pub fn transaction(&self) -> bool {
        self.transaction
    }
}

/// Methods available on every endpoint type. This is what lets one preset work for all types:
///
/// ```ignore
/// pub fn transactional<E: Endpoint>(endpoint: E) -> E { endpoint.transaction() }
/// ```
pub trait Endpoint: Sized {
    /// The app state (`AppState`).
    type State: Send + Sync + 'static;
    /// The context `after_commit_event` receives (the endpoint's last context type).
    type Final: Detach;

    #[doc(hidden)]
    fn common_mut(&mut self) -> &mut EndpointCommon<Self::State, Self::Final>;

    /// Runs the endpoint in one transaction: committed when the response status is < 400,
    /// rolled back otherwise (errors and panics included). Opened after the middlewares, so a
    /// rejected request never opens one.
    fn transaction(mut self) -> Self {
        self.common_mut().transaction = true;
        self
    }

    /// Runs `middleware` before this endpoint's handler, after the resource's middlewares.
    /// Same shape as a hook: `async fn(ctx: RequestCtx) -> HookResult<RequestCtx>`. `Err` stops
    /// the request (e.g. `401`). Appends; middlewares run in the order they were added.
    fn middleware(mut self, middleware: impl Hook<RequestCtx<Self::State>>) -> Self {
        self.common_mut().middleware.push_hook(middleware);
        self
    }

    /// Starts `event` after the response succeeded (< 400) and the transaction (if any) was
    /// committed. Never runs for a failed request. The place for mail, SMS, webhooks: anything
    /// that cannot be undone.
    fn after_commit_event(mut self, event: impl Event<Self::Final>) -> Self {
        self.common_mut().commit_events.push(event);
        self
    }
}
