//! What several endpoints of `/posts` share. Plain functions: read the body to see what they set.

use efesus::prelude::*;

use crate::relations::POST_AUTHOR;
use crate::views;

// docs:start posts_shared_write
/// Every write endpoint of posts (insert, update, patch): one transaction, and an unknown body key
/// is a 400. `WriteEndpoint` is what lets one function take all three.
pub fn write<E: WriteEndpoint>(endpoint: E) -> E {
    endpoint.transaction().reject_unknown()
}
// docs:end posts_shared_write

/// `?with=author` on list and show: the author through the public view (no email).
pub fn author() -> Include {
    Include::new(POST_AUTHOR, views::public_user())
}
