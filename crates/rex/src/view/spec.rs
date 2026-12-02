use super::RecordMap;
use crate::error::Halt;
use crate::http::Request;
use crate::record::Record;
use crate::schema::{Column, Table};

/// What a row of `table` looks like in a response.
///
/// ```ignore
/// pub fn public_user() -> View {
///     View::new(&users::TABLE).hide([users::PASSWORD]).map(add_fullname)
/// }
///
/// fn add_fullname(mut record: Record, _req: &Request) -> Result<Record, Halt> {
///     let name = record.require_str(users::NAME)?.to_string();
///     record.set_extra("fullname", name);
///     Ok(record)
/// }
/// ```
///
/// Views are plain values: `public_user().map(sign)` or `.extend(other)` build new ones.
#[derive(Clone, Debug)]
pub struct View {
    pub(crate) table: &'static Table,
    pub(crate) hidden: Vec<Column>,
    pub(crate) maps: Vec<RecordMap>,
}

impl View {
    /// A view of `table` that changes nothing until `hide` or `map` is called.
    pub fn new(table: &'static Table) -> Self {
        Self { table, hidden: Vec::new(), maps: Vec::new() }
    }

    /// The row as stored, said explicitly.
    pub fn raw(table: &'static Table) -> Self {
        Self::new(table)
    }

    /// Removes these columns from the output (appends). Applied after every map.
    pub fn hide(mut self, columns: impl IntoIterator<Item = Column>) -> Self {
        self.hidden.extend(columns);
        self
    }

    /// Adds a map function (appends; they run in order).
    pub fn map<F>(mut self, f: F) -> Self
    where
        F: Fn(Record, &Request) -> Result<Record, Halt> + Send + Sync + 'static,
    {
        self.maps.push(RecordMap::new(f));
        self
    }

    /// Adds `other`'s hidden columns and maps after this view's.
    pub fn extend(mut self, other: View) -> Self {
        self.hidden.extend(other.hidden);
        self.maps.extend(other.maps);
        self
    }

    /// `hide: password · map: my_api::views::add_fullname`
    pub fn describe(&self) -> String {
        let mut parts = Vec::new();
        if !self.hidden.is_empty() {
            parts.push(format!("hide: {}", self.hidden.iter().map(|c| c.name).collect::<Vec<_>>().join(", ")));
        }
        if !self.maps.is_empty() {
            parts.push(format!("map: {}", self.maps.iter().map(RecordMap::name).collect::<Vec<_>>().join(", ")));
        }
        parts.join(" · ")
    }
}
