/// Application settings. A plain struct; change fields with struct update syntax:
///
/// ```
/// let config = efesus::AppConfig { port: 8080, ..efesus::AppConfig::default() };
/// ```
#[derive(Debug, Clone)]
pub struct AppConfig {
    /// Prefix of every version path. `"api"` → `/api/v1/..`. May be empty.
    pub prefix: String,
    pub host: String,
    pub port: u16,
    /// Adds `x-powered-by: Efesus`.
    pub powered_by_header: bool,
    /// Maximum request body size in bytes (larger → 413).
    pub request_body_limit: usize,
    /// Development aid: adds an `x-efesus-steps` header (JSON array of the steps that ran).
    /// Keep it off in production.
    pub steps_header: bool,
    /// `multipart/form-data`: the most files one request may carry (more → 400).
    pub upload_max_files: usize,
    /// `multipart/form-data`: the largest single part (file or text) in bytes (larger → 413). The whole body is
    /// still capped by `request_body_limit`; raise that too for large uploads.
    pub upload_max_file_size: usize,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            prefix: "api".into(),
            host: "localhost".into(),
            port: 3000,
            powered_by_header: true,
            request_body_limit: 2 * 1024 * 1024,
            steps_header: false,
            upload_max_files: 10,
            upload_max_file_size: 10 * 1024 * 1024,
        }
    }
}
