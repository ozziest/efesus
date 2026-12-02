//! Query building blocks. All SQL identifiers come from generated schema consts; all values are
//! converted by column type and bound as parameters.

mod conditions;
mod filter;
mod filter_parse;
mod filters;
mod ops;
mod page;
mod rules;
mod select;
mod typed;
pub(crate) mod write;

pub use conditions::Conditions;
pub(crate) use conditions::{apply, apply_filter, describe_apply, parse};
pub use filter::{Connector, Filter, FilterCond, FilterField};
pub(crate) use filter_parse::{MAX_CONDITIONS, MAX_DEPTH, MAX_IN_VALUES, parse_filter};
pub use filters::Filters;
pub use ops::{Op, Ops};
pub(crate) use page::FIXED_PER_PAGE;
pub use page::{Page, PageRequest, PerPage};
pub(crate) use rules::FieldsRule;
pub use rules::{QueryRules, asc, desc};
pub use select::{Order, SelectQuery};
