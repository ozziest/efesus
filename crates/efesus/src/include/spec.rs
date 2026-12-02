use crate::query::Order;
use crate::schema::{Column, Relation};
use crate::view::{Presenter, View};

/// A relation the client may ask for with `?with=<relation name>`. The view is required, so the
/// shape of related rows (hidden columns!) is always visible in review; `View::raw(&TABLE)`
/// says "as stored" explicitly.
///
/// ```ignore
/// show().include(
///     Include::new(POST_AUTHOR, views::public_user())
///         .fields([users::ID, users::NAME])          // ?with=author{name}
///         .include(Include::new(USER_ROLE, views::role())),
/// )
/// paginate().include(Include::new(POST_COMMENTS, views::comment()).order_by([desc(comments::ID)]))
/// ```
#[derive(Clone, Debug)]
pub struct Include {
    pub(crate) relation: Relation,
    pub(crate) view: View,
    pub(crate) fields: Option<Vec<Column>>,
    pub(crate) children: Vec<Include>,
    pub(crate) soft_delete: Option<Column>,
    pub(crate) order: Vec<(Column, Order)>,
    /// The include's view plus the version maps, set by `App::build()`.
    pub(crate) presenter: Presenter,
}

impl Include {
    pub fn new(relation: Relation, view: View) -> Self {
        Self {
            relation,
            view,
            fields: None,
            children: Vec::new(),
            soft_delete: None,
            order: Vec::new(),
            presenter: Presenter::default(),
        }
    }

    /// `?with=author{name}` may pick these columns of the related table (appends). Without it,
    /// related rows always come whole (minus the view's hidden columns).
    pub fn fields(mut self, columns: impl IntoIterator<Item = Column>) -> Self {
        let list = self.fields.get_or_insert_with(Vec::new);
        for column in columns {
            if !list.contains(&column) {
                list.push(column);
            }
        }
        self
    }

    /// A nested include: `?with=author{role}` (appends).
    pub fn include(mut self, child: Include) -> Self {
        self.children.push(child);
        self
    }

    /// The related table's soft delete column: deleted related rows never come.
    pub fn soft_delete(mut self, column: Column) -> Self {
        self.soft_delete = Some(column);
        self
    }

    /// The order of has_many rows (replaces). The related primary key is always added last.
    pub fn order_by(mut self, order: impl IntoIterator<Item = (Column, Order)>) -> Self {
        self.order = order.into_iter().collect();
        self
    }

    pub fn name(&self) -> &'static str {
        self.relation.name
    }

    /// `author (posts.user_id → users.id) {role (..)}`, for `--explain`.
    pub fn describe(&self) -> String {
        let mut text = format!("{} ({})", self.relation.name, self.relation.describe());
        if let Some(fields) = &self.fields {
            text.push_str(&format!(" fields: {}", fields.iter().map(|c| c.name).collect::<Vec<_>>().join(", ")));
        }
        let view = self.presenter.describe();
        if !view.is_empty() {
            text.push_str(&format!(" [{view}]"));
        }
        if !self.children.is_empty() {
            text.push_str(&format!(
                " {{{}}}",
                self.children.iter().map(Include::describe).collect::<Vec<_>>().join(", ")
            ));
        }
        text
    }
}
