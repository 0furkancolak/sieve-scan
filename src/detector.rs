use std::collections::BTreeMap;
use std::ops::Range;

use crate::error::ScanError;
use crate::rules::{self, Rule};
use crate::secret::Secret;
use crate::settings::{self, Settings};

#[cfg(test)]
mod tests;

const KEY_END_MARKER: &[u8] = b"-----END";
/// The largest keys in use, 16384 bit RSA, take about 13 KB.
const MAX_KEY_BYTES: usize = 16 * 1024;

#[derive(Debug, PartialEq)]
pub struct Finding {
    /// Set only when the finding comes from the git history.
    pub commit: Option<String>,
    pub path: String,
    pub line: usize,
    pub rule: String,
    pub secret: Secret,
}

/// Values found on one line. They never overlap and are ordered by position.
#[derive(Default)]
struct Matches<'a> {
    by_start: BTreeMap<usize, Match<'a>>,
}

struct Match<'a> {
    rule: &'a str,
    end: usize,
}

impl<'a> Matches<'a> {
    /// Only the nearest earlier value can overlap, so a line with very many
    /// values does not need a comparison with each of them.
    fn overlaps(&self, range: &Range<usize>) -> bool {
        self.by_start.range(..range.end).next_back().is_some_and(|(_, nearest)| nearest.end > range.start)
    }

    fn add(&mut self, rule: &'a str, range: Range<usize>) {
        self.by_start.insert(range.start, Match { rule, end: range.end });
    }
}

pub struct Detector {
    rules: Vec<Rule>,
    settings: Settings,
}

impl Detector {
    pub fn new(mut settings: Settings) -> Result<Self, ScanError> {
        // Custom rules know the project best, so they name a value first.
        let mut rules = settings.take_custom_rules();
        rules.extend(rules::compile()?);
        Ok(Self { rules, settings })
    }

    pub fn allows_file(&self, path: &str) -> bool {
        self.settings.allows_file(path)
    }

    pub fn allows_directory(&self, path: &str) -> bool {
        self.settings.allows_directory(path)
    }

    pub fn scan(&self, path: &str, content: &[u8]) -> Vec<Finding> {
        let mut findings = Vec::new();
        let mut line_start = 0;
        for (index, line) in content.split(|&byte| byte == b'\n').enumerate() {
            let from_line = &content[line_start..];
            line_start += line.len() + 1;
            let matches = self.matches_in(line);
            if matches.by_start.is_empty() || settings::has_inline_marker(line) {
                continue;
            }
            // Rules are filtered after matching. Otherwise a general rule would
            // report the very value whose specific rule was allowed.
            let reported =
                matches.by_start.into_iter().filter(|(_, found)| !self.settings.allows_rule(found.rule));
            findings.extend(reported.map(|(start, found)| Finding {
                commit: None,
                path: path.to_owned(),
                line: index + 1,
                rule: found.rule.to_owned(),
                secret: Secret::new(&line[start..found.end], continuation(&found, from_line)),
            }));
        }
        findings
    }

    fn matches_in(&self, line: &[u8]) -> Matches<'_> {
        let mut matches = Matches::default();
        for rule in &self.rules {
            for range in rule.secrets_in(line) {
                if !matches.overlaps(&range) {
                    matches.add(&rule.id, range);
                }
            }
        }
        matches
    }
}

/// The header of a private key is always the same, so only its body tells keys apart.
fn continuation<'a>(found: &Match, from_line: &'a [u8]) -> &'a [u8] {
    if found.rule != rules::PRIVATE_KEY {
        return b"";
    }
    let body = &from_line[found.end..];
    let body = &body[..body.len().min(MAX_KEY_BYTES)];
    let end = body.windows(KEY_END_MARKER.len()).position(|window| window == KEY_END_MARKER);
    end.map_or(b"", |end| &body[..end])
}
