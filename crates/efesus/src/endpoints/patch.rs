use super::{Endpoint, EndpointCommon};
use crate::context::{AfterUpdate, BeforeUpdate, FoundItem, ItemQuery};
use crate::form::Form;
use crate::hooks::{Event, Hook, Slot};
use crate::rules::Rules;
use crate::schema::{Column, Relation};
use crate::view::View;

/// `PATCH /{path}/{id}` → `200` + the updated row. Flow: `efesus::handlers::patch`.
///
/// Like `update`, but the rules run on the current row merged with the sent fields, so a
/// `required` field does not have to be sent again. Only the sent fillable fields are written.
pub struct Patch<S> {
    pub(crate) common: EndpointCommon<S, AfterUpdate<S>>,
    pub(crate) form: Form,
    pub(crate) references: Vec<Relation>,
    pub(crate) touch: Option<Column>,
    pub(crate) before_query: Slot<ItemQuery<S>>,
    pub(crate) after_query: Slot<FoundItem<S>>,
    pub(crate) before_patch: Slot<BeforeUpdate<S>>,
    pub(crate) after_patch: Slot<AfterUpdate<S>>,
}

/// Starts a patch endpoint.
pub fn patch<S: Send + Sync + 'static>() -> Patch<S> {
    Patch {
        common: EndpointCommon::default(),
        form: Form::new(),
        references: Vec::new(),
        touch: None,
        before_query: Slot::new("before_query"),
        after_query: Slot::new("after_query"),
        before_patch: Slot::new("before_patch"),
        after_patch: Slot::new("after_patch"),
    }
}

impl<S: Send + Sync + 'static> Patch<S> {
    /// The output shape of the returned rows (replaces; overrides `Resource::view`). Hooks still
    /// see the raw row.
    pub fn view(mut self, view: View) -> Self {
        self.common.view = Some(view);
        self
    }

    /// Body keys the client may set (appends).
    pub fn fillable(mut self, columns: impl IntoIterator<Item = Column>) -> Self {
        self.form = self.form.fillable(columns);
        self
    }

    /// Validation rules (replaces). They run on the current row merged with the sent fields.
    pub fn validate(mut self, rules: Rules) -> Self {
        self.form = self.form.validate(rules);
        self
    }

    /// Unknown body keys are a 400 instead of being dropped (see `Form::reject_unknown`).
    pub fn reject_unknown(mut self) -> Self {
        self.form = self.form.reject_unknown();
        self
    }

    /// Fillable + rules from a reusable `Form` (replaces both).
    pub fn form(mut self, form: Form) -> Self {
        self.form = form;
        self
    }

    /// Checks that each `has_one` foreign key set in the form points at an existing row, after
    /// validation: `400 { "errors": { "user_id": ["Invalid value: user_id = 404"] } }`. Appends.
    pub fn check_references(mut self, relations: impl IntoIterator<Item = Relation>) -> Self {
        self.references.extend(relations);
        self
    }

    /// Sets the column to the current time before `before_patch`.
    pub fn touch(mut self, column: Column) -> Self {
        self.touch = Some(column);
        self
    }

    /// Awaited before the item is looked up; can narrow `ctx.query`.
    pub fn before_query_hook(mut self, hook: impl Hook<ItemQuery<S>>) -> Self {
        self.before_query.push_hook(hook);
        self
    }

    pub fn before_query_event(mut self, event: impl Event<ItemQuery<S>>) -> Self {
        self.before_query.push_event(event);
        self
    }

    /// Awaited after the item was found, before the form is read.
    pub fn after_query_hook(mut self, hook: impl Hook<FoundItem<S>>) -> Self {
        self.after_query.push_hook(hook);
        self
    }

    pub fn after_query_event(mut self, event: impl Event<FoundItem<S>>) -> Self {
        self.after_query.push_event(event);
        self
    }

    /// Awaited before the UPDATE. `ctx.form` holds only the sent fields. `Err` stops the request.
    pub fn before_patch_hook(mut self, hook: impl Hook<BeforeUpdate<S>>) -> Self {
        self.before_patch.push_hook(hook);
        self
    }

    pub fn before_patch_event(mut self, event: impl Event<BeforeUpdate<S>>) -> Self {
        self.before_patch.push_event(event);
        self
    }

    /// Awaited after the UPDATE (inside the transaction, if any).
    pub fn after_patch_hook(mut self, hook: impl Hook<AfterUpdate<S>>) -> Self {
        self.after_patch.push_hook(hook);
        self
    }

    /// Runs even if the request is rolled back later; use `after_commit_event` for irreversible work.
    pub fn after_patch_event(mut self, event: impl Event<AfterUpdate<S>>) -> Self {
        self.after_patch.push_event(event);
        self
    }
}

impl<S: Send + Sync + 'static> Endpoint for Patch<S> {
    type State = S;
    type Final = AfterUpdate<S>;

    fn common_mut(&mut self) -> &mut EndpointCommon<S, AfterUpdate<S>> {
        &mut self.common
    }
}
