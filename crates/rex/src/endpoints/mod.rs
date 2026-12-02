//! Endpoint builders. A builder only holds configuration (data); the flow lives in
//! `rex::handlers`. A method that makes no sense for an endpoint type does not exist on it, so
//! `paginate().before_insert_hook(..)` does not compile.
//!
//! The right shapes compile:
//!
//! ```
//! use rex::prelude::*;
//! type BeforeInsert = rex::BeforeInsert<()>;
//! type AfterInsert = rex::AfterInsert<()>;
//! async fn hook(ctx: BeforeInsert) -> HookResult<BeforeInsert> { Ok(ctx) }
//! async fn event(_ctx: AfterInsert) -> TaskResult { Ok(()) }
//! let _ = insert::<()>().before_insert_hook(hook).after_insert_event(event).after_commit_event(event);
//! ```
//!
//! A hook of another slot does not compile:
//!
//! ```compile_fail,E0631
//! use rex::prelude::*;
//! type AfterInsert = rex::AfterInsert<()>;
//! async fn wrong_slot(ctx: AfterInsert) -> HookResult<AfterInsert> { Ok(ctx) }
//! let _ = insert::<()>().before_insert_hook(wrong_slot);
//! ```
//!
//! An event (returns `TaskResult`) is not a hook:
//!
//! ```compile_fail,E0271
//! use rex::prelude::*;
//! type AfterInsert = rex::AfterInsert<()>;
//! async fn an_event(_ctx: AfterInsert) -> TaskResult { Ok(()) }
//! let _ = insert::<()>().after_insert_hook(an_event);
//! ```
//!
//! A slot of another endpoint type does not exist:
//!
//! ```compile_fail,E0599
//! use rex::prelude::*;
//! type BeforeInsert = rex::BeforeInsert<()>;
//! async fn hook(ctx: BeforeInsert) -> HookResult<BeforeInsert> { Ok(ctx) }
//! let _ = paginate::<()>().before_insert_hook(hook);
//! ```

mod common;
mod def;
mod delete;
mod force_delete;
mod insert;
mod list_all;
mod paginate;
mod patch;
mod show;
mod update;

pub use common::{Endpoint, EndpointCommon};
pub use def::EndpointDef;
pub use delete::{Delete, delete};
pub use force_delete::{ForceDelete, force_delete};
pub use insert::{Insert, insert};
pub use list_all::{ListAll, list_all};
pub use paginate::{Paginate, paginate};
pub use patch::{Patch, patch};
pub use show::{Show, show};
pub use update::{Update, update};
