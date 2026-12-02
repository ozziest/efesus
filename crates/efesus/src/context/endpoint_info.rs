use crate::schema::{Column, Table};

/// The kind of a built-in endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointKind {
    Insert,
    Paginate,
    ListAll,
    Show,
    Update,
    Patch,
    Delete,
    ForceDelete,
    /// A custom route (`efesus::route`).
    Custom,
}

impl EndpointKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            EndpointKind::Insert => "insert",
            EndpointKind::Paginate => "paginate",
            EndpointKind::ListAll => "list_all",
            EndpointKind::Show => "show",
            EndpointKind::Update => "update",
            EndpointKind::Patch => "patch",
            EndpointKind::Delete => "delete",
            EndpointKind::ForceDelete => "force_delete",
            EndpointKind::Custom => "custom",
        }
    }
}

/// Where a context comes from: `ctx.endpoint.version`, `.resource`, `.kind`, `.table`.
#[derive(Debug, Clone, Copy)]
pub struct EndpointInfo {
    pub version: &'static str,
    pub resource: &'static str,
    pub kind: EndpointKind,
    pub table: &'static Table,
    /// The name of the item path parameter (`{id}`); defaults to the primary key column name.
    pub id_param: &'static str,
    /// The resource's `.soft_delete(column)`, if any.
    pub soft_delete: Option<Column>,
}

impl EndpointInfo {
    /// For unit tests of hooks: `EndpointInfo::test(&users::TABLE, EndpointKind::Insert)`.
    pub fn test(table: &'static Table, kind: EndpointKind) -> Self {
        Self { version: "test", resource: table.name, kind, table, id_param: table.primary_key.name, soft_delete: None }
    }
}
