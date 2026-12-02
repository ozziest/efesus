//! Validation rules. Rules are values (functions), not strings, so typos do not compile.
//!
//! ```ignore
//! Rules::new()
//!     .field(EMAIL, [required(), email(), max(255)])
//!     .field(NAME, [required(), min(3), max(50)])
//! ```
//!
//! Every field and every rule runs; the client gets all errors at once:
//! `400 { "errors": { "email": ["The email field is required."] } }`.
//! Except `required`, rules skip a missing or `null` value.

mod builtin;
pub(crate) mod doc;
mod more;
mod rule;
mod set;

pub use builtin::{between, boolean, custom, email, in_list, integer, max, min, numeric, required, string};
pub use more::{alpha, alpha_dash, alpha_num, date, different, not_in, nullable, regex, same, url, uuid};
pub use rule::Rule;
pub use set::Rules;
