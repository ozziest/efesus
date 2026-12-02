use super::{Endpoint, EndpointCommon};
use crate::context::{ListQuery, PageResult};
use crate::hooks::{Event, Hook, Slot};
use crate::query::PerPage;
use crate::view::View;

/// `GET /{path}` → `200` + `{ data, pagination }`. Flow: `rex::handlers::paginate`.
/// Rows are ordered by primary key.
pub struct Paginate<S> {
    pub(crate) common: EndpointCommon<S, PageResult<S>>,
    pub(crate) per_page: Option<PerPage>,
    pub(crate) before_query: Slot<ListQuery<S>>,
    pub(crate) after_query: Slot<PageResult<S>>,
}

/// Starts a paginate endpoint. Without `.per_page(..)` the page size is 10 and the client may
/// not send `per_page`.
pub fn paginate<S: Send + Sync + 'static>() -> Paginate<S> {
    Paginate {
        common: EndpointCommon::default(),
        per_page: None,
        before_query: Slot::new("before_query"),
        after_query: Slot::new("after_query"),
    }
}

impl<S: Send + Sync + 'static> Paginate<S> {
    /// The output shape of the returned rows (replaces; overrides `Resource::view`). Hooks still
    /// see the raw row.
    pub fn view(mut self, view: View) -> Self {
        self.common.view = Some(view);
        self
    }

    /// Lets the client choose `per_page` within the range (replaces).
    pub fn per_page(mut self, per_page: PerPage) -> Self {
        self.per_page = Some(per_page);
        self
    }

    /// Awaited before the query runs; can narrow `ctx.query`.
    pub fn before_query_hook(mut self, hook: impl Hook<ListQuery<S>>) -> Self {
        self.before_query.push_hook(hook);
        self
    }

    pub fn before_query_event(mut self, event: impl Event<ListQuery<S>>) -> Self {
        self.before_query.push_event(event);
        self
    }

    /// Awaited after the page is loaded; can change `ctx.result`.
    pub fn after_query_hook(mut self, hook: impl Hook<PageResult<S>>) -> Self {
        self.after_query.push_hook(hook);
        self
    }

    pub fn after_query_event(mut self, event: impl Event<PageResult<S>>) -> Self {
        self.after_query.push_event(event);
        self
    }
}

impl<S: Send + Sync + 'static> Endpoint for Paginate<S> {
    type State = S;
    type Final = PageResult<S>;

    fn common_mut(&mut self) -> &mut EndpointCommon<S, PageResult<S>> {
        &mut self.common
    }
}
