//! `PUT /api/v1/posts/{id}`.

use efesus::prelude::*;

use super::shared;
use crate::app::Update;
use crate::forms;
use crate::schema::posts::UPDATED_AT;

pub fn endpoint() -> Update {
    shared::write(update()).form(forms::post_update()).touch(UPDATED_AT)
}
