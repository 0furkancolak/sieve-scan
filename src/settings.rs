use std::io;
use std::path::Path;

use crate::content::{self, Content, DEFAULT_MAX_BYTES};
use crate::date::Date;
use crate::error::ScanError;
use crate::glob::Glob;
use crate::rules::{self, Rule};
use crate::severity::Severity;

#[cfg(test)]
mod tests;

pub const FILE_NAME: &str = ".sieve-scan-allow";
const INLINE_MARKER: &[u8] = b"sieve-scan:allow";
const INLINE_UNTIL: &str = "until=";
const EXPECTED: &str = "expected `path`, `rule`, `severity`, `define` or `include` and its value, see --help";
const MAX_CUSTOM_RULES: usize = 100;
const MAX_ID_LENGTH: usize = 64;

/// What the project allows, and the rules it adds.
#[derive(Default)]
pub struct Settings {
    allowed_paths: Vec<Glob>,
    allowed_rules: Vec<RuleName>,
    severities: Vec<(RuleName, Severity)>,
    custom_rules: Vec<Rule>,
    /// Directories whose own settings file also counts, relative to this one.
    included: Vec<Included>,
}

struct Included {
    directory: String,
    line: usize,
    settings: Settings,
}

/// Remembers the line, because names are checked after the whole file is read.
struct RuleName {
    id: String,
    line: usize,
}

impl Settings {
    /// A missing file means default settings.
    pub fn load(directory: &Path) -> Result<Self, ScanError> {
        Self::load_with(|name| match content::read_file(&directory.join(name), DEFAULT_MAX_BYTES) {
            Ok(content) => Ok(Some(content)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(ScanError::io(format!("read {name}"), error)),
        })
    }

    /// `read` returns the content of a file, or `None` if there is no such file.
    pub fn load_with(
        mut read: impl FnMut(&str) -> Result<Option<Content>, ScanError>,
    ) -> Result<Self, ScanError> {
        let Some(content) = read(FILE_NAME)? else {
            return Ok(Self::default());
        };
        let mut settings = Self::parse_file(FILE_NAME, content)?;
        for included in &mut settings.included {
            let name = format!("{}/{FILE_NAME}", included.directory);
            let missing = || ScanError::settings(FILE_NAME, included.line, format!("{name} does not exist"));
            let content = read(&name)?.ok_or_else(missing)?;
            included.settings = Self::parse_file(&name, content)?;
            included.settings.check_included(&name)?;
        }
        settings.check_rule_names()?;
        Ok(settings)
    }

    fn parse_file(name: &str, content: Content) -> Result<Self, ScanError> {
        match content {
            Content::Text(bytes) => Self::parse_lines(name, &bytes),
            Content::Binary => Err(ScanError::settings_file(name, "not a text file")),
            Content::TooLarge => Err(ScanError::settings_file(name, "too large")),
        }
    }

    #[cfg(test)]
    pub fn parse(bytes: &[u8]) -> Result<Self, ScanError> {
        Self::load_with(|name| Ok((name == FILE_NAME).then(|| Content::Text(bytes.to_vec()))))
    }

    fn parse_lines(name: &str, bytes: &[u8]) -> Result<Self, ScanError> {
        let text =
            std::str::from_utf8(bytes).map_err(|_| ScanError::settings_file(name, "not valid UTF-8"))?;
        let mut settings = Self::default();
        for (index, line) in text.lines().enumerate() {
            let line_number = index + 1;
            settings
                .add_line(line.trim(), line_number)
                .map_err(|reason| ScanError::settings(name, line_number, reason))?;
        }
        Ok(settings)
    }

    fn add_line(&mut self, line: &str, line_number: usize) -> Result<(), String> {
        if line.is_empty() || line.starts_with('#') {
            return Ok(());
        }
        let (keyword, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        match (keyword, rest.trim_start()) {
            ("path", pattern) if !pattern.is_empty() => self.allow_path(pattern),
            ("rule", id) if !id.is_empty() => {
                self.allowed_rules.push(RuleName { id: id.to_owned(), line: line_number });
                Ok(())
            }
            ("include", directory) => self.include(directory, line_number),
            ("severity", change) => self.change_severity(change, line_number),
            ("define", definition) => self.define_rule(definition),
            _ => Err(EXPECTED.to_owned()),
        }
    }

    fn allow_path(&mut self, pattern: &str) -> Result<(), String> {
        if pattern.starts_with('/') || pattern.starts_with("./") {
            return Err("paths are relative to the scan root, without a leading / or ./".to_owned());
        }
        let glob = Glob::new(pattern).map_err(|error| format!("invalid pattern: {error}"))?;
        self.allowed_paths.push(glob);
        Ok(())
    }

    /// Named one by one on purpose. If every settings file below the root counted, the
    /// code of a third party in the project could hide its own findings.
    fn include(&mut self, directory: &str, line: usize) -> Result<(), String> {
        let directory = directory.trim_end_matches('/');
        let is_plain = |part: &str| !matches!(part, "" | "." | "..");
        if !directory.split('/').all(is_plain) {
            return Err("expected `include <directory>`, relative and without . or ..".to_owned());
        }
        self.included.push(Included { directory: directory.to_owned(), line, settings: Self::default() });
        Ok(())
    }

    /// Settings of a subdirectory only affect that directory.
    fn check_included(&self, name: &str) -> Result<(), ScanError> {
        let has_more =
            !self.custom_rules.is_empty() || !self.severities.is_empty() || !self.included.is_empty();
        if has_more {
            return Err(ScanError::settings_file(
                name,
                "an included file can only have `path` and `rule` lines",
            ));
        }
        Ok(())
    }

    fn change_severity(&mut self, change: &str, line: usize) -> Result<(), String> {
        let (id, severity) = change
            .split_once(char::is_whitespace)
            .and_then(|(id, name)| Some((id, Severity::parse(name.trim_start())?)))
            .ok_or_else(|| "expected `severity <id> <low, medium, high or critical>`".to_owned())?;
        self.severities.push((RuleName { id: id.to_owned(), line }, severity));
        Ok(())
    }

    fn define_rule(&mut self, definition: &str) -> Result<(), String> {
        let (id, pattern) = definition
            .split_once(char::is_whitespace)
            .ok_or_else(|| "expected `define <id> <regular expression>`".to_owned())?;
        if !is_valid_id(id) {
            return Err(format!("rule names use lower case letters, digits and `-`: {id:?}"));
        }
        if rules::is_reserved(id) || self.custom_rules.iter().any(|rule| rule.id == id) {
            return Err(format!("the rule {id:?} already exists"));
        }
        if self.custom_rules.len() == MAX_CUSTOM_RULES {
            return Err(format!("more than {MAX_CUSTOM_RULES} rules"));
        }
        self.custom_rules.push(Rule::custom(id, pattern.trim_start())?);
        Ok(())
    }

    /// Runs last, because a rule can be named above the line that defines it.
    fn check_rule_names(&self) -> Result<(), ScanError> {
        let named = self.allowed_rules.iter().chain(self.severities.iter().map(|(rule, _)| rule));
        self.check_known(FILE_NAME, named)?;
        self.included.iter().try_for_each(|included| {
            let name = format!("{}/{FILE_NAME}", included.directory);
            self.check_known(&name, included.settings.allowed_rules.iter())
        })
    }

    fn check_known<'a>(
        &self,
        file: &str,
        mut named: impl Iterator<Item = &'a RuleName>,
    ) -> Result<(), ScanError> {
        named.find(|rule| !self.is_known_rule(&rule.id)).map_or(Ok(()), |rule| {
            let reason = format!("unknown rule {:?}, known: {}", rule.id, self.known_rules().join(", "));
            Err(ScanError::settings(file, rule.line, reason))
        })
    }

    fn is_known_rule(&self, id: &str) -> bool {
        self.known_rules().contains(&id)
    }

    fn known_rules(&self) -> Vec<&str> {
        let mut known: Vec<&str> = rules::ids().collect();
        known.extend(self.custom_rules.iter().map(|rule| rule.id.as_str()));
        known
    }

    pub fn take_custom_rules(&mut self) -> Vec<Rule> {
        std::mem::take(&mut self.custom_rules)
    }

    pub fn custom_rules(&self) -> &[Rule] {
        &self.custom_rules
    }

    pub fn allows_file(&self, path: &str) -> bool {
        self.allowed_paths.iter().any(|glob| glob.matches_file(path))
            || self.included_for(path).any(|(settings, rest)| settings.allows_file(rest))
    }

    pub fn allows_directory(&self, path: &str) -> bool {
        self.allowed_paths.iter().any(|glob| glob.covers_directory(path))
            || self.included_for(path).any(|(settings, rest)| settings.allows_directory(rest))
    }

    pub fn allows_rule(&self, id: &str, path: &str) -> bool {
        self.allowed_rules.iter().any(|allowed| allowed.id == id)
            || self.included_for(path).any(|(settings, rest)| settings.allows_rule(id, rest))
    }

    /// Included settings that cover the path, with the path as they see it.
    fn included_for<'a>(&'a self, path: &'a str) -> impl Iterator<Item = (&'a Self, &'a str)> {
        self.included.iter().filter_map(move |included| {
            let rest = path.strip_prefix(included.directory.as_str())?.strip_prefix('/')?;
            Some((&included.settings, rest))
        })
    }

    /// The last line about a rule wins.
    pub fn severity_of(&self, id: &str) -> Option<Severity> {
        self.severities.iter().rev().find(|(rule, _)| rule.id == id).map(|(_, severity)| *severity)
    }
}

fn is_valid_id(id: &str) -> bool {
    id.len() <= MAX_ID_LENGTH
        && id.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

/// `sieve-scan:allow`, optionally followed by a last day as in `until=2027-01-31`.
pub fn has_inline_marker(line: &[u8], today: Date) -> bool {
    let Some(start) = line.windows(INLINE_MARKER.len()).position(|window| window == INLINE_MARKER) else {
        return false;
    };
    let rest = String::from_utf8_lossy(&line[start + INLINE_MARKER.len()..]);
    let Some(date) = rest.trim_start().strip_prefix(INLINE_UNTIL) else {
        return true;
    };
    // A date that cannot be read must not allow the line forever.
    date.split_whitespace().next().and_then(Date::parse).is_some_and(|until| today <= until)
}
