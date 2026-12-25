use regex::Regex;

#[cfg(test)]
mod tests;

/// A path pattern relative to the scan root.
///
/// `*` and `?` stay inside one path segment, `**` crosses segments and a
/// trailing `/` covers everything below that directory.
pub struct Glob {
    regex: Regex,
    covers_subtree: bool,
}

impl Glob {
    pub fn new(pattern: &str) -> Result<Self, regex::Error> {
        let pattern = match pattern.strip_suffix('/') {
            Some(directory) => format!("{directory}/**"),
            None => pattern.to_owned(),
        };
        Ok(Self { regex: Regex::new(&to_regex(&pattern))?, covers_subtree: pattern.ends_with("**") })
    }

    pub fn matches_file(&self, path: &str) -> bool {
        self.regex.is_match(path)
    }

    /// True only if every file below the directory matches, so it can be skipped.
    pub fn covers_directory(&self, path: &str) -> bool {
        self.covers_subtree && self.regex.is_match(&format!("{path}/"))
    }
}

fn to_regex(pattern: &str) -> String {
    let mut regex = String::from(r"(?s)\A");
    let mut rest = pattern;
    while let Some(next) = rest.chars().next() {
        let (token, translated) = if rest.starts_with("**/") {
            ("**/", "(?:.*/)?".to_owned())
        } else if rest.starts_with("**") {
            ("**", ".*".to_owned())
        } else {
            let token = &rest[..next.len_utf8()];
            (token, translate_character(token))
        };
        regex.push_str(&translated);
        rest = &rest[token.len()..];
    }
    regex.push_str(r"\z");
    regex
}

fn translate_character(token: &str) -> String {
    match token {
        "*" => "[^/]*".to_owned(),
        "?" => "[^/]".to_owned(),
        literal => regex::escape(literal),
    }
}
