use crate::rules::Rules;
use crate::schema::Column;

/// `fillable` + `validate` as one reusable value:
///
/// ```ignore
/// pub fn user_form() -> Form {
///     Form::new().fillable([EMAIL, NAME]).validate(rules::user())
/// }
/// .add(insert().form(user_form()))
/// .add(update().form(user_form()))
/// ```
#[derive(Clone, Debug, Default)]
pub struct Form {
    pub(crate) fillable: Vec<Column>,
    pub(crate) rules: Option<Rules>,
}

impl Form {
    pub fn new() -> Self {
        Self::default()
    }

    /// The body keys the client may set. Other keys are dropped. Calls append.
    pub fn fillable(mut self, columns: impl IntoIterator<Item = Column>) -> Self {
        for column in columns {
            if !self.fillable.contains(&column) {
                self.fillable.push(column);
            }
        }
        self
    }

    /// Validation rules (replaces earlier rules). Every rule column must be fillable
    /// (`REX-E011` otherwise).
    pub fn validate(mut self, rules: Rules) -> Self {
        self.rules = Some(rules);
        self
    }

    pub fn fillable_columns(&self) -> &[Column] {
        &self.fillable
    }

    pub fn rules(&self) -> Option<&Rules> {
        self.rules.as_ref()
    }
}
