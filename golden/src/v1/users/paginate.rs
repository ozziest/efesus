//! `GET /api/v1/users`: lists do not show emails.

use crate::app::Paginate;
use crate::{presets, views};

pub fn endpoint() -> Paginate {
    presets::standard_list().view(views::public_user())
}
