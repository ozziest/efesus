use super::{Endpoint, EndpointCommon};
use crate::context::{AfterInsert, BeforeInsert};
use crate::form::Form;
use crate::hooks::{Event, Hook, Slot};
use crate::rules::Rules;
use crate::schema::{Column, Relation};
use crate::view::View;

/// `POST /{path}` → `201` + the created row. Flow: `efesus::handlers::insert`.
pub struct Insert<S> {
    pub(crate) common: EndpointCommon<S, AfterInsert<S>>,
    pub(crate) form: Form,
    pub(crate) references: Vec<Relation>,
    pub(crate) timestamps: Option<(Column, Column)>,
    pub(crate) before_insert: Slot<BeforeInsert<S>>,
    pub(crate) after_insert: Slot<AfterInsert<S>>,
}

/// Starts an insert endpoint.
pub fn insert<S: Send + Sync + 'static>() -> Insert<S> {
    Insert {
        common: EndpointCommon::default(),
        form: Form::new(),
        references: Vec::new(),
        timestamps: None,
        before_insert: Slot::new("before_insert"),
        after_insert: Slot::new("after_insert"),
    }
}

impl<S: Send + Sync + 'static> Insert<S> {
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

    /// Validation rules (replaces).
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

    /// Sets both columns to the current time before `before_insert`.
    pub fn timestamps(mut self, created: Column, updated: Column) -> Self {
        self.timestamps = Some((created, updated));
        self
    }

    /// Awaited before the INSERT. `Err` stops the request.
    pub fn before_insert_hook(mut self, hook: impl Hook<BeforeInsert<S>>) -> Self {
        self.before_insert.push_hook(hook);
        self
    }

    /// Started before the INSERT, not awaited. Runs even if the request is rolled back later.
    pub fn before_insert_event(mut self, event: impl Event<BeforeInsert<S>>) -> Self {
        self.before_insert.push_event(event);
        self
    }

    /// Awaited after the INSERT (inside the transaction, if any). `Err` stops the request.
    pub fn after_insert_hook(mut self, hook: impl Hook<AfterInsert<S>>) -> Self {
        self.after_insert.push_hook(hook);
        self
    }

    /// Started after the INSERT, not awaited. Runs even if the request is rolled back later;
    /// use `after_commit_event` for mail, webhooks and other irreversible work.
    pub fn after_insert_event(mut self, event: impl Event<AfterInsert<S>>) -> Self {
        self.after_insert.push_event(event);
        self
    }
}

impl<S: Send + Sync + 'static> Endpoint for Insert<S> {
    type State = S;
    type Final = AfterInsert<S>;

    fn common_mut(&mut self) -> &mut EndpointCommon<S, AfterInsert<S>> {
        &mut self.common
    }
}
