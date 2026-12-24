use crate::content::{self, Content};
use crate::error::ScanError;
use crate::glob::Glob;
use crate::rules;
use std::io;
use std::path::Path;

#[cfg(test)]
mod tests;

pub const FILE_NAME: &str = ".secret-scan-allow";
const INLINE_MARKER: &[u8] = b"secret-scan:allow";

#[derive(Default)]
pub struct Allowlist {
    paths: Vec<Glob>,
    rules: Vec<String>,
}

impl Allowlist {
    /// A missing file is an empty allowlist.
    pub fn load(root: &Path) -> Result<Self, ScanError> {
        match content::read_file(&root.join(FILE_NAME)) {
            Ok(content) => Self::from_content(content),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(ScanError::io(format!("read {FILE_NAME}"), error)),
        }
    }

    pub fn from_content(content: Content) -> Result<Self, ScanError> {
        match content {
            Content::Text(bytes) => Self::parse(&bytes),
            Content::Binary => Err(ScanError::AllowlistFile("not a text file".to_owned())),
            Content::TooLarge => Err(ScanError::AllowlistFile("too large".to_owned())),
        }
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, ScanError> {
        let text =
            std::str::from_utf8(bytes).map_err(|_| ScanError::AllowlistFile("not valid UTF-8".to_owned()))?;
        let mut allowlist = Self::default();
        for (index, line) in text.lines().enumerate() {
            allowlist
                .add_line(line.trim())
                .map_err(|reason| ScanError::Allowlist { line: index + 1, reason })?;
        }
        Ok(allowlist)
    }

    fn add_line(&mut self, line: &str) -> Result<(), String> {
        if line.is_empty() || line.starts_with('#') {
            return Ok(());
        }
        match line.split_once(char::is_whitespace) {
            Some(("path", pattern)) => self.add_path(pattern.trim_start()),
            Some(("rule", id)) => self.add_rule(id.trim_start()),
            _ => Err("expected `path <pattern>` or `rule <id>`".to_owned()),
        }
    }

    fn add_path(&mut self, pattern: &str) -> Result<(), String> {
        if pattern.starts_with('/') || pattern.starts_with("./") {
            return Err("paths are relative to the scan root, without a leading / or ./".to_owned());
        }
        let glob = Glob::new(pattern).map_err(|error| format!("invalid pattern: {error}"))?;
        self.paths.push(glob);
        Ok(())
    }

    fn add_rule(&mut self, id: &str) -> Result<(), String> {
        if !rules::ids().any(|known| known == id) {
            let known: Vec<&str> = rules::ids().collect();
            return Err(format!("unknown rule {id:?}, known: {}", known.join(", ")));
        }
        self.rules.push(id.to_owned());
        Ok(())
    }

    pub fn allows_file(&self, path: &str) -> bool {
        self.paths.iter().any(|glob| glob.matches_file(path))
    }

    pub fn allows_directory(&self, path: &str) -> bool {
        self.paths.iter().any(|glob| glob.covers_directory(path))
    }

    pub fn allows_rule(&self, id: &str) -> bool {
        self.rules.iter().any(|allowed| allowed == id)
    }
}

pub fn has_inline_marker(line: &[u8]) -> bool {
    line.windows(INLINE_MARKER.len()).any(|window| window == INLINE_MARKER)
}
