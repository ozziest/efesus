//! Related rows in the response: `.include(Include::new(POST_AUTHOR, views::public_user()))`
//! opens `?with=author`.
//!
//! Loading: after the main rows, one `WHERE key IN (..)` query per requested relation (no N+1),
//! then the children, then the include's view; the result goes under the relation's name: an
//! object or `null` for has_one, an array for has_many.

mod load;
mod parse;
mod spec;

pub(crate) use load::load;
pub use parse::WithRequest;
pub(crate) use parse::parse_with;
pub use spec::Include;
