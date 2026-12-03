//! The project's typed state and its type aliases. Written once; every hook signature then reads
//! `async fn f(ctx: BeforeInsert) -> HookResult<BeforeInsert>` with no generics.

use std::sync::Arc;
use std::time::Duration;

use efesus::rate_limit::RateLimit;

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

pub type App = efesus::App<AppState>;
pub type Version = efesus::Version<AppState>;
pub type Resource = efesus::Resource<AppState>;

// Endpoint builders (for preset return types).
pub type Insert = efesus::Insert<AppState>;
pub type Paginate = efesus::Paginate<AppState>;
pub type ListAll = efesus::ListAll<AppState>;
pub type Show = efesus::Show<AppState>;
pub type Update = efesus::Update<AppState>;
pub type Patch = efesus::Patch<AppState>;
pub type Delete = efesus::Delete<AppState>;
pub type ForceDelete = efesus::ForceDelete<AppState>;

// Middleware context, then hook contexts (one per slot).
pub type RequestCtx = efesus::RequestCtx<AppState>;
pub type BeforeInsert = efesus::BeforeInsert<AppState>;
pub type AfterInsert = efesus::AfterInsert<AppState>;
pub type ListQuery = efesus::ListQuery<AppState>;
pub type PageResult = efesus::PageResult<AppState>;
pub type AllResult = efesus::AllResult<AppState>;
pub type ShowQuery = efesus::ShowQuery<AppState>;
pub type ShowResult = efesus::ShowResult<AppState>;
pub type ItemQuery = efesus::ItemQuery<AppState>;
pub type FoundItem = efesus::FoundItem<AppState>;
pub type BeforeUpdate = efesus::BeforeUpdate<AppState>;
pub type AfterUpdate = efesus::AfterUpdate<AppState>;
pub type BeforeDelete = efesus::BeforeDelete<AppState>;
pub type AfterDelete = efesus::AfterDelete<AppState>;
