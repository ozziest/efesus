//! `POST /api/v1/posts`.

use efesus::prelude::*;

use super::shared;
use crate::app::Insert;
use crate::forms;
use crate::relations::POST_AUTHOR;
use crate::schema::posts::{CREATED_AT, UPDATED_AT};

pub fn endpoint() -> Insert {
    shared::write(insert())
        .form(forms::new_post())
        .check_references([POST_AUTHOR]) // the author must exist
        .timestamps(CREATED_AT, UPDATED_AT)
}
