use super::Resource;
use crate::context::EndpointKind;
use crate::error::Halt;
use crate::http::Request;
use crate::record::Record;
use crate::view::RecordMap;

/// An API version: `/{prefix}/{name}/..`. The name must be alphanumeric (`v1`, `beta`).
pub struct Version<S> {
    pub(crate) name: &'static str,
    pub(crate) resources: Vec<Resource<S>>,
    /// `None` = every endpoint kind.
    pub(crate) maps: Vec<(Option<Vec<EndpointKind>>, RecordMap)>,
}

impl<S: Send + Sync + 'static> Version<S> {
    pub fn new(name: &'static str) -> Self {
        Self { name, resources: Vec::new(), maps: Vec::new() }
    }

    pub fn resource(mut self, resource: Resource<S>) -> Self {
        self.resources.push(resource);
        self
    }

    /// Runs `f` on every output row of every endpoint in this version, after the view's maps
    /// and before its hidden columns are removed. Appends.
    pub fn map_records<F>(mut self, f: F) -> Self
    where
        F: Fn(Record, &Request) -> Result<Record, Halt> + Send + Sync + 'static,
    {
        self.maps.push((None, RecordMap::new(f)));
        self
    }

    /// Like `map_records`, only on the listed endpoint kinds.
    pub fn map_records_for<F>(mut self, kinds: impl IntoIterator<Item = EndpointKind>, f: F) -> Self
    where
        F: Fn(Record, &Request) -> Result<Record, Halt> + Send + Sync + 'static,
    {
        self.maps.push((Some(kinds.into_iter().collect()), RecordMap::new(f)));
        self
    }
}
