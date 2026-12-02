use super::catalog;

/// A client-facing message: a catalog key and its values, rendered in the request language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    key: &'static str,
    params: Vec<(&'static str, String)>,
    /// Text that is not in the catalog (a custom rule's message), used as is.
    text: Option<String>,
}

impl Message {
    pub(crate) fn new(key: &'static str) -> Self {
        Self { key, params: Vec::new(), text: None }
    }

    /// A message outside the catalog, shown as written in every language.
    pub fn text(text: impl Into<String>) -> Self {
        Self { key: "", params: Vec::new(), text: Some(text.into()) }
    }

    pub(crate) fn with(mut self, name: &'static str, value: impl ToString) -> Self {
        self.params.push((name, value.to_string()));
        self
    }

    /// The catalog key (`"required"`, `"min.chars"`, `"type.integer"` ...); `""` for plain text.
    pub fn key(&self) -> &'static str {
        self.key
    }

    /// In `language` (a tag like `tr` or `en-GB`), falling back to English.
    pub fn render(&self, language: &str) -> String {
        if let Some(text) = &self.text {
            return text.clone();
        }
        let template = catalog::template(language, self.key).unwrap_or(self.key);
        fill(template, &self.params)
    }

    /// `render` with a project-provided template instead of the catalog's.
    pub(crate) fn render_with(&self, template: &str) -> String {
        fill(template, &self.params)
    }

    pub fn english(&self) -> String {
        self.render("en")
    }
}

/// Replaces `{name}` with its value in one pass over the template: a value that contains
/// `{..}` is never read as a placeholder.
fn fill(template: &str, params: &[(&'static str, String)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('}') {
            Some(end) => {
                let name = &after[..end];
                match params.iter().find(|(n, _)| *n == name) {
                    Some((_, value)) => out.push_str(value),
                    None => out.push_str(&rest[start..start + end + 2]),
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// A project's own wording of one rule's message, per language:
/// `Rules::new().message(EMAIL, "email", Messages::new().en("Use a real address.").tr("Gerçek bir adres girin."))`.
/// The same `{field}`, `{n}` ... placeholders as the catalog work.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Messages {
    pub(crate) by_language: Vec<(String, String)>,
}

impl Messages {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn en(self, text: impl Into<String>) -> Self {
        self.language("en", text)
    }

    pub fn tr(self, text: impl Into<String>) -> Self {
        self.language("tr", text)
    }

    pub fn de(self, text: impl Into<String>) -> Self {
        self.language("de", text)
    }

    /// Any language tag (`"en-GB"`); an exact tag wins over its base language.
    pub fn language(mut self, tag: impl Into<String>, text: impl Into<String>) -> Self {
        self.by_language.push((tag.into(), text.into()));
        self
    }

    /// The text for `language`: exact tag, then base language, then English.
    pub(crate) fn for_language(&self, language: &str) -> Option<&str> {
        let base = language.split('-').next().unwrap_or(language);
        let find =
            |tag: &str| self.by_language.iter().find(|(t, _)| t.eq_ignore_ascii_case(tag)).map(|(_, m)| m.as_str());
        find(language).or_else(|| find(base)).or_else(|| find("en"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_once_and_keeps_unknown_placeholders() {
        let params = vec![("field", "{n}".to_string()), ("n", "3".to_string())];
        assert_eq!(fill("The {field} must be at least {n} {unit}.", &params), "The {n} must be at least 3 {unit}.");
        assert_eq!(fill("open {", &params), "open {");
    }

    #[test]
    fn renders_in_the_language_with_fallback() {
        let m = Message::new("required").with("field", "email");
        assert_eq!(m.render("en"), "The email field is required.");
        assert_eq!(m.render("tr-TR"), "email alanı zorunludur.");
        assert_eq!(m.render("fr"), "The email field is required.", "unknown language → English");
    }
}
