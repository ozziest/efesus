//! Reads tables and columns from a live database. Type mapping is strict: an unknown or unsafe
//! type is an error that names the column, never a guess.

mod foreign_keys;
mod postgres;
mod sqlite;
mod types;

use efesus::schema::ColumnType;

pub use foreign_keys::{ForeignKey, read_foreign_keys};
pub use types::{pg_type, sqlite_type};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnDef {
    pub name: String,
    pub ty: ColumnType,
    pub nullable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableDef {
    pub name: String,
    pub primary_key: String,
    pub columns: Vec<ColumnDef>,
}

/// The result of reading a database: usable tables plus problems (each names table and column).
#[derive(Debug, Default)]
pub struct Introspection {
    pub tables: Vec<TableDef>,
    pub problems: Vec<String>,
}

pub async fn read(url: &str, exclude: &[String]) -> Result<Introspection, String> {
    let mut result = if url.starts_with("sqlite:") {
        sqlite::read(url).await
    } else if url.starts_with("postgres://") || url.starts_with("postgresql://") {
        postgres::read(url).await
    } else {
        Err("the database URL must start with `sqlite:`, `postgres://` or `postgresql://`".to_string())
    }?;
    result.tables.retain(|t| !exclude.contains(&t.name));
    result.problems.retain(|p| {
        !exclude.iter().any(|name| p.starts_with(&format!("{name}:")) || p.starts_with(&format!("{name}.")))
    });
    result.tables.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(result)
}

/// Shared by both backends: one table's raw columns → `TableDef` or a problem.
pub(crate) fn assemble(
    table: &str,
    raw: Vec<(String, Result<ColumnType, String>, bool)>,
    primary_keys: &[String],
    out: &mut Introspection,
) {
    match primary_keys {
        [] => {
            out.problems
                .push(format!("{table}: skipped, it has no primary key (Efesus needs a single-column primary key)"));
            return;
        }
        [_] => {}
        _ => {
            out.problems.push(format!("{table}: skipped, composite primary keys are not supported yet"));
            return;
        }
    }
    let mut columns = Vec::new();
    let mut ok = true;
    for (name, ty, nullable) in raw {
        match ty {
            Ok(ty) => columns.push(ColumnDef { name, ty, nullable }),
            Err(why) => {
                out.problems.push(format!("{table}.{name}: {why}"));
                ok = false;
            }
        }
    }
    if ok {
        out.tables.push(TableDef { name: table.to_string(), primary_key: primary_keys[0].clone(), columns });
    }
}
