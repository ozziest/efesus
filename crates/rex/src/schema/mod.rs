//! Generated schema types. `rex schema pull` writes `src/schema/*.rs` files that contain only
//! `const` values of these types. Nothing here reads the database at runtime.

mod column;
mod column_type;
mod table;

pub use column::Column;
pub use column_type::ColumnType;
pub use table::Table;
