//! `/api/v1/tags`: a plain table needs no more than the project's `crud` preset.

use crate::app::Resource;
use crate::schema::tags;
use crate::{forms, presets};

pub fn resource() -> Resource {
    presets::crud("tags", &tags::TABLE, forms::tag())
}
