//! `use efesus::prelude::*;` brings what resource, hook and main files need.
//!
//! Context types (`BeforeInsert`, ...) are deliberately **not** here: projects alias them once
//! with their `AppState` (`pub type BeforeInsert = efesus::BeforeInsert<AppState>;`) and import the
//! aliases, so there is no name clash.

pub use crate::app::{App, AppConfig, Resource, Version};
pub use crate::db::{Database, Db};
pub use crate::documentation::{DocumentedMiddleware, RouteDocument, SecurityScheme, Shape};
pub use crate::endpoints::{
    Endpoint, WriteEndpoint, delete, force_delete, insert, list_all, paginate, patch, show, update,
};
pub use crate::error::{ApiError, Halt, HookResult, TaskResult};
pub use crate::form::Form;
pub use crate::http::{Request, Response, StatusCode, UploadedFile};
pub use crate::i18n::Messages;
pub use crate::include::Include;
pub use crate::parents::Parent;
pub use crate::query::{Filters, Op, Ops, Order, PerPage, SelectQuery, asc, desc};
pub use crate::record::Record;
pub use crate::route;
pub use crate::rules::Rules;
pub use crate::schema::{Column, ColumnType, Table};
pub use crate::view::View;
pub use serde_json::{Value, json};
