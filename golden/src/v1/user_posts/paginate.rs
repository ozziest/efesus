//! `GET /api/v1/users/{user_id}/posts`: the user's published posts.

use efesus::prelude::*;

use crate::app::Paginate;
use crate::v1::hooks;

pub fn endpoint() -> Paginate {
    paginate().before_query_hook(hooks::posts::only_published)
}
