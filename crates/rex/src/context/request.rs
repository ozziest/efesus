use std::sync::Arc;

use super::EndpointInfo;
use crate::db::Db;
use crate::hooks::Detach;
use crate::http::Request;

/// The context every route starts with: only the common fields.
pub struct RequestCtx<S> {
    pub req: Request,
    pub db: Db,
    pub state: Arc<S>,
    pub endpoint: EndpointInfo,
}

impl<S: Send + Sync + 'static> Detach for RequestCtx<S> {
    fn detach(&self) -> Self {
        Self { req: self.req.clone(), db: self.db.detached(), state: Arc::clone(&self.state), endpoint: self.endpoint }
    }
}
