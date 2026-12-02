use super::{Delete, ForceDelete, Insert, ListAll, Paginate, Patch, Show, Update};
use crate::context::{EndpointKind, RequestCtx};
use crate::hooks::Slot;
use crate::route::CustomRoute;

/// Any endpoint, as stored in a `Resource`.
pub enum EndpointDef<S> {
    Insert(Insert<S>),
    Paginate(Paginate<S>),
    ListAll(ListAll<S>),
    Show(Show<S>),
    Update(Update<S>),
    Patch(Patch<S>),
    Delete(Delete<S>),
    ForceDelete(ForceDelete<S>),
    /// `.add(route::get("/stats").handler(f))`
    Custom(CustomRoute<S>),
}

impl<S> EndpointDef<S> {
    pub fn kind(&self) -> EndpointKind {
        match self {
            EndpointDef::Insert(_) => EndpointKind::Insert,
            EndpointDef::Paginate(_) => EndpointKind::Paginate,
            EndpointDef::ListAll(_) => EndpointKind::ListAll,
            EndpointDef::Show(_) => EndpointKind::Show,
            EndpointDef::Update(_) => EndpointKind::Update,
            EndpointDef::Patch(_) => EndpointKind::Patch,
            EndpointDef::Delete(_) => EndpointKind::Delete,
            EndpointDef::ForceDelete(_) => EndpointKind::ForceDelete,
            EndpointDef::Custom(_) => EndpointKind::Custom,
        }
    }

    pub fn transaction(&self) -> bool {
        match self {
            EndpointDef::Insert(e) => e.common.transaction,
            EndpointDef::Paginate(e) => e.common.transaction,
            EndpointDef::ListAll(e) => e.common.transaction,
            EndpointDef::Show(e) => e.common.transaction,
            EndpointDef::Update(e) => e.common.transaction,
            EndpointDef::Patch(e) => e.common.transaction,
            EndpointDef::Delete(e) => e.common.transaction,
            EndpointDef::ForceDelete(e) => e.common.transaction,
            EndpointDef::Custom(r) => r.transaction,
        }
    }

    /// Gives the endpoint its resource's parents (called by `App::build()`).
    pub(crate) fn set_parents(&mut self, parents: &[crate::parents::Parent]) {
        let target = match self {
            EndpointDef::Insert(e) => &mut e.common.parents,
            EndpointDef::Paginate(e) => &mut e.common.parents,
            EndpointDef::ListAll(e) => &mut e.common.parents,
            EndpointDef::Show(e) => &mut e.common.parents,
            EndpointDef::Update(e) => &mut e.common.parents,
            EndpointDef::Patch(e) => &mut e.common.parents,
            EndpointDef::Delete(e) => &mut e.common.parents,
            EndpointDef::ForceDelete(e) => &mut e.common.parents,
            // A custom handler runs no built-in step, the parent check included.
            EndpointDef::Custom(_) => return,
        };
        *target = parents.to_vec();
    }

    /// True when the endpoint opened `?fields=`.
    pub(crate) fn opens_fields(&self) -> bool {
        self.query_rules().is_some_and(|r| r.fields != crate::query::FieldsRule::Closed)
    }

    /// The query rules of an endpoint that reads (paginate, list_all, show).
    pub(crate) fn query_rules(&self) -> Option<&crate::query::QueryRules> {
        match self {
            EndpointDef::Paginate(e) => Some(&e.query),
            EndpointDef::ListAll(e) => Some(&e.query),
            EndpointDef::Show(e) => Some(&e.query),
            _ => None,
        }
    }

    /// Mutable query rules (to resolve include presenters at build time).
    pub(crate) fn query_rules_mut(&mut self) -> Option<&mut crate::query::QueryRules> {
        match self {
            EndpointDef::Paginate(e) => Some(&mut e.query),
            EndpointDef::ListAll(e) => Some(&mut e.query),
            EndpointDef::Show(e) => Some(&mut e.query),
            _ => None,
        }
    }

    /// The resolved output step of an endpoint that returns rows.
    pub(crate) fn presenter(&self) -> Option<&crate::view::Presenter> {
        match self {
            EndpointDef::Insert(e) => Some(&e.common.presenter),
            EndpointDef::Paginate(e) => Some(&e.common.presenter),
            EndpointDef::ListAll(e) => Some(&e.common.presenter),
            EndpointDef::Show(e) => Some(&e.common.presenter),
            EndpointDef::Update(e) => Some(&e.common.presenter),
            EndpointDef::Patch(e) => Some(&e.common.presenter),
            EndpointDef::Delete(_) | EndpointDef::ForceDelete(_) | EndpointDef::Custom(_) => None,
        }
    }

    /// The parents of a nested resource, outermost first (empty on custom routes).
    pub(crate) fn parents(&self) -> &[crate::parents::Parent] {
        match self {
            EndpointDef::Insert(e) => &e.common.parents,
            EndpointDef::Paginate(e) => &e.common.parents,
            EndpointDef::ListAll(e) => &e.common.parents,
            EndpointDef::Show(e) => &e.common.parents,
            EndpointDef::Update(e) => &e.common.parents,
            EndpointDef::Patch(e) => &e.common.parents,
            EndpointDef::Delete(e) => &e.common.parents,
            EndpointDef::ForceDelete(e) => &e.common.parents,
            EndpointDef::Custom(_) => &[],
        }
    }

    /// True when a hook runs on the rows after Efesus built them (`after_query`, `after_insert`,
    /// `after_update`, `after_patch`): it may add or remove keys, so the document cannot promise
    /// every column.
    pub(crate) fn hooks_reshape_rows(&self) -> bool {
        match self {
            EndpointDef::Insert(e) => e.after_insert.has_hooks(),
            EndpointDef::Paginate(e) => e.after_query.has_hooks(),
            EndpointDef::ListAll(e) => e.after_query.has_hooks(),
            EndpointDef::Show(e) => e.after_query.has_hooks(),
            EndpointDef::Update(e) => e.after_update.has_hooks(),
            EndpointDef::Patch(e) => e.after_patch.has_hooks(),
            EndpointDef::Delete(_) | EndpointDef::ForceDelete(_) | EndpointDef::Custom(_) => false,
        }
    }

    /// `.view(..)` of an endpoint that returns rows.
    pub(crate) fn view(&self) -> Option<&crate::view::View> {
        match self {
            EndpointDef::Insert(e) => e.common.view.as_ref(),
            EndpointDef::Paginate(e) => e.common.view.as_ref(),
            EndpointDef::ListAll(e) => e.common.view.as_ref(),
            EndpointDef::Show(e) => e.common.view.as_ref(),
            EndpointDef::Update(e) => e.common.view.as_ref(),
            EndpointDef::Patch(e) => e.common.view.as_ref(),
            EndpointDef::Delete(_) | EndpointDef::ForceDelete(_) | EndpointDef::Custom(_) => None,
        }
    }

    /// Sets the resolved output step (called by `App::build()`). No-op on endpoints without rows.
    pub(crate) fn set_presenter(&mut self, presenter: crate::view::Presenter) {
        match self {
            EndpointDef::Insert(e) => e.common.presenter = presenter,
            EndpointDef::Paginate(e) => e.common.presenter = presenter,
            EndpointDef::ListAll(e) => e.common.presenter = presenter,
            EndpointDef::Show(e) => e.common.presenter = presenter,
            EndpointDef::Update(e) => e.common.presenter = presenter,
            EndpointDef::Patch(e) => e.common.presenter = presenter,
            EndpointDef::Delete(_) | EndpointDef::ForceDelete(_) | EndpointDef::Custom(_) => {}
        }
    }

    /// The endpoint's own middlewares (the resource's run before these).
    pub fn middleware(&self) -> &Slot<RequestCtx<S>> {
        match self {
            EndpointDef::Insert(e) => &e.common.middleware,
            EndpointDef::Paginate(e) => &e.common.middleware,
            EndpointDef::ListAll(e) => &e.common.middleware,
            EndpointDef::Show(e) => &e.common.middleware,
            EndpointDef::Update(e) => &e.common.middleware,
            EndpointDef::Patch(e) => &e.common.middleware,
            EndpointDef::Delete(e) => &e.common.middleware,
            EndpointDef::ForceDelete(e) => &e.common.middleware,
            EndpointDef::Custom(r) => &r.middleware,
        }
    }
}

impl<S> From<Insert<S>> for EndpointDef<S> {
    fn from(e: Insert<S>) -> Self {
        EndpointDef::Insert(e)
    }
}

impl<S> From<Paginate<S>> for EndpointDef<S> {
    fn from(e: Paginate<S>) -> Self {
        EndpointDef::Paginate(e)
    }
}

impl<S> From<ListAll<S>> for EndpointDef<S> {
    fn from(e: ListAll<S>) -> Self {
        EndpointDef::ListAll(e)
    }
}

impl<S> From<Show<S>> for EndpointDef<S> {
    fn from(e: Show<S>) -> Self {
        EndpointDef::Show(e)
    }
}

impl<S> From<Update<S>> for EndpointDef<S> {
    fn from(e: Update<S>) -> Self {
        EndpointDef::Update(e)
    }
}

impl<S> From<Patch<S>> for EndpointDef<S> {
    fn from(e: Patch<S>) -> Self {
        EndpointDef::Patch(e)
    }
}

impl<S> From<Delete<S>> for EndpointDef<S> {
    fn from(e: Delete<S>) -> Self {
        EndpointDef::Delete(e)
    }
}

impl<S> From<ForceDelete<S>> for EndpointDef<S> {
    fn from(e: ForceDelete<S>) -> Self {
        EndpointDef::ForceDelete(e)
    }
}

impl<S> From<CustomRoute<S>> for EndpointDef<S> {
    fn from(route: CustomRoute<S>) -> Self {
        EndpointDef::Custom(route)
    }
}
