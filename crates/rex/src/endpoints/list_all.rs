use super::{Endpoint, EndpointCommon};
use crate::context::{AllResult, ListQuery};
use crate::hooks::{Event, Hook, Slot};
use crate::view::View;

/// `GET /{path}/all` → `200` + an array of every row. Flow: `rex::handlers::list_all`.
/// Rows are ordered by primary key.
///
/// There is no page and no row limit: use it for small tables (lookup lists, settings). Use
/// `paginate` for anything that grows.
pub struct ListAll<S> {
    pub(crate) common: EndpointCommon<S, AllResult<S>>,
    pub(crate) before_query: Slot<ListQuery<S>>,
    pub(crate) after_query: Slot<AllResult<S>>,
}

/// Starts a list_all endpoint.
pub fn list_all<S: Send + Sync + 'static>() -> ListAll<S> {
    ListAll {
        common: EndpointCommon::default(),
        before_query: Slot::new("before_query"),
        after_query: Slot::new("after_query"),
    }
}

impl<S: Send + Sync + 'static> ListAll<S> {
    /// The output shape of the returned rows (replaces; overrides `Resource::view`). Hooks still
    /// see the raw row.
    pub fn view(mut self, view: View) -> Self {
        self.common.view = Some(view);
        self
    }

    /// Awaited before the query runs; can narrow `ctx.query`. Same context as paginate's, so
    /// the same hook fits both (`ctx.page` is `None` here).
    pub fn before_query_hook(mut self, hook: impl Hook<ListQuery<S>>) -> Self {
        self.before_query.push_hook(hook);
        self
    }

    pub fn before_query_event(mut self, event: impl Event<ListQuery<S>>) -> Self {
        self.before_query.push_event(event);
        self
    }

    /// Awaited after the rows are loaded; can change `ctx.result`.
    pub fn after_query_hook(mut self, hook: impl Hook<AllResult<S>>) -> Self {
        self.after_query.push_hook(hook);
        self
    }

    pub fn after_query_event(mut self, event: impl Event<AllResult<S>>) -> Self {
        self.after_query.push_event(event);
        self
    }
}

impl<S: Send + Sync + 'static> Endpoint for ListAll<S> {
    type State = S;
    type Final = AllResult<S>;

    fn common_mut(&mut self) -> &mut EndpointCommon<S, AllResult<S>> {
        &mut self.common
    }
}
