//! Context types: one per hook slot. Each carries the common fields
//! (`req`, `db`, `state`, `endpoint`) plus what its slot guarantees, so there is no
//! "is this field filled here?" question.
//!
//! | Endpoint | Slot | Context | Extra fields |
//! |---|---|---|---|
//! | insert | before_insert | `BeforeInsert` | `form` |
//! | insert | after_insert | `AfterInsert` | `form`, `item` |
//! | paginate | before_query | `ListQuery` | `query`, `page` |
//! | paginate | after_query | `PageResult` | `result` |
//! | show | before_query | `ShowQuery` | `query` |
//! | show | after_query | `ShowResult` | `item` |
//! | update, delete | before_query | `ItemQuery` | `query` |
//! | update, delete | after_query | `FoundItem` | `query`, `item` |
//! | update | before_update | `BeforeUpdate` | `item`, `form` |
//! | update | after_update | `AfterUpdate` | `item`, `form` |
//! | delete | before_delete | `BeforeDelete` | `item` |
//! | delete | after_delete | `AfterDelete` | `item` |
//!
//! `after_commit_event` receives the endpoint's last context: `AfterInsert`, `PageResult`,
//! `ShowResult`, `AfterUpdate` or `AfterDelete`.

mod delete;
mod endpoint_info;
mod insert;
mod item;
mod list;
mod request;
mod show;
mod update;

pub use delete::{AfterDelete, BeforeDelete};
pub use endpoint_info::{EndpointInfo, EndpointKind};
pub use insert::{AfterInsert, BeforeInsert};
pub use item::{FoundItem, ItemQuery};
pub use list::{ListQuery, PageResult};
pub use request::RequestCtx;
pub use show::{ShowQuery, ShowResult};
pub use update::{AfterUpdate, BeforeUpdate};
