//! Build-time checks (`App::build()`). Each returns `BuildError`s; build reports all of them.

use crate::context::EndpointKind;
use crate::endpoints::EndpointDef;
use crate::error::BuildError;
use crate::form::Form;
use crate::i18n::Languages;
use crate::include::Include;
use crate::parents::Parent;
use crate::query::{FieldsRule, Op, QueryRules};
use crate::schema::{Column, ColumnType, Relation, RelationKind, Table};
use crate::view::View;

/// EFESUS-E001: version names must be non-empty and alphanumeric.
pub(crate) fn version_name(name: &str) -> Option<BuildError> {
    if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    Some(BuildError::new(
        "EFESUS-E001",
        name,
        format!("version name `{name}` is not alphanumeric."),
        "use a name like `v1` or `beta`.",
    ))
}

/// EFESUS-E003: resource paths are one URL segment of `a-z A-Z 0-9 _ -`.
pub(crate) fn resource_path(at: &str, path: &str) -> Option<BuildError> {
    let ok = !path.is_empty() && path.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if ok {
        return None;
    }
    Some(BuildError::new(
        "EFESUS-E003",
        at,
        format!("resource path `{path}` must be a single URL segment (letters, digits, `_`, `-`)."),
        "write the segment without slashes or braces, e.g. `users`.",
    ))
}

/// Column-level checks of one endpoint.
pub(crate) fn endpoint<S>(at: &str, table: &Table, endpoint: &EndpointDef<S>) -> Vec<BuildError> {
    let mut errors = Vec::new();
    match endpoint {
        EndpointDef::Insert(e) => {
            form(at, table, &e.form, &mut errors);
            references(at, table, &e.references, &mut errors);
            if let Some((created, updated)) = e.timestamps {
                timestamp_column(at, table, "timestamps", created, &mut errors);
                timestamp_column(at, table, "timestamps", updated, &mut errors);
            }
        }
        EndpointDef::Update(e) => {
            form(at, table, &e.form, &mut errors);
            references(at, table, &e.references, &mut errors);
            if let Some(column) = e.touch {
                timestamp_column(at, table, "touch", column, &mut errors);
            }
        }
        EndpointDef::Patch(e) => {
            form(at, table, &e.form, &mut errors);
            references(at, table, &e.references, &mut errors);
            if let Some(column) = e.touch {
                timestamp_column(at, table, "touch", column, &mut errors);
            }
        }
        EndpointDef::Paginate(_)
        | EndpointDef::ListAll(_)
        | EndpointDef::Show(_)
        | EndpointDef::Delete(_)
        | EndpointDef::ForceDelete(_)
        | EndpointDef::Custom(_) => {}
    }
    errors
}

fn form(at: &str, table: &Table, form: &Form, errors: &mut Vec<BuildError>) {
    for column in form.fillable_columns() {
        belongs(at, table, "fillable", *column, errors);
    }
    if form.fillable_columns().is_empty() {
        tracing::warn!(target: "efesus", at, "fillable is empty: this endpoint accepts no fields from the body");
    }
    let Some(rules) = form.rules() else { return };
    for (column, rule, problem) in rules.problems() {
        errors.push(BuildError::new(
            "EFESUS-E004",
            at,
            format!("validate: rule {rule} on {} cannot work: {problem}.", column.qualified()),
            "fix the rule's argument.",
        ));
    }
    for column in rules.read_columns() {
        belongs(at, table, "validate", column, errors);
    }
    for column in rules.columns() {
        if !table.contains(&column) {
            belongs(at, table, "validate", column, errors);
        } else if !form.fillable_columns().contains(&column) {
            errors.push(BuildError::new(
                "EFESUS-E011",
                at,
                format!(
                    "validate: a rule is set on {}, but it is not fillable, so the value would always be missing.",
                    column.qualified()
                ),
                format!("add {} to .fillable([..]) or remove its rule.", column.name),
            ));
        }
    }
}

/// EFESUS-E010 / EFESUS-E023: `check_references` takes `has_one` relations that start at this table.
fn references(at: &str, table: &Table, relations: &[Relation], errors: &mut Vec<BuildError>) {
    for relation in relations {
        if relation.kind != RelationKind::HasOne {
            errors.push(BuildError::new(
                "EFESUS-E023",
                at,
                format!(
                    "check_references: `{}` ({}) is has_many; only a has_one foreign key points at one row.",
                    relation.name,
                    relation.describe()
                ),
                "pass the has_one relation of this table's foreign key, e.g. Relation::has_one(\"author\", posts::USER_ID, users::ID).",
            ));
        } else {
            belongs(at, table, "check_references", relation.local, errors);
        }
    }
}

/// EFESUS-E010: the column must be one of the resource table's columns.
fn belongs(at: &str, table: &Table, what: &str, column: Column, errors: &mut Vec<BuildError>) {
    if !table.contains(&column) {
        errors.push(BuildError::new(
            "EFESUS-E010",
            at,
            format!("{what}: {} does not belong to table {}.", column.qualified(), table.name),
            format!("use a column of {} (crate::schema::{}::*).", table.name, table.name),
        ));
    }
}

/// EFESUS-E016: timestamps/touch columns must be `Timestamp` columns.
fn timestamp_column(at: &str, table: &Table, what: &str, column: Column, errors: &mut Vec<BuildError>) {
    belongs(at, table, what, column, errors);
    if table.contains(&column) && column.ty != ColumnType::Timestamp {
        errors.push(BuildError::new(
            "EFESUS-E016",
            at,
            format!("{what}: {} is {}, not a timestamp.", column.qualified(), column.ty.label()),
            "use a TIMESTAMPTZ (Postgres) / TIMESTAMP (SQLite) column.",
        ));
    }
}

/// EFESUS-E010 / EFESUS-E017: the soft delete column belongs to the table and is a nullable timestamp.
pub(crate) fn soft_delete_column(at: &str, table: &Table, column: Option<Column>) -> Vec<BuildError> {
    let mut errors = Vec::new();
    let Some(column) = column else { return errors };
    belongs(at, table, "soft_delete", column, &mut errors);
    if table.contains(&column) && (column.ty != ColumnType::Timestamp || !column.nullable) {
        errors.push(BuildError::new(
            "EFESUS-E017",
            at,
            format!(
                "soft_delete: {} must be a nullable timestamp, but it is {}{}.",
                column.qualified(),
                column.ty.label(),
                if column.nullable { "" } else { " NOT NULL" }
            ),
            "add a `deleted_at TIMESTAMPTZ NULL` (Postgres) / `deleted_at TIMESTAMP NULL` (SQLite) column, then `efesus schema pull`.",
        ));
    }
    errors
}

/// EFESUS-E013: an endpoint that only makes sense with soft delete, on a resource without it.
pub(crate) fn needs_soft_delete(at: &str, kind: EndpointKind, soft_delete: Option<Column>) -> Option<BuildError> {
    if kind != EndpointKind::ForceDelete || soft_delete.is_some() {
        return None;
    }
    Some(BuildError::new(
        "EFESUS-E013",
        at,
        "force_delete needs soft delete, but this resource has none: `delete` already deletes the row.",
        "add `.soft_delete(DELETED_AT)` to the resource, or remove force_delete.",
    ))
}

/// EFESUS-E018 / EFESUS-E010 / EFESUS-E017: each `.under(..)` level is complete and its columns fit.
pub(crate) fn parents(at: &str, table: &Table, parents: &[Parent], id_param: &str) -> Vec<BuildError> {
    let mut errors = Vec::new();
    let mut params: Vec<&str> = vec![id_param];
    for (i, parent) in parents.iter().enumerate() {
        let level = format!("under(Parent::new(\"{}\", {}))", parent.segment, parent.key.qualified());
        let incomplete = |what: &str, fix: String| BuildError::new("EFESUS-E018", at, format!("{level}: {what}"), fix);
        let segment_ok = !parent.segment.is_empty()
            && parent.segment.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        if !segment_ok {
            errors.push(incomplete(
                "the segment must be one URL segment (letters, digits, `_`, `-`).",
                "e.g. \"users\".".into(),
            ));
        }
        match parent.param {
            None => errors.push(incomplete(
                "no path parameter name.",
                format!("add .param(\"{}_id\") (any name you choose).", parent.segment),
            )),
            Some(param) if param.is_empty() || !param.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => errors
                .push(incomplete(
                    &format!("param `{param}` must be letters, digits and `_`."),
                    "e.g. .param(\"user_id\").".into(),
                )),
            Some(param) if params.contains(&param) => errors.push(incomplete(
                &format!("param `{param}` is used twice in this path."),
                "give every level (and Resource::id_param) its own name.".into(),
            )),
            Some(param) => params.push(param),
        }
        // The link column lives in the next level: the next parent's table, or the resource's.
        let next_table = parents.get(i + 1).map(|p| p.key.table).unwrap_or(table.name);
        match parent.link {
            None => errors.push(incomplete(
                "no link column.",
                format!("add .link(<{next_table} column that holds {}>).", parent.key.qualified()),
            )),
            Some(link) if link.table != next_table => errors.push(BuildError::new(
                "EFESUS-E010",
                at,
                format!("{level}: link {} does not belong to table {next_table}.", link.qualified()),
                format!("use the {next_table} column that holds {}.", parent.key.qualified()),
            )),
            Some(_) => {}
        }
        if let Some(column) = parent.soft_delete {
            let fits = column.table == parent.key.table && column.ty == ColumnType::Timestamp && column.nullable;
            if !fits {
                errors.push(BuildError::new(
                    "EFESUS-E017",
                    at,
                    format!(
                        "{level}: soft_delete {} must be a nullable timestamp of {}.",
                        column.qualified(),
                        parent.key.table
                    ),
                    format!("use {}'s deleted_at column.", parent.key.table),
                ));
            }
        }
    }
    errors
}

/// EFESUS-E019: in a nested resource the URL decides the link column, so a write endpoint must not
/// accept it from the body (it would be overwritten on insert and could move a row to another
/// parent on update).
pub(crate) fn link_not_writable<S>(at: &str, endpoint: &EndpointDef<S>, parents: &[Parent]) -> Option<BuildError> {
    let link = parents.last()?.link?;
    let form = match endpoint {
        EndpointDef::Insert(e) => &e.form,
        EndpointDef::Update(e) => &e.form,
        EndpointDef::Patch(e) => &e.form,
        _ => return None,
    };
    let fillable = form.fillable_columns().contains(&link);
    let has_rules = form.rules().is_some_and(|r| r.columns().any(|c| c == link));
    if !fillable && !has_rules {
        return None;
    }
    Some(BuildError::new(
        "EFESUS-E019",
        at,
        format!(
            "{} is the parent link of this nested resource; the URL sets it, so it must not be fillable or validated.",
            link.qualified()
        ),
        format!(
            "remove {} from .fillable([..]) and its rules (use a separate Form for the nested resource).",
            link.name
        ),
    ))
}

/// EFESUS-E021 / EFESUS-E010: a view describes the resource's table, and hides its columns.
pub(crate) fn view(at: &str, table: &Table, view: Option<&View>) -> Vec<BuildError> {
    let mut errors = Vec::new();
    let Some(view) = view else { return errors };
    if view.table.name != table.name {
        errors.push(BuildError::new(
            "EFESUS-E021",
            at,
            format!("view: the view is for table {}, but this resource publishes {}.", view.table.name, table.name),
            format!("use a View::new(&{}::TABLE) view here.", table.name),
        ));
        return errors;
    }
    for column in &view.hidden {
        belongs(at, table, "view.hide", *column, &mut errors);
    }
    errors.extend(super::doc_checks::documented_fields(at, table, view));
    errors
}

/// Query features of a reading endpoint: their columns belong to the table, their operators fit
/// the column types and the backend, related filters use has_one relations of this table.
pub(crate) fn query_rules(
    at: &str,
    table: &Table,
    rules: &QueryRules,
    soft_delete: Option<Column>,
    postgres: bool,
) -> Vec<BuildError> {
    let mut errors = Vec::new();
    if let FieldsRule::List(list) = &rules.fields {
        list.iter().for_each(|c| belongs(at, table, "fields", *c, &mut errors));
    }
    rules.sort_by.iter().for_each(|c| belongs(at, table, "sort_by", *c, &mut errors));
    rules.default_sort.iter().for_each(|(c, _)| belongs(at, table, "default_sort", *c, &mut errors));
    if rules.with_trashed && soft_delete.is_none() {
        errors.push(BuildError::new(
            "EFESUS-E013",
            at,
            "with_trashed needs soft delete, but this resource has none.",
            "add `.soft_delete(DELETED_AT)` to the resource, or remove with_trashed.",
        ));
    }
    if let Some(filters) = &rules.filters {
        for (column, ops) in &filters.columns {
            belongs(at, table, "filter", *column, &mut errors);
            filter_ops(at, &column.qualified(), *column, ops, postgres, &mut errors);
        }
        for (relation, column, ops) in &filters.related {
            let name = format!("{}.{}", relation.name, column.name);
            if relation.kind != RelationKind::HasOne {
                errors.push(BuildError::new(
                    "EFESUS-E022",
                    at,
                    format!(
                        "filter: `{}` is has_many; a related filter needs one row per row (has_one).",
                        relation.name
                    ),
                    "use a has_one relation of this table, or filter in a before_query hook.",
                ));
                continue;
            }
            if relation.local.table != table.name || relation.name == table.name {
                errors.push(BuildError::new(
                    "EFESUS-E020",
                    at,
                    format!(
                        "filter: relation `{}` ({}) must start at {} and be named differently from it.",
                        relation.name,
                        relation.describe(),
                        table.name
                    ),
                    format!("use a relation whose first column is a {} column.", table.name),
                ));
                continue;
            }
            if column.table != relation.remote.table {
                errors.push(BuildError::new(
                    "EFESUS-E010",
                    at,
                    format!(
                        "filter: {} is not a column of {} (relation `{}`).",
                        column.qualified(),
                        relation.remote.table,
                        relation.name
                    ),
                    format!("use a {} column.", relation.remote.table),
                ));
                continue;
            }
            filter_ops(at, &name, *column, ops, postgres, &mut errors);
        }
    }
    errors
}

/// EFESUS-E012 (LIKE on a non-string column), EFESUS-E014 (ILIKE outside PostgreSQL), EFESUS-E015
/// (ordering comparisons on SQLite NUMERIC, which compares text).
fn filter_ops(at: &str, name: &str, column: Column, ops: &[Op], postgres: bool, errors: &mut Vec<BuildError>) {
    for op in ops {
        if op.is_like() && !column.ty.is_text() {
            errors.push(BuildError::new(
                "EFESUS-E012",
                at,
                format!(
                    "filter: {} is only allowed on string columns, but {name} is {}.",
                    op.label(),
                    column.ty.label()
                ),
                format!("remove {} from {name}, or use Ops::COMPARE.", op.label()),
            ));
        }
        if op.is_case_insensitive() && !postgres {
            errors.push(BuildError::new(
                "EFESUS-E014",
                at,
                format!("filter: {} on {name} needs PostgreSQL.", op.label()),
                "use Op::Like on SQLite (it is case-insensitive for ASCII there).",
            ));
        }
        if op.is_ordering() && !postgres && column.ty == ColumnType::Numeric {
            errors.push(BuildError::new(
                "EFESUS-E015",
                at,
                format!("filter: {} on {name} would compare NUMERIC as text on SQLite.", op.label()),
                "allow only Ops::EQUALITY / Ops::SET on this column with SQLite.",
            ));
        }
    }
}

/// Includes of one level: each relation starts at `parent`, its view is of the related table,
/// its columns belong there, and no name is used twice. Recurses into children.
pub(crate) fn includes(at: &str, parent: &Table, includes: &[Include]) -> Vec<BuildError> {
    let mut errors = Vec::new();
    let mut names: Vec<&str> = Vec::new();
    for include in includes {
        let relation = include.relation;
        let here = format!("{at} · include {}", relation.name);
        if names.contains(&relation.name) {
            errors.push(BuildError::new(
                "EFESUS-E020",
                &here,
                format!("include: `{}` is included twice at the same level.", relation.name),
                "remove one of the .include(..) calls.",
            ));
        }
        names.push(relation.name);
        if relation.local.table != parent.name {
            errors.push(BuildError::new(
                "EFESUS-E020",
                &here,
                format!(
                    "include: relation `{}` ({}) does not start at {}.",
                    relation.name,
                    relation.describe(),
                    parent.name
                ),
                format!("use a relation whose first column is a {} column.", parent.name),
            ));
            continue;
        }
        let table = include.view.table;
        if table.name != relation.remote.table {
            errors.push(BuildError::new(
                "EFESUS-E021",
                &here,
                format!(
                    "include: the view is for {}, but `{}` points at {}.",
                    table.name, relation.name, relation.remote.table
                ),
                format!("use a View::new(&{}::TABLE) view.", relation.remote.table),
            ));
            continue;
        }
        errors.extend(view(&here, table, Some(&include.view)));
        for column in include.fields.iter().flatten() {
            belongs(&here, table, "include.fields", *column, &mut errors);
        }
        for (column, _) in &include.order {
            belongs(&here, table, "include.order_by", *column, &mut errors);
        }
        errors.extend(soft_delete_column(&here, table, include.soft_delete));
        errors.extend(self::includes(at, table, &include.children));
    }
    errors
}

/// EFESUS-E003: a custom route path starts with `/` and has only path characters (`{param}` allowed).
pub(crate) fn custom_path(at: &str, path: &str) -> Option<BuildError> {
    let ok = path.starts_with('/')
        && !path.contains("//")
        && path.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-' | '.' | '{' | '}'));
    if ok {
        return None;
    }
    Some(BuildError::new(
        "EFESUS-E003",
        at,
        format!(
            "custom route path `{path}` must start with `/` and use letters, digits, `_`, `-`, `.`, `/` and `{{param}}`."
        ),
        "e.g. route::get(\"/stats\") or route::post(\"/{id}/activate\").",
    ))
}

/// EFESUS-E060: Efesus has messages for every listed language, and the default is one of them.
pub(crate) fn languages(at: &str, languages: &Languages) -> Vec<BuildError> {
    let mut errors = Vec::new();
    for tag in &languages.supported {
        if !crate::i18n::supports(tag) {
            errors.push(BuildError::new(
                "EFESUS-E060",
                at,
                format!("languages: Efesus has no messages for `{tag}`."),
                "use en, tr or de (with or without a region, e.g. en-GB).",
            ));
        }
    }
    if !languages.supported.contains(&languages.default) {
        errors.push(BuildError::new(
            "EFESUS-E060",
            at,
            format!("languages: the default `{}` is not in the supported list.", languages.default),
            "add it to the list, or pick a default from the list.",
        ));
    }
    errors
}
