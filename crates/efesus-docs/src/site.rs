//! `website/site.toml`: settings that are not page content.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::BuildError;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SiteConfig {
    /// The product name, shown in the header and page titles.
    pub title: String,
    /// One sentence for search engines and link previews.
    pub description: String,
    /// The repository URL. Empty hides the GitHub link.
    #[serde(default)]
    pub github: String,
    /// Header links, in order.
    #[serde(default)]
    pub nav: Vec<NavLink>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NavLink {
    pub label: String,
    /// A content file (`01-getting-started/01-introduction.md`) or a site path (`/LLM.md`).
    pub href: String,
}

impl SiteConfig {
    pub fn load(path: &Path, shown_as: &Path) -> Result<Self, BuildError> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| BuildError::new(shown_as, format!("cannot read the site settings: {e}")))?;
        toml::from_str(&text).map_err(|e| BuildError::new(shown_as, format!("invalid site settings: {e}")))
    }
}
