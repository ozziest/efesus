//! Languages: `Version::languages(["en", "tr"], "en")`.
//!
//! - The request language is chosen from `Accept-Language` (the Axe API algorithm) and is
//!   `ctx.req.language()`; every JSON response gets `Content-Language`.
//! - Validation messages come in that language from Efesus's catalogs (`en`, `tr`, `de`).
//! - Efesus's own system errors (query errors, 404s) are not translated; data is never translated.

mod catalog;
mod message;
mod negotiate;

pub(crate) use catalog::supports;
pub use message::{Message, Messages};
pub use negotiate::{Languages, negotiate};
