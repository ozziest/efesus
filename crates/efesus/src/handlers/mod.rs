//! Built-in endpoint flows. Each endpoint type is one plain async function that reads top to
//! bottom; there is no phase list. The canonical way to learn what an endpoint does is to read
//! its function here.
//!
//! Next to each handler, `describe_*` lists the same steps for `efesus routes --explain`. Efesus's
//! test suite checks that the recorded steps of a real request equal `describe_*`.

mod delete;
mod force_delete;
mod insert;
mod item_delete;
mod item_write;
mod list_all;
mod paginate;
mod patch;
mod shared;
mod show;
mod update;

pub use delete::{delete, describe_delete};
pub use force_delete::{describe_force_delete, force_delete};
pub use insert::{describe_insert, insert};
pub use list_all::{describe_list_all, list_all};
pub use paginate::{describe_paginate, paginate};
pub use patch::{describe_patch, patch};
pub use shared::{Outcome, Step};
pub(crate) use shared::{parse_param, slot_steps};
pub use show::{describe_show, show};
pub use update::{describe_update, update};
