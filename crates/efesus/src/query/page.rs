use serde_json::{Value, json};

use crate::error::{ApiError, Halt};
use crate::http::Request;
use crate::record::Record;

/// Allowed `per_page` range of a paginate endpoint: `.per_page(PerPage { default: 10, min: 1, max: 100 })`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PerPage {
    pub default: u64,
    pub min: u64,
    pub max: u64,
}

/// Without `.per_page(..)`: 10 per page and the client may not choose.
pub(crate) const FIXED_PER_PAGE: u64 = 10;

/// The page the client asked for, after the rules were applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageRequest {
    pub page: u64,
    pub per_page: u64,
}

impl PageRequest {
    /// Reads `page` and `per_page`.
    ///
    /// - `page`: not a number or < 1 → 1.
    /// - `per_page` with `rules == None` → 400 (the feature is not enabled on this endpoint).
    /// - `per_page` outside the range → 400.
    pub fn parse(req: &Request, rules: Option<PerPage>) -> Result<Self, Halt> {
        let page = req.query_param("page").and_then(|p| p.parse::<u64>().ok()).filter(|p| *p >= 1).unwrap_or(1);
        let per_page = match (req.query_param("per_page"), rules) {
            (None, Some(rules)) => rules.default,
            (None, None) => FIXED_PER_PAGE,
            (Some(_), None) => {
                return Err(ApiError::bad_request(
                    "The `per_page` parameter is not enabled on this endpoint. fix (server): add `.per_page(PerPage { .. })`",
                )
                .into());
            }
            (Some(raw), Some(rules)) => match raw.parse::<u64>() {
                Ok(n) if (rules.min..=rules.max).contains(&n) => n,
                _ => {
                    return Err(ApiError::bad_request(format!(
                        "Unacceptable 'per_page' value! Current value is '{raw}'. It should be between {}-{}",
                        rules.min, rules.max
                    ))
                    .into());
                }
            },
        };
        Ok(Self { page, per_page })
    }

    /// Rows to skip. Checked: an absurd page number is a 400, not an overflow.
    pub fn offset(&self) -> Result<u64, Halt> {
        (self.page - 1)
            .checked_mul(self.per_page)
            .ok_or_else(|| ApiError::bad_request(format!("Unacceptable 'page' value: {}", self.page)).into())
    }
}

/// One page of results: `{ data, pagination: { total, lastPage, perPage, currentPage, from, to } }`.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub data: Vec<Record>,
    pub total: u64,
    pub per_page: u64,
    pub current_page: u64,
    pub offset: u64,
}

impl Page {
    pub fn last_page(&self) -> u64 {
        if self.per_page == 0 { 0 } else { self.total.div_ceil(self.per_page) }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "data": self.data.iter().map(Record::to_json).collect::<Vec<_>>(),
            "pagination": {
                "total": self.total,
                "lastPage": self.last_page(),
                "perPage": self.per_page,
                "currentPage": self.current_page,
                "from": self.offset,
                "to": self.offset.saturating_add(u64::try_from(self.data.len()).unwrap_or(u64::MAX)),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(q: &str, rules: Option<PerPage>) -> Result<PageRequest, String> {
        PageRequest::parse(&Request::test().with_query(q), rules).map_err(|e| e.to_string())
    }

    const RULES: PerPage = PerPage { default: 20, min: 1, max: 50 };

    #[test]
    fn defaults_and_ranges() {
        assert_eq!(parse("", None), Ok(PageRequest { page: 1, per_page: 10 }));
        assert_eq!(parse("page=0", Some(RULES)), Ok(PageRequest { page: 1, per_page: 20 }));
        assert_eq!(parse("page=abc&per_page=50", Some(RULES)), Ok(PageRequest { page: 1, per_page: 50 }));
        assert!(parse("per_page=5", None).is_err_and(|e| e.contains("not enabled")));
        assert!(parse("per_page=500", Some(RULES)).is_err_and(|e| e.contains("between 1-50")));
    }

    #[test]
    fn offset_overflow_is_an_error() {
        let req = PageRequest { page: u64::MAX, per_page: 10 };
        assert!(req.offset().is_err());
        assert_eq!(PageRequest { page: 3, per_page: 10 }.offset().ok(), Some(20));
    }
}
