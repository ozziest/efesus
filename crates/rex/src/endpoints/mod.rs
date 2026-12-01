//! Endpoint builders. A builder only holds configuration (data); the flow lives in
//! `rex::handlers`. A method that makes no sense for an endpoint type does not exist on it, so
//! `paginate().before_insert_hook(..)` does not compile.

mod common;
mod def;
mod delete;
mod insert;
mod paginate;
mod show;
mod update;

pub use common::{Endpoint, EndpointCommon};
pub use def::EndpointDef;
pub use delete::{Delete, delete};
pub use insert::{Insert, insert};
pub use paginate::{Paginate, paginate};
pub use show::{Show, show};
pub use update::{Update, update};
