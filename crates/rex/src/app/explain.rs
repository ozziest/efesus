//! `rex routes --explain`: what a route does, from its config.

use serde_json::{Value, json};

use super::route::{Route, handler_name};
use crate::endpoints::EndpointDef;
use crate::handlers::{self, Step};

/// One route as `rex routes` shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteInfo {
    pub method: String,
    pub path: String,
    pub version: &'static str,
    pub resource: &'static str,
    pub kind: &'static str,
    pub handler: &'static str,
    pub table: &'static str,
    pub primary_key: String,
    pub transaction: bool,
    /// Steps of a successful request, in order (wrapper + handler + commit events). Labels are
    /// exactly what the request records (`x-rex-steps`).
    pub steps: Vec<Step>,
}

pub(crate) fn route_info<S: Send + Sync + 'static>(route: &Route<S>) -> RouteInfo {
    let transaction = route.endpoint.transaction();
    let mut steps = handlers::slot_steps(&route.middleware);
    if transaction {
        steps.push(Step::new("transaction.open", ""));
    }
    let (handler_steps, commit_events) = match &route.endpoint {
        EndpointDef::Insert(cfg) => {
            (handlers::describe_insert(cfg, &route.info), cfg.common.commit_events.step_names())
        }
        EndpointDef::Paginate(cfg) => {
            (handlers::describe_paginate(cfg, &route.info), cfg.common.commit_events.step_names())
        }
        EndpointDef::ListAll(cfg) => {
            (handlers::describe_list_all(cfg, &route.info), cfg.common.commit_events.step_names())
        }
        EndpointDef::Show(cfg) => (handlers::describe_show(cfg, &route.info), cfg.common.commit_events.step_names()),
        EndpointDef::Update(cfg) => {
            (handlers::describe_update(cfg, &route.info), cfg.common.commit_events.step_names())
        }
        EndpointDef::Patch(cfg) => (handlers::describe_patch(cfg, &route.info), cfg.common.commit_events.step_names()),
        EndpointDef::Delete(cfg) => {
            (handlers::describe_delete(cfg, &route.info), cfg.common.commit_events.step_names())
        }
        EndpointDef::ForceDelete(cfg) => {
            (handlers::describe_force_delete(cfg, &route.info), cfg.common.commit_events.step_names())
        }
    };
    steps.extend(handler_steps);
    if transaction {
        steps.push(Step::new("transaction.commit", ""));
    }
    steps.extend(commit_events.into_iter().map(|label| Step::new(label, "")));

    let pk = route.info.table.primary_key;
    RouteInfo {
        method: route.method.to_string(),
        path: route.path.clone(),
        version: route.info.version,
        resource: route.info.resource,
        kind: route.info.kind.as_str(),
        handler: handler_name(route.info.kind),
        table: route.info.table.name,
        primary_key: format!("{}, {}", pk.name, pk.ty.label()),
        transaction,
        steps,
    }
}

impl RouteInfo {
    /// The step labels only, in order.
    pub fn step_labels(&self) -> Vec<String> {
        self.steps.iter().map(|s| s.label.clone()).collect()
    }

    /// `GET /api/v1/users   v1 · users · paginate → rex::handlers::paginate`
    pub fn summary(&self) -> String {
        format!(
            "{} {}  {} · {} · {} → {}",
            self.method, self.path, self.version, self.resource, self.kind, self.handler
        )
    }

    /// The full `--explain` text.
    pub fn explain(&self) -> String {
        let mut out = format!("{}\n", self.summary());
        out.push_str(&format!("  table        {} (pk: {})\n", self.table, self.primary_key));
        out.push_str(&format!("  transaction  {}\n", if self.transaction { "yes" } else { "no" }));
        out.push_str("  steps\n");
        for (i, step) in self.steps.iter().enumerate() {
            let label = match step.label.strip_prefix("> ") {
                Some(rest) => format!("▸ {rest}"),
                None => step.label.clone(),
            };
            let line = format!("    {:>2}  {label:<22}  {}", i + 1, step.detail);
            out.push_str(line.trim_end());
            out.push('\n');
        }
        out
    }

    pub fn to_json(&self) -> Value {
        json!({
            "method": self.method,
            "path": self.path,
            "version": self.version,
            "resource": self.resource,
            "endpoint": self.kind,
            "handler": self.handler,
            "table": self.table,
            "primary_key": self.primary_key,
            "transaction": self.transaction,
            "steps": self.steps.iter().map(|s| json!({ "step": s.label, "detail": s.detail })).collect::<Vec<_>>(),
        })
    }
}
