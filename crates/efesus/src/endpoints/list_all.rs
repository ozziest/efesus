use super::{Endpoint, EndpointCommon};
use crate::context::{AllResult, ListQuery};
use crate::hooks::{Event, Hook, Slot};
use crate::include::Include;
use crate::query::{FieldsRule, Filters, Order, QueryRules};
use crate::schema::Column;
use crate::view::View;

/// `GET /{path}/all` → `200` + an array of every row. Flow: `efesus::handlers::list_all`.
/// Rows are ordered by primary key.
///
/// There is no page and no row limit: use it for small tables (lookup lists, settings). Use
/// `paginate` for anything that grows.
pub struct ListAll<S> {
    pub(crate) common: EndpointCommon<S, AllResult<S>>,
    pub(crate) query: QueryRules,
    pub(crate) before_query: Slot<ListQuery<S>>,
    pub(crate) after_query: Slot<AllResult<S>>,
}

/// Starts a list_all endpoint.
pub fn list_all<S: Send + Sync + 'static>() -> ListAll<S> {
    ListAll {
        common: EndpointCommon::default(),
        query: QueryRules::default(),
        before_query: Slot::new("before_query"),
        after_query: Slot::new("after_query"),
    }
}

impl<S: Send + Sync + 'static> ListAll<S> {
    /// Opens `?with=<relation name>` for this related table (appends).
    pub fn include(mut self, include: Include) -> Self {
        self.query.includes.push(include);
        self
    }

    /// `?fields=id,name` may pick from these columns (appends). The response then has only the
    /// picked columns; hooks and view maps still see whole rows.
    pub fn fields(mut self, columns: impl IntoIterator<Item = Column>) -> Self {
        self.query.add_fields(columns);
        self
    }

    /// `?fields=` may pick any column of the table.
    pub fn fields_any(mut self) -> Self {
        self.query.fields = FieldsRule::Any;
        self
    }

    /// Opens `?q=` with these columns and operators (replaces).
    pub fn filter(mut self, filters: Filters) -> Self {
        self.query.filters = Some(filters);
        self
    }

    /// Opens `?trashed=true`: soft-deleted rows are included. Needs `Resource::soft_delete`
    /// (`EFESUS-E013`).
    pub fn with_trashed(mut self) -> Self {
        self.query.with_trashed = true;
        self
    }

    /// `?sort=name,-created_at` may use these columns (appends).
    pub fn sort_by(mut self, columns: impl IntoIterator<Item = Column>) -> Self {
        self.query.add_sort_by(columns);
        self
    }

    /// The order when the client sends no `sort`: `.default_sort([desc(CREATED_AT)])` (replaces).
    /// The primary key is always added last, so pages are stable.
    pub fn default_sort(mut self, order: impl IntoIterator<Item = (Column, Order)>) -> Self {
        self.query.default_sort = order.into_iter().collect();
        self
    }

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
