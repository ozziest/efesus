use std::collections::HashMap;

use axum::http::{Extensions, HeaderMap, Method};
use serde_json::Value;

/// An incoming request, already parsed. Hooks read it through `ctx.req`.
#[derive(Debug, Clone)]
pub struct Request {
    method: Method,
    path: String,
    params: HashMap<String, String>,
    query_raw: String,
    query: Vec<(String, String)>,
    headers: HeaderMap,
    body: Value,
    extensions: Extensions,
}

impl Request {
    pub fn new(method: Method, path: impl Into<String>) -> Self {
        Self {
            method,
            path: path.into(),
            params: HashMap::new(),
            query_raw: String::new(),
            query: Vec::new(),
            headers: HeaderMap::new(),
            body: Value::Null,
            extensions: Extensions::new(),
        }
    }

    /// An empty `GET /` request, for unit tests of hooks.
    pub fn test() -> Self {
        Self::new(Method::GET, "/")
    }

    pub fn with_params(mut self, params: HashMap<String, String>) -> Self {
        self.params = params;
        self
    }

    pub fn with_query(mut self, raw: impl Into<String>) -> Self {
        self.query_raw = raw.into();
        self.query = parse_query(&self.query_raw);
        self
    }

    pub fn with_headers(mut self, headers: HeaderMap) -> Self {
        self.headers = headers;
        self
    }

    pub fn with_body(mut self, body: Value) -> Self {
        self.body = body;
        self
    }

    pub fn method(&self) -> &Method {
        &self.method
    }

    /// The request path, e.g. `/api/v1/users/7`.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// A path parameter, e.g. `param("id")` for `/users/{id}`.
    pub fn param(&self, name: &str) -> Option<&str> {
        self.params.get(name).map(String::as_str)
    }

    /// The raw query string without `?`.
    pub fn query_raw(&self) -> &str {
        &self.query_raw
    }

    /// The first value of a query parameter.
    pub fn query_param(&self, name: &str) -> Option<&str> {
        self.query.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }

    /// All query parameter names, in order.
    pub fn query_names(&self) -> impl Iterator<Item = &str> {
        self.query.iter().map(|(k, _)| k.as_str())
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|v| v.to_str().ok())
    }

    /// The token of an `Authorization: Bearer <token>` header.
    pub fn bearer_token(&self) -> Option<&str> {
        self.header("authorization")?.strip_prefix("Bearer ").map(str::trim)
    }

    /// The parsed JSON body (`Value::Null` when there is no body).
    pub fn body(&self) -> &Value {
        &self.body
    }

    /// Stores a typed value for later steps of this request (a middleware sets, a hook reads).
    /// One value per type: inserting the same type again replaces it. Use your own small types
    /// (`struct AuthUser { id: i64 }`), not `String` or `i64`, so values cannot collide.
    pub fn insert_extension<T: Clone + Send + Sync + 'static>(&mut self, value: T) {
        self.extensions.insert(value);
    }

    /// The value a middleware stored with `insert_extension`. `None` when no middleware on this
    /// route stored one: handle it (e.g. `ok_or_else(|| ApiError::unauthorized(..))?`).
    pub fn extension<T: Send + Sync + 'static>(&self) -> Option<&T> {
        self.extensions.get::<T>()
    }
}

fn parse_query(raw: &str) -> Vec<(String, String)> {
    form_urlencoded_pairs(raw)
}

/// Minimal `application/x-www-form-urlencoded` decoding for query strings.
fn form_urlencoded_pairs(raw: &str) -> Vec<(String, String)> {
    raw.split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            (decode(k), decode(v))
        })
        .collect()
}

fn decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => match (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                (Some(h), Some(l)) => {
                    out.push(h * 16 + l);
                    i += 2;
                }
                _ => out.push(b'%'),
            },
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_query() {
        let r = Request::test().with_query("page=2&name=a+b&x=%41%zz&flag");
        assert_eq!(r.query_param("page"), Some("2"));
        assert_eq!(r.query_param("name"), Some("a b"));
        assert_eq!(r.query_param("x"), Some("A%zz"));
        assert_eq!(r.query_param("flag"), Some(""));
        assert_eq!(r.query_param("nope"), None);
    }

    #[test]
    fn extensions_are_typed() {
        #[derive(Clone, Debug, PartialEq)]
        struct AuthUser(i64);
        let mut r = Request::test();
        assert_eq!(r.extension::<AuthUser>(), None);
        r.insert_extension(AuthUser(7));
        assert_eq!(r.clone().extension::<AuthUser>(), Some(&AuthUser(7)));
    }

    #[test]
    fn decodes_trailing_percent() {
        assert_eq!(decode("a%"), "a%");
        assert_eq!(decode("a%4"), "a%4");
    }
}
