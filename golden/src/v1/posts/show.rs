//! `GET /api/v1/posts/{id}`: a draft is a 404.

use efesus::prelude::*;

use super::shared;
use crate::app::Show;
use crate::v1::hooks;

pub fn endpoint() -> Show {
    show().include(shared::author()).before_query_hook(hooks::posts::only_published_item)
}
