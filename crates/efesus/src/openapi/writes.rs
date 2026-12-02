//! insert, update, patch, delete and force_delete.

use serde_json::{Value, json};

use super::body::{self, Body};
use super::operation::Op;
use super::registry::Components;
use super::responses::{Errors, json_body};
use crate::endpoints::{Insert, Patch, Update};
use crate::form::Form;
use crate::schema::{Column, Relation};

const OVERWRITTEN: &str = "a sent value is overwritten.";

pub(crate) fn insert<S>(op: &mut Op<'_>, components: &mut Components, errors: &Errors, e: &Insert<S>, row: Value) {
    let mut notes = Vec::new();
    // `form.bind_parent`: the innermost parent's link column comes from the URL.
    if let Some(parent) = op.parents.last()
        && let (Some(link), Some(param)) = (parent.link, parent.param)
    {
        op.line(format!("`{}` is taken from `{{{param}}}`.", link.name));
        notes.push((link, format!("Taken from `{{{param}}}` in the URL; {OVERWRITTEN}")));
    }
    if let Some((created, updated)) = e.timestamps {
        op.line(format!("`{}` and `{}` are set to the current time.", created.name, updated.name));
        for column in [created, updated] {
            notes.push((column, format!("Set to the current time; {OVERWRITTEN}")));
        }
    }
    references(op, &mut notes, &e.references);
    write(op, components, errors, &e.form, true, notes);
    op.respond("201", json_body("The created item.", row));
}

pub(crate) fn update<S>(op: &mut Op<'_>, components: &mut Components, errors: &Errors, e: &Update<S>, row: Value) {
    op.line("Writes only the sent fillable fields. The rules check the sent fields.");
    let item = ItemForm { form: &e.form, touch: e.touch, relations: &e.references, list_required: true };
    item_write(op, components, errors, &item, row);
}

pub(crate) fn patch<S>(op: &mut Op<'_>, components: &mut Components, errors: &Errors, e: &Patch<S>, row: Value) {
    op.line(
        "Writes only the sent fillable fields. The rules check the stored item with the sent fields on top, so \
         `required` fields need not be sent again.",
    );
    let item = ItemForm { form: &e.form, touch: e.touch, relations: &e.references, list_required: false };
    item_write(op, components, errors, &item, row);
}

pub(crate) fn delete(op: &mut Op<'_>, errors: &Errors, force: bool) {
    let line = match (force, op.info.soft_delete) {
        (true, _) => "Removes the item from the table, soft-deleted or not.".to_string(),
        (false, Some(column)) => format!(
            "Soft delete: sets `{}` to the current time. The item stays in the table; reads leave it out.",
            column.name
        ),
        (false, None) => "Removes the item from the table.".to_string(),
    };
    op.line(line);
    if !force {
        soft_deleted_is_missing(op);
    }
    op.respond("204", json!({ "description": "Deleted. No body." }));
    op.respond("400", errors.error("A path parameter is not accepted."));
    op.not_found(errors);
}

/// What update and patch share.
struct ItemForm<'a> {
    form: &'a Form,
    touch: Option<Column>,
    relations: &'a [Relation],
    list_required: bool,
}

fn item_write(op: &mut Op<'_>, components: &mut Components, errors: &Errors, item: &ItemForm<'_>, row: Value) {
    let mut notes = Vec::new();
    if let Some(column) = item.touch {
        op.line(format!("`{}` is set to the current time.", column.name));
        notes.push((column, format!("Set to the current time; {OVERWRITTEN}")));
    }
    references(op, &mut notes, item.relations);
    soft_deleted_is_missing(op);
    write(op, components, errors, item.form, item.list_required, notes);
    op.respond("200", json_body("The updated item.", row));
    op.not_found(errors);
}

/// `check_references`: a set foreign key must point at an existing row.
fn references(op: &mut Op<'_>, notes: &mut Vec<(Column, String)>, relations: &[Relation]) {
    for relation in relations {
        let (local, remote) = (relation.local, relation.remote);
        op.line(format!("`{}`, when set, must be an existing `{}` (400 otherwise).", local.name, remote.qualified()));
        notes.push((local, format!("When set, must be an existing `{}`.", remote.qualified())));
    }
}

fn soft_deleted_is_missing(op: &mut Op<'_>) {
    if op.info.soft_delete.is_some() {
        op.line("A soft-deleted item is not found (404).");
    }
}

/// The body and the responses every write has.
fn write(
    op: &mut Op<'_>,
    components: &mut Components,
    errors: &Errors,
    form: &Form,
    list_required: bool,
    notes: Vec<(Column, String)>,
) {
    let name = format!("{}.body", op.name);
    op.value["requestBody"] = body::request_body(components, &name, &Body { form, list_required, notes });
    op.respond("400", errors.invalid());
    op.respond("413", errors.error("The body (or one uploaded file) is too large."));
}
