//! `POST /api/v1/users/{user_id}/posts`: the URL sets `user_id`.

use efesus::prelude::*;

use crate::app::Insert;
use crate::forms;
use crate::schema::posts::{CREATED_AT, UPDATED_AT};

pub fn endpoint() -> Insert {
    insert().form(forms::user_post()).timestamps(CREATED_AT, UPDATED_AT)
}
