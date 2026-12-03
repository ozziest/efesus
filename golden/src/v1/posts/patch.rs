//! `PATCH /api/v1/posts/{id}`: the rules see the stored row with the sent fields on top.

use efesus::prelude::*;

use super::shared;
use crate::app::Patch;
use crate::forms;
use crate::schema::posts::UPDATED_AT;

pub fn endpoint() -> Patch {
    shared::write(patch()).form(forms::post_update()).touch(UPDATED_AT)
}
