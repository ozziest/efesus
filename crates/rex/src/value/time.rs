use chrono::{DateTime, DurationRound, SecondsFormat, TimeDelta, Utc};

/// The current time in UTC, truncated to microseconds (the precision both Postgres and the
/// SQLite text format keep), so both backends store and return exactly the same value.
pub fn now() -> DateTime<Utc> {
    let now = Utc::now();
    now.duration_trunc(TimeDelta::microseconds(1)).unwrap_or(now)
}

/// Fixed-width UTC form: `2026-01-02T03:04:05.000000Z`. Used for JSON output on every backend
/// and for SQLite storage (fixed width keeps text comparison equal to time comparison).
pub fn format_timestamp(at: &DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Micros, true)
}

/// Parses RFC 3339 (any offset) into UTC.
pub fn parse_timestamp(text: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(text).ok().map(|at| at.with_timezone(&Utc))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_width_utc() {
        let at = parse_timestamp("2026-01-02T03:04:05+03:00").unwrap_or_default();
        assert_eq!(format_timestamp(&at), "2026-01-02T00:04:05.000000Z");
        assert_eq!(format_timestamp(&now()).len(), 27);
    }
}
