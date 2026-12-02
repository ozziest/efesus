//! `/api/v1/posts`.

use rex::prelude::*;

use super::hooks;
use crate::app::Resource;
use crate::relations::POST_AUTHOR;
use crate::schema::posts::{self, CREATED_AT, DELETED_AT, UPDATED_AT};
use crate::schema::users;
use crate::{forms, middlewares, presets, views};

pub fn resource() -> Resource {
    Resource::new("posts", &posts::TABLE)
        .soft_delete(DELETED_AT) // DELETE keeps the row; reads skip it
        .add(
            insert()
                .form(forms::new_post())
                .check_references([POST_AUTHOR]) // the author must exist
                .timestamps(CREATED_AT, UPDATED_AT),
        )
        .add(
            presets::standard_list()
                .per_page(PerPage { default: 20, min: 1, max: 50 }) // overrides the preset
                .fields([posts::ID, posts::TITLE, posts::USER_ID, CREATED_AT])
                .sort_by([CREATED_AT, posts::TITLE])
                .default_sort([desc(CREATED_AT)]) // newest first
                .filter(
                    Filters::new().column(posts::TITLE, Ops::TEXT).column(posts::USER_ID, Ops::EQUALITY).related(
                        POST_AUTHOR,
                        users::NAME,
                        [Op::Eq],
                    ), // ?q={"author.name":"Ada"}
                )
                .before_query_hook(hooks::posts::only_published),
        )
        .add(
            show()
                .include(Include::new(POST_AUTHOR, views::public_user())) // ?with=author (no email)
                .before_query_hook(hooks::posts::only_published_item),
        )
        .add(update().form(forms::post_update()).touch(UPDATED_AT))
        .add(delete().middleware(middlewares::require_admin))
        .add(force_delete().middleware(middlewares::require_admin)) // DELETE /posts/{id}/force
}
