//! `GET /api/v1/users/{id}`.

use efesus::prelude::*;

use crate::app::Show;

pub fn endpoint() -> Show {
    show()
}
