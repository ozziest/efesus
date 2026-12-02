//! The project's typed state and its type aliases. Written once; every hook signature then reads
//! `async fn f(ctx: BeforeInsert) -> HookResult<BeforeInsert>` with no generics.

use std::sync::Arc;
use std::time::Duration;

use rex::rate_limit::RateLimit;

use crate::mailer::Mailer;

/// Services shared by every request: `ctx.state.mailer`. A missing field is a compile error.
pub struct AppState {
    pub mailer: Arc<Mailer>,
    /// The bearer token `middlewares::require_admin` accepts (env `ADMIN_TOKEN`).
    pub admin_token: String,
    /// Sign-ups per client IP (`middlewares::limit_signups`). One value: its counters are shared.
    pub signup_limit: RateLimit,
}

impl AppState {
    pub fn new(mailer: Arc<Mailer>, admin_token: String) -> Self {
        Self { mailer, admin_token, signup_limit: RateLimit::new("signup", 20, Duration::from_secs(60)) }
    }
}

pub type App = rex::App<AppState>;
pub type Version = rex::Version<AppState>;
pub type Resource = rex::Resource<AppState>;

// Endpoint builders (for preset return types).
pub type Insert = rex::Insert<AppState>;
pub type Paginate = rex::Paginate<AppState>;
pub type ListAll = rex::ListAll<AppState>;
pub type Show = rex::Show<AppState>;
pub type Update = rex::Update<AppState>;
pub type Patch = rex::Patch<AppState>;
pub type Delete = rex::Delete<AppState>;

// Middleware context, then hook contexts (one per slot).
pub type RequestCtx = rex::RequestCtx<AppState>;
pub type BeforeInsert = rex::BeforeInsert<AppState>;
pub type AfterInsert = rex::AfterInsert<AppState>;
pub type ListQuery = rex::ListQuery<AppState>;
pub type PageResult = rex::PageResult<AppState>;
pub type AllResult = rex::AllResult<AppState>;
pub type ShowQuery = rex::ShowQuery<AppState>;
pub type ShowResult = rex::ShowResult<AppState>;
pub type ItemQuery = rex::ItemQuery<AppState>;
pub type FoundItem = rex::FoundItem<AppState>;
pub type BeforeUpdate = rex::BeforeUpdate<AppState>;
pub type AfterUpdate = rex::AfterUpdate<AppState>;
pub type BeforeDelete = rex::BeforeDelete<AppState>;
pub type AfterDelete = rex::AfterDelete<AppState>;
