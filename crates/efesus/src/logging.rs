//! Optional logging shortcut. Efesus logs through `tracing`; install any subscriber you like, or:
//!
//! ```ignore
//! efesus::logging::init("info");          // or "efesus=debug" to see every handler step
//! ```
//!
//! | Level | Content |
//! |---|---|
//! | error | internal errors (with detail), failed events |
//! | warn | build warnings, dropped invalid headers |
//! | info | route list at startup |
//! | debug | every handler step (`efesus::step`) |
//! | trace | generated SQL (`efesus::sql`) |

/// Installs a formatting subscriber with an `EnvFilter` directive (`RUST_LOG` wins if set).
/// Calling it twice is harmless.
pub fn init(directive: &str) {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(directive));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();
}
