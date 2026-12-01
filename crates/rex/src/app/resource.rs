use crate::endpoints::EndpointDef;
use crate::schema::Table;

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
    pub(crate) endpoints: Vec<EndpointDef<S>>,
}

impl<S: Send + Sync + 'static> Resource<S> {
    /// `path` is the URL segment, written as is (no pluralizing or case changes).
    pub fn new(path: &'static str, table: &'static Table) -> Self {
        Self { path, table, id_param: None, endpoints: Vec::new() }
    }

    /// Name of the item path parameter. Default: the primary key column name.
    pub fn id_param(mut self, name: &'static str) -> Self {
        self.id_param = Some(name);
        self
    }

    /// Adds an endpoint. (Named `add` on purpose: it reads as "add this endpoint".)
    #[allow(clippy::should_implement_trait)]
    pub fn add(mut self, endpoint: impl Into<EndpointDef<S>>) -> Self {
        self.endpoints.push(endpoint.into());
        self
    }
}
