//! `PATCH /api/v1/users/{id}`: the rules see the stored row with the sent fields on top.

use efesus::prelude::*;

use crate::app::Patch;
use crate::forms;
use crate::schema::users::UPDATED_AT;

pub fn endpoint() -> Patch {
    patch().form(forms::user_update()).touch(UPDATED_AT)
}
