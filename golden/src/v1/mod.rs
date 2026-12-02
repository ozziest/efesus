//! API version 1: `/api/v1/..`.

mod hooks;
mod posts;
mod user_posts;
mod users;

use crate::app::Version;

pub fn version() -> Version {
    Version::new("v1").resource(users::resource()).resource(posts::resource()).resource(user_posts::resource())
}
