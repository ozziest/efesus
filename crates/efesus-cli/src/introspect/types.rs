use efesus::schema::ColumnType;

/// SQLite declared type → `ColumnType`. SQLite accepts any type name; Efesus accepts the common
/// ones and refuses the rest so nothing is silently misread.
pub fn sqlite_type(declared: &str) -> Result<ColumnType, String> {
    let upper = declared.trim().to_ascii_uppercase();
    let (base, args) = match upper.split_once('(') {
        Some((base, rest)) => (base.trim().to_string(), Some(rest.trim_end_matches(')').trim().to_string())),
        None => (upper.clone(), None),
    };
    Ok(match base.as_str() {
        "INTEGER" | "BIGINT" | "INT8" => ColumnType::BigInt,
        "INT" | "INT4" | "SMALLINT" | "INT2" | "TINYINT" | "MEDIUMINT" => ColumnType::Integer,
        "REAL" | "DOUBLE" | "DOUBLE PRECISION" | "FLOAT" => ColumnType::Real,
        "BOOLEAN" | "BOOL" => ColumnType::Boolean,
        "TEXT" | "CLOB" => ColumnType::Text,
        "VARCHAR" | "CHARACTER VARYING" | "NVARCHAR" | "VARYING CHARACTER" => {
            match args.as_deref().map(str::parse::<u32>) {
                Some(Ok(n)) => ColumnType::Varchar(n),
                Some(Err(_)) => return Err(format!("cannot read the length of `{declared}`")),
                None => ColumnType::Text,
            }
        }
        "TIMESTAMP" | "TIMESTAMPTZ" | "DATETIME" => ColumnType::Timestamp,
        "UUID" => ColumnType::Uuid,
        "JSON" | "JSONB" => ColumnType::Json,
        "BLOB" => ColumnType::Blob,
        "NUMERIC" | "DECIMAL" => {
            return Err(format!(
                "`{declared}` is not supported on SQLite: its NUMERIC affinity silently turns '12.50' into 12.5. \
                 Declare it as TEXT (exact, read as text) or REAL (approximate)"
            ));
        }
        "" => return Err("has no declared type. Declare one (e.g. TEXT, INTEGER)".to_string()),
        _ => return Err(format!("unsupported SQLite type `{declared}`")),
    })
}

/// Postgres `udt_name` (+ `character_maximum_length`) → `ColumnType`.
pub fn pg_type(udt: &str, max_length: Option<i32>) -> Result<ColumnType, String> {
    Ok(match udt {
        "int2" | "int4" => ColumnType::Integer,
        "int8" => ColumnType::BigInt,
        "float4" | "float8" => ColumnType::Real,
        "bool" => ColumnType::Boolean,
        "text" => ColumnType::Text,
        "varchar" | "bpchar" => match max_length {
            Some(n) => ColumnType::Varchar(u32::try_from(n).map_err(|_| format!("invalid length {n}"))?),
            None if udt == "varchar" => ColumnType::Text,
            None => return Err("char without a length is not supported".to_string()),
        },
        "timestamptz" => ColumnType::Timestamp,
        "timestamp" => {
            return Err(
                "`timestamp without time zone` is not supported: it has no zone, so its meaning depends on the \
                        server. Use TIMESTAMPTZ"
                    .to_string(),
            );
        }
        "uuid" => ColumnType::Uuid,
        "numeric" => ColumnType::Numeric,
        "json" | "jsonb" => ColumnType::Json,
        "bytea" => ColumnType::Blob,
        other => return Err(format!("unsupported Postgres type `{other}`")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_types() {
        assert_eq!(sqlite_type("INTEGER"), Ok(ColumnType::BigInt));
        assert_eq!(sqlite_type("int"), Ok(ColumnType::Integer));
        assert_eq!(sqlite_type("VARCHAR(50)"), Ok(ColumnType::Varchar(50)));
        assert_eq!(sqlite_type("varchar ( 20 )"), Ok(ColumnType::Varchar(20)));
        assert_eq!(sqlite_type("TIMESTAMP"), Ok(ColumnType::Timestamp));
        assert!(sqlite_type("NUMERIC(10,2)").is_err());
        assert!(sqlite_type("").is_err());
        assert!(sqlite_type("GEOMETRY").is_err());
    }

    #[test]
    fn pg_types() {
        assert_eq!(pg_type("int4", None), Ok(ColumnType::Integer));
        assert_eq!(pg_type("varchar", Some(255)), Ok(ColumnType::Varchar(255)));
        assert_eq!(pg_type("varchar", None), Ok(ColumnType::Text));
        assert_eq!(pg_type("numeric", None), Ok(ColumnType::Numeric));
        assert!(pg_type("timestamp", None).is_err());
        assert!(pg_type("point", None).is_err());
    }
}
