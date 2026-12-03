//! `PUT /api/v1/users/{id}`.

use efesus::prelude::*;

use crate::app::Update;
use crate::forms;
use crate::schema::users::UPDATED_AT;

pub fn endpoint() -> Update {
    update().form(forms::user_update()).touch(UPDATED_AT)
}
