use std::sync::Arc;

use super::built::{BuiltApp, Runtime};
use super::checks;
use super::config::AppConfig;
use super::conflicts::find_conflicts;
use super::route::{Route, base_path, shape_of};
use super::version::Version;
use crate::context::EndpointInfo;
use crate::db::Database;
use crate::error::{BuildError, BuildErrors};
use crate::include::Include;
use crate::view::{Presenter, RecordMap};

/// The application. `S` is your `AppState` (use `()` if you have none).
///
/// ```ignore
/// let app = App::new(config, db, AppState { .. })
///     .version(v1::version())
///     .build()?;            // all startup checks, all errors at once
/// app.run().await
/// ```
pub struct App<S> {
    config: AppConfig,
    db: Database,
    state: S,
    versions: Vec<Version<S>>,
}

impl<S: Send + Sync + 'static> App<S> {
    pub fn new(config: AppConfig, db: Database, state: S) -> Self {
        Self { config, db, state, versions: Vec::new() }
    }

    pub fn version(mut self, version: Version<S>) -> Self {
        self.versions.push(version);
        self
    }

    /// Checks the whole configuration and builds the route table. Returns every problem at once.
    pub fn build(self) -> Result<BuiltApp<S>, BuildErrors> {
        let mut errors: Vec<BuildError> = Vec::new();
        let mut routes: Vec<Route<S>> = Vec::new();
        let mut names: Vec<&'static str> = Vec::new();

        for version in self.versions {
            errors.extend(checks::version_name(version.name));
            if names.contains(&version.name) {
                errors.push(BuildError::new(
                    "REX-E002",
                    version.name,
                    format!("version `{}` is added twice.", version.name),
                    "remove one of the `.version(..)` calls.",
                ));
            }
            names.push(version.name);

            for resource in version.resources {
                let at = format!("{} · {}", version.name, resource.path);
                errors.extend(checks::resource_path(&at, resource.path));
                errors.extend(checks::soft_delete_column(&at, resource.table, resource.soft_delete));
                let base = base_path(&self.config.prefix, version.name, &resource.parents, resource.path);
                let id_param = resource.id_param.unwrap_or(resource.table.primary_key.name);
                errors.extend(checks::parents(&at, resource.table, &resource.parents, id_param));

                for mut endpoint in resource.endpoints {
                    endpoint.set_parents(&resource.parents);
                    let kind = endpoint.kind();
                    let presenter = Presenter {
                        view: endpoint.view().or(resource.view.as_ref()).cloned(),
                        version_maps: version
                            .maps
                            .iter()
                            .filter(|(kinds, _)| kinds.as_ref().is_none_or(|k| k.contains(&kind)))
                            .map(|(_, map)| map.clone())
                            .collect(),
                        fields_of: endpoint.opens_fields().then_some(resource.table),
                    };
                    errors.extend(checks::view(
                        &format!("{at} · {}", kind.as_str()),
                        resource.table,
                        presenter.view.as_ref(),
                    ));
                    if let Some(rules) = endpoint.query_rules_mut() {
                        errors.extend(checks::includes(
                            &format!("{at} · {}", kind.as_str()),
                            resource.table,
                            &rules.includes,
                        ));
                        prepare_includes(&mut rules.includes, &presenter.version_maps);
                    }
                    endpoint.set_presenter(presenter);
                    let endpoint_at = format!("{at} · {}", kind.as_str());
                    errors.extend(checks::endpoint(&endpoint_at, resource.table, &endpoint));
                    errors.extend(checks::needs_soft_delete(&endpoint_at, kind, resource.soft_delete));
                    errors.extend(checks::link_not_writable(&endpoint_at, &endpoint, &resource.parents));
                    if let Some(rules) = endpoint.query_rules() {
                        let postgres = matches!(self.db, Database::Postgres(_));
                        errors.extend(checks::query_rules(
                            &endpoint_at,
                            resource.table,
                            rules,
                            resource.soft_delete,
                            postgres,
                        ));
                    }
                    let shape = shape_of(kind);
                    let (method, path) = (shape.method.clone(), shape.path(&base, id_param));
                    let info = EndpointInfo {
                        version: version.name,
                        resource: resource.path,
                        kind,
                        table: resource.table,
                        id_param,
                        soft_delete: resource.soft_delete,
                    };
                    let mut middleware = resource.middleware.clone();
                    middleware.extend(endpoint.middleware());
                    routes.push(Route { method, path, info, middleware, endpoint });
                }
            }
        }

        let pairs: Vec<(String, String)> = routes.iter().map(|r| (r.method.to_string(), r.path.clone())).collect();
        for problem in find_conflicts(&pairs) {
            errors.push(BuildError::new(
                "REX-E030",
                "routes",
                problem,
                "remove the duplicate endpoint or change its resource path / id_param.",
            ));
        }

        if !errors.is_empty() {
            return Err(BuildErrors(errors));
        }
        let runtime = Runtime { db: self.db, state: Arc::new(self.state), config: self.config };
        Ok(BuiltApp::new(routes, runtime))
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
