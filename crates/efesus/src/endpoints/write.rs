use super::Endpoint;
use crate::form::Form;
use crate::rules::Rules;
use crate::schema::{Column, Relation};

/// The parts of a write endpoint `WriteEndpoint` changes. Its fields are private to Efesus, so
/// only `Insert`, `Update` and `Patch` can implement the trait.
#[doc(hidden)]
pub struct WriteParts<'a> {
    pub(crate) form: &'a mut Form,
    pub(crate) references: &'a mut Vec<Relation>,
}

/// Methods the three write endpoints (`insert`, `update`, `patch`) share. This is what lets one
/// function configure all three:
///
/// ```
/// use efesus::prelude::*;
/// fn admin_write<E: WriteEndpoint>(endpoint: E) -> E {
///     endpoint.transaction().reject_unknown()
/// }
/// let _ = admin_write(insert::<()>());
/// let _ = admin_write(update::<()>());
/// let _ = admin_write(patch::<()>());
/// ```
///
/// A read endpoint is not a write endpoint:
///
/// ```compile_fail,E0277
/// use efesus::prelude::*;
/// fn admin_write<E: WriteEndpoint>(endpoint: E) -> E { endpoint.reject_unknown() }
/// let _ = admin_write(paginate::<()>());
/// ```
pub trait WriteEndpoint: Endpoint {
    #[doc(hidden)]
    fn write_parts(&mut self) -> WriteParts<'_>;

    /// Body keys the client may set (appends).
    fn fillable(mut self, columns: impl IntoIterator<Item = Column>) -> Self {
        let form = self.write_parts().form;
        *form = std::mem::take(form).fillable(columns);
        self
    }

    /// Validation rules (replaces). `insert` and `update` run them on the sent fields, `patch` on
    /// the stored row with the sent fields on top.
    fn validate(mut self, rules: Rules) -> Self {
        let form = self.write_parts().form;
        *form = std::mem::take(form).validate(rules);
        self
    }

    /// Unknown body keys are a 400 instead of being dropped (see `Form::reject_unknown`). Once
    /// set, it stays set: a later `.form(..)` does not turn it off.
    fn reject_unknown(mut self) -> Self {
        let form = self.write_parts().form;
        *form = std::mem::take(form).reject_unknown();
        self
    }

    /// Fillable + rules from a reusable `Form` (replaces both). `reject_unknown` stays on if
    /// either this endpoint or `form` has it, so the order of `.reject_unknown()` and `.form(..)`
    /// does not matter.
    fn form(mut self, form: Form) -> Self {
        let current = self.write_parts().form;
        let reject_unknown = current.reject_unknown || form.reject_unknown;
        *current = form;
        current.reject_unknown = reject_unknown;
        self
    }

    /// Checks that each `has_one` foreign key set in the form points at an existing row, after
    /// validation: `400 { "errors": { "user_id": ["Invalid value: user_id = 404"] } }`. Appends.
    fn check_references(mut self, relations: impl IntoIterator<Item = Relation>) -> Self {
        self.write_parts().references.extend(relations);
        self
    }
}
