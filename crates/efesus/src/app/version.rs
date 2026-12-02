use super::Resource;
use crate::context::EndpointKind;
use crate::error::Halt;
use crate::http::Request;
use crate::i18n::Languages;
use crate::record::Record;
use crate::route::CustomRoute;
use crate::view::RecordMap;

/// An API version: `/{prefix}/{name}/..`. The name must be alphanumeric (`v1`, `beta`).
pub struct Version<S> {
    pub(crate) name: &'static str,
    pub(crate) resources: Vec<Resource<S>>,
    /// `None` = every endpoint kind.
    pub(crate) maps: Vec<(Option<Vec<EndpointKind>>, RecordMap)>,
    pub(crate) routes: Vec<CustomRoute<S>>,
    pub(crate) languages: Languages,
}

impl<S: Send + Sync + 'static> Version<S> {
    pub fn new(name: &'static str) -> Self {
        Self { name, resources: Vec::new(), maps: Vec::new(), routes: Vec::new(), languages: Languages::default() }
    }

    pub fn resource(mut self, resource: Resource<S>) -> Self {
        self.resources.push(resource);
        self
    }

    /// The languages of this version: the request language is chosen from `Accept-Language`
    /// among `supported`, else `default`. Validation messages come in it (Efesus has `en`, `tr`,
    /// `de`; others are `EFESUS-E060`), and responses carry `Content-Language`. Default: `["en"]`.
    pub fn languages(mut self, supported: impl IntoIterator<Item = &'static str>, default: &'static str) -> Self {
        self.languages = Languages::new(supported, default);
        self
    }

    /// A custom route under this version: `.route(route::post("/login").handler(auth::login))`
    /// serves `/{prefix}/{version}/login`.
    pub fn route(mut self, route: CustomRoute<S>) -> Self {
        self.routes.push(route);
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
