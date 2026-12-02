//! API version 1: `/api/v1/..`.

mod hooks;
mod posts;
mod tags;
mod user_posts;
mod users;

use crate::app::Version;

// docs:start version
pub fn version() -> Version {
    Version::new("v1")
        .languages(["en", "tr"], "en") // Accept-Language: tr → Turkish validation messages
        .resource(users::resource())
        .resource(posts::resource())
        .resource(user_posts::resource())
        .resource(tags::resource())
}
// docs:end version
