//! Output shapes. A view hides columns and reshapes rows on the response only; hooks still see
//! the full row. Hidden columns are removed after every map, so a map cannot leak one.

use efesus::prelude::*;

use crate::schema::users;

/// What anyone may see of a user in a list: no email.
pub fn public_user() -> View {
    View::new(&users::TABLE).hide([users::EMAIL]).map(add_display_name).document_field("display_name", ColumnType::Text) // the map's field, for the OpenAPI document
}

/// `"Ada (36)"`, or just `"Ada"` without an age.
fn add_display_name(mut record: Record, _req: &Request) -> Result<Record, Halt> {
    let name = record.require_str(users::NAME)?.to_string();
    let display = match record.opt_i64(users::AGE)? {
        Some(age) => format!("{name} ({age})"),
        None => name,
    };
    record.set_extra("display_name", display);
    Ok(record)
}
