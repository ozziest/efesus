//! # Efesus
//!
//! An explicit REST API framework on top of your database schema. Nothing runs unless a line of
//! your code asks for it: no folder scanning, no name derivation, no runtime reflection and no
//! macros in your code.
//!
//! - Schema: `efesus schema pull` writes `src/schema/*.rs` (`Table`, `Column` consts).
//! - A `Resource` publishes a table; `.add(insert())`, `.add(paginate())` ... add routes.
//! - Each endpoint type is one plain async function in [`handlers`]; read it to know exactly
//!   what happens. `cargo run -- efesus routes --explain "<METHOD> <path>"` prints the same steps.
//! - Business logic lives in hooks: `async fn(ctx: BeforeInsert) -> HookResult<BeforeInsert>`.
//!
//! The LLM-oriented guide is `LLM.md` at the repository root.
#![forbid(unsafe_code)]

pub mod app;
pub mod context;
pub mod db;
pub mod docs_ui;
pub mod documentation;
pub mod endpoints;
pub mod env;
pub mod error;
pub mod form;
pub mod handlers;
pub mod hooks;
pub mod http;
pub mod i18n;
pub mod include;
pub mod logging;
pub(crate) mod openapi;
pub mod parents;
pub mod prelude;
pub mod query;
pub mod rate_limit;
pub mod record;
pub mod route;
pub mod rules;
pub mod schema;
pub mod testing;
pub mod trace;
pub mod value;
pub mod view;

pub use app::{App, AppConfig, BuiltApp, Resource, Version};
pub use context::{
    AfterDelete, AfterInsert, AfterUpdate, AllResult, BeforeDelete, BeforeInsert, BeforeUpdate, EndpointInfo,
    EndpointKind, FoundItem, ItemQuery, ListQuery, PageResult, RequestCtx, ResourceCtx, ShowQuery, ShowResult,
};
pub use db::{Database, Db};
pub use endpoints::{Delete, Endpoint, ForceDelete, Insert, ListAll, Paginate, Patch, Show, Update, WriteEndpoint};
pub use error::{ApiError, BuildError, BuildErrors, Error, Halt, HookResult, TaskResult};

/// Re-exported so projects do not need their own `serde_json` dependency for `json!`.
pub use serde_json;
