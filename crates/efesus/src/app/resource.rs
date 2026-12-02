use crate::context::RequestCtx;
use crate::endpoints::EndpointDef;
use crate::hooks::{Hook, Slot};
use crate::parents::Parent;
use crate::schema::{Column, Table};
use crate::view::View;

/// Publishes one table at one path. It creates no route by itself; each `.add(..)` adds one.
///
/// ```ignore
/// Resource::new("users", &users::TABLE)
///     .add(insert().fillable([EMAIL, NAME]))
///     .add(paginate())
///     .add(show())
/// ```
pub struct Resource<S> {
    pub(crate) path: &'static str,
    pub(crate) table: &'static Table,
    pub(crate) id_param: Option<&'static str>,
    pub(crate) soft_delete: Option<Column>,
    pub(crate) parents: Vec<Parent>,
    pub(crate) view: Option<View>,
    pub(crate) middleware: Slot<RequestCtx<S>>,
    pub(crate) endpoints: Vec<EndpointDef<S>>,
}

impl<S: Send + Sync + 'static> Resource<S> {
    /// `path` is the URL segment, written as is (no pluralizing or case changes).
    pub fn new(path: &'static str, table: &'static Table) -> Self {
        Self {
            path,
            table,
            id_param: None,
            soft_delete: None,
            parents: Vec::new(),
            view: None,
            middleware: Slot::new("middleware"),
            endpoints: Vec::new(),
        }
    }

    /// Name of the item path parameter. Default: the primary key column name.
    pub fn id_param(mut self, name: &'static str) -> Self {
        self.id_param = Some(name);
        self
    }

    /// Nests the resource under a parent: `/users/{user_id}/posts`. Call it once per level,
    /// outermost first. Every endpoint then checks the parent (404), filters on the link column,
    /// and insert sets the link column from the URL. The link column must not be fillable
    /// (`EFESUS-E019`): the URL decides it.
    ///
    /// ```ignore
    /// Resource::new("posts", &posts::TABLE)
    ///     .under(Parent::new("users", users::ID).param("user_id").link(posts::USER_ID))
    /// ```
    pub fn under(mut self, parent: Parent) -> Self {
        self.parents.push(parent);
        self
    }

    /// The default output shape of every endpoint that returns rows. An endpoint's own
    /// `.view(..)` replaces it.
    pub fn view(mut self, view: View) -> Self {
        self.view = Some(view);
        self
    }

    /// Soft delete for every endpoint of this resource. `column` must be a nullable timestamp
    /// (`EFESUS-E017`).
    ///
    /// - `delete` sets `column = now()` instead of deleting the row.
    /// - paginate, list_all and show skip rows where `column` is set.
    /// - update, patch and delete do not find them (404).
    /// - `force_delete` (needs this) deletes the row for real, deleted or not.
    pub fn soft_delete(mut self, column: Column) -> Self {
        self.soft_delete = Some(column);
        self
    }

    /// Runs `middleware` first on every endpoint of this resource, before the endpoint's own
    /// middlewares. `async fn(ctx: RequestCtx) -> HookResult<RequestCtx>`; `Err` stops the
    /// request. Appends; an endpoint can add more but cannot remove these.
    pub fn middleware(mut self, middleware: impl Hook<RequestCtx<S>>) -> Self {
        self.middleware.push_hook(middleware);
        self
    }

    /// Adds an endpoint. (Named `add` on purpose: it reads as "add this endpoint".)
    #[allow(clippy::should_implement_trait)]
    pub fn add(mut self, endpoint: impl Into<EndpointDef<S>>) -> Self {
        self.endpoints.push(endpoint.into());
        self
    }
}
