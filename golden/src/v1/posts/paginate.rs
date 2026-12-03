//! `GET /api/v1/posts`: published posts, newest first.

use efesus::prelude::*;

use super::shared;
use crate::app::Paginate;
use crate::presets;
use crate::relations::POST_AUTHOR;
use crate::schema::posts::{self, CREATED_AT};
use crate::schema::users;
use crate::v1::hooks;

pub fn endpoint() -> Paginate {
    presets::standard_list()
        .per_page(PerPage { default: 20, min: 1, max: 50 }) // overrides the preset
        .fields([posts::ID, posts::TITLE, posts::USER_ID, CREATED_AT])
        .sort_by([CREATED_AT, posts::TITLE])
        .default_sort([desc(CREATED_AT)]) // newest first
        .filter(filters())
        .include(shared::author())
        .before_query_hook(hooks::posts::only_published)
}

/// `?q=`: by title, by author id, or by the author's name (`{"author.name":"Ada"}`).
fn filters() -> Filters {
    Filters::new().column(posts::TITLE, Ops::TEXT).column(posts::USER_ID, Ops::EQUALITY).related(
        POST_AUTHOR,
        users::NAME,
        [Op::Eq],
    )
}
