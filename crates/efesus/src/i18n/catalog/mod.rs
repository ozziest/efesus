//! Message catalogs. Every key exists in every language (a test checks it).

mod de;
mod en;
mod tr;

/// The languages Efesus has messages for.
const LANGUAGES: [&str; 3] = ["en", "tr", "de"];

/// True when Efesus has a catalog for the base language of `tag` (`en-GB` → `en`).
pub(crate) fn supports(tag: &str) -> bool {
    LANGUAGES.contains(&base(tag).to_ascii_lowercase().as_str())
}

/// The template of `key` in the base language of `tag`, falling back to English.
pub(crate) fn template(tag: &str, key: &str) -> Option<&'static str> {
    let found = match base(tag).to_ascii_lowercase().as_str() {
        "tr" => tr::template(key),
        "de" => de::template(key),
        _ => None,
    };
    found.or_else(|| en::template(key))
}

fn base(tag: &str) -> &str {
    tag.split('-').next().unwrap_or(tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_is_in_every_language() {
        for key in en::KEYS {
            assert!(tr::template(key).is_some(), "tr is missing {key}");
            assert!(de::template(key).is_some(), "de is missing {key}");
        }
    }
}
