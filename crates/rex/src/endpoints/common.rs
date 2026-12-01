use crate::hooks::{CommitEvents, Detach, Event};

/// Settings every endpoint type has.
pub struct EndpointCommon<F> {
    pub(crate) transaction: bool,
    pub(crate) commit_events: CommitEvents<F>,
}

impl<F> Default for EndpointCommon<F> {
    fn default() -> Self {
        Self { transaction: false, commit_events: CommitEvents::default() }
    }
}

impl<F> EndpointCommon<F> {
    pub fn transaction(&self) -> bool {
        self.transaction
    }
}

/// Methods available on every endpoint type. This is what lets one preset work for all types:
///
/// ```ignore
/// pub fn transactional<E: Endpoint>(endpoint: E) -> E { endpoint.transaction() }
/// ```
pub trait Endpoint: Sized {
    /// The context `after_commit_event` receives (the endpoint's last context type).
    type Final: Detach;

    #[doc(hidden)]
    fn common_mut(&mut self) -> &mut EndpointCommon<Self::Final>;

    /// Runs the endpoint in one transaction: committed when the response status is < 400,
    /// rolled back otherwise (errors and panics included). Opened before the handler starts.
    fn transaction(mut self) -> Self {
        self.common_mut().transaction = true;
        self
    }

    /// Starts `event` after the response succeeded (< 400) and the transaction (if any) was
    /// committed. Never runs for a failed request. The place for mail, SMS, webhooks: anything
    /// that cannot be undone.
    fn after_commit_event(mut self, event: impl Event<Self::Final>) -> Self {
        self.common_mut().commit_events.push(event);
        self
    }
}
