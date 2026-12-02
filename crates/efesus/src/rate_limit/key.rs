use std::sync::Arc;

use crate::http::Request;

type KeyFn = dyn Fn(&Request) -> Option<String> + Send + Sync;

/// Whose requests a limit counts together.
#[derive(Clone)]
pub enum KeyBy {
    /// The TCP peer address (default). In-process tests have none: they share one bucket.
    Ip,
    /// The first address in `X-Forwarded-For`. Only behind a proxy that sets it: a client can
    /// write anything into this header.
    ForwardedFor,
    /// The value of a header, e.g. `KeyBy::Header("x-api-key")`. A request without it shares
    /// one bucket with the others that lack it.
    Header(&'static str),
    /// Your own key: `KeyBy::custom(|req| req.extension::<AuthUser>().map(|u| u.id.to_string()))`.
    Custom(Arc<KeyFn>),
}

impl KeyBy {
    pub fn custom(f: impl Fn(&Request) -> Option<String> + Send + Sync + 'static) -> Self {
        KeyBy::Custom(Arc::new(f))
    }

    /// The bucket of `req`; `"-"` when the request has no key.
    pub(crate) fn of(&self, req: &Request) -> String {
        let key = match self {
            KeyBy::Ip => req.client_ip().map(|ip| ip.to_string()),
            KeyBy::ForwardedFor => {
                req.header("x-forwarded-for").and_then(|v| v.split(',').next()).map(|v| v.trim().to_string())
            }
            KeyBy::Header(name) => req.header(name).map(str::to_string),
            KeyBy::Custom(f) => f(req),
        };
        key.filter(|k| !k.is_empty()).unwrap_or_else(|| "-".to_string())
    }
}

impl std::fmt::Debug for KeyBy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            KeyBy::Ip => f.write_str("ip"),
            KeyBy::ForwardedFor => f.write_str("x-forwarded-for"),
            KeyBy::Header(name) => write!(f, "header {name}"),
            KeyBy::Custom(_) => f.write_str("custom"),
        }
    }
}
