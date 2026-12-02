//! `App::build()` step by step: each version's resources and custom routes become `Route`s,
//! and every check of the way adds to `errors` (all are reported together).

use super::checks;
use super::resource::Resource;
use super::route::{Route, base_path, shape_of};
use super::version::Version;
use crate::context::{EndpointInfo, EndpointKind};
use crate::endpoints::EndpointDef;
use crate::error::BuildError;
use crate::i18n::Languages;
use crate::include::Include;
use crate::route::CustomRoute;
use crate::view::{Presenter, RecordMap};

pub(crate) struct Assembly<S> {
    pub prefix: String,
    pub postgres: bool,
    pub errors: Vec<BuildError>,
    pub routes: Vec<Route<S>>,
}

impl<S: Send + Sync + 'static> Assembly<S> {
    pub fn version(&mut self, version: Version<S>) {
        let version_base = base_path(&self.prefix, version.name, &[], "");
        self.errors.extend(checks::languages(version.name, &version.languages));
        for route in version.routes {
            self.custom(version.name, &version_base, &version.languages, route);
        }
        for resource in version.resources {
            self.resource(version.name, &version.maps, &version.languages, resource);
        }
    }

    /// `App::route(..)`: the path is used as written.
    pub fn app_route(&mut self, route: CustomRoute<S>) {
        self.custom("-", "", &Languages::default(), route);
    }

    fn custom(&mut self, version: &'static str, base: &str, languages: &Languages, route: CustomRoute<S>) {
        let at = format!("{version} · {} {}", route.method, route.path);
        self.errors.extend(checks::custom_path(&at, route.path));
        let path = format!("{base}{}", route.path);
        let middleware = route.middleware.clone();
        let method = route.method.clone();
        let endpoint = EndpointDef::Custom(route);
        let languages = languages.clone();
        self.routes.push(Route { method, path, version, resource: "", info: None, languages, middleware, endpoint });
    }

    fn resource(
        &mut self,
        version: &'static str,
        maps: &[(Option<Vec<EndpointKind>>, RecordMap)],
        languages: &Languages,
        mut resource: Resource<S>,
    ) {
        let at = format!("{version} · {}", resource.path);
        self.errors.extend(checks::resource_path(&at, resource.path));
        self.errors.extend(checks::soft_delete_column(&at, resource.table, resource.soft_delete));
        let base = base_path(&self.prefix, version, &resource.parents, resource.path);
        let id_param = resource.id_param.unwrap_or(resource.table.primary_key.name);
        self.errors.extend(checks::parents(&at, resource.table, &resource.parents, id_param));

        for mut endpoint in std::mem::take(&mut resource.endpoints) {
            let kind = endpoint.kind();
            let endpoint_at = format!("{at} · {}", kind.as_str());
            endpoint.set_parents(&resource.parents);
            self.output(&endpoint_at, &resource, maps, &mut endpoint);
            self.errors.extend(checks::endpoint(&endpoint_at, resource.table, &endpoint));
            self.errors.extend(checks::needs_soft_delete(&endpoint_at, kind, resource.soft_delete));
            self.errors.extend(checks::link_not_writable(&endpoint_at, &endpoint, &resource.parents));
            if let Some(rules) = endpoint.query_rules() {
                self.errors.extend(checks::query_rules(
                    &endpoint_at,
                    resource.table,
                    rules,
                    resource.soft_delete,
                    self.postgres,
                ));
            }
            let (method, path) = match &endpoint {
                EndpointDef::Custom(route) => {
                    self.errors.extend(checks::custom_path(&endpoint_at, route.path));
                    (route.method.clone(), format!("{base}{}", route.path))
                }
                _ => {
                    let shape = shape_of(kind);
                    (shape.method.clone(), shape.path(&base, id_param))
                }
            };
            let info = EndpointInfo {
                version,
                resource: resource.path,
                kind,
                table: resource.table,
                id_param,
                soft_delete: resource.soft_delete,
            };
            let mut middleware = resource.middleware.clone();
            middleware.extend(endpoint.middleware());
            self.routes.push(Route {
                method,
                path,
                version,
                resource: resource.path,
                info: Some(info),
                languages: languages.clone(),
                middleware,
                endpoint,
            });
        }
    }

    /// The output step of one endpoint (view, version maps, fields) and of its includes.
    fn output(
        &mut self,
        at: &str,
        resource: &Resource<S>,
        maps: &[(Option<Vec<EndpointKind>>, RecordMap)],
        endpoint: &mut EndpointDef<S>,
    ) {
        let kind = endpoint.kind();
        let presenter = Presenter {
            view: endpoint.view().or(resource.view.as_ref()).cloned(),
            version_maps: maps
                .iter()
                .filter(|(kinds, _)| kinds.as_ref().is_none_or(|k| k.contains(&kind)))
                .map(|(_, map)| map.clone())
                .collect(),
            fields_of: endpoint.opens_fields().then_some(resource.table),
        };
        self.errors.extend(checks::view(at, resource.table, presenter.view.as_ref()));
        if let Some(rules) = endpoint.query_rules_mut() {
            self.errors.extend(checks::includes(at, resource.table, &rules.includes));
            prepare_includes(&mut rules.includes, &presenter.version_maps);
        }
        endpoint.set_presenter(presenter);
    }
}

/// Each include's output step: its view, the version maps, and field picking when it opened
/// `{..}` fields. Recursive.
fn prepare_includes(includes: &mut [Include], version_maps: &[RecordMap]) {
    for include in includes {
        include.presenter = Presenter {
            view: Some(include.view.clone()),
            version_maps: version_maps.to_vec(),
            fields_of: include.fields.is_some().then_some(include.view.table),
        };
        prepare_includes(&mut include.children, version_maps);
    }
}
