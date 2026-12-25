use std::collections::BTreeMap;
use std::ops::Range;

use crate::date::Date;
use crate::error::ScanError;
use crate::rules::{self, Checksum, Rule};
use crate::secret::Secret;
use crate::settings::{self, Settings};
use crate::severity::Severity;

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
    pub severity: Severity,
    pub checksum: Checksum,
    pub secret: Secret,
    /// What more general rules see in the same place. A baseline may name one of
    /// them, because it is older than the rule that names the value now.
    pub covered: Vec<Covered>,
}

#[derive(Debug, PartialEq)]
pub struct Covered {
    pub rule: String,
    pub secret: Secret,
}

/// Values found on one line. They never overlap and are ordered by position.
#[derive(Default)]
struct Matches<'a> {
    by_start: BTreeMap<usize, Match<'a>>,
}

struct Match<'a> {
    rule: &'a Rule,
    end: usize,
    covered: Vec<(&'a str, Range<usize>)>,
}

impl<'a> Matches<'a> {
    /// Only the nearest earlier value can overlap, so a line with very many
    /// values does not need a comparison with each of them.
    fn overlapping(&mut self, range: &Range<usize>) -> Option<&mut Match<'a>> {
        let (_, nearest) = self.by_start.range_mut(..range.end).next_back()?;
        (nearest.end > range.start).then_some(nearest)
    }

    /// The first rule to claim a value names it.
    fn add(&mut self, rule: &'a Rule, range: Range<usize>) {
        match self.overlapping(&range) {
            Some(earlier) => earlier.covered.push((&rule.id, range)),
            None => {
                self.by_start.insert(range.start, Match { rule, end: range.end, covered: Vec::new() });
            }
        }
    }
}

pub struct Detector {
    rules: Vec<Rule>,
    settings: Settings,
    today: Date,
}

impl Detector {
    pub fn new(mut settings: Settings) -> Result<Self, ScanError> {
        // Custom rules know the project best, so they name a value first.
        let mut rules = settings.take_custom_rules();
        let is_replaced = |rule: &Rule| rules.iter().any(|custom| custom.id == rule.id);
        let built_in: Vec<Rule> = rules::compile()?.into_iter().filter(|rule| !is_replaced(rule)).collect();
        rules.extend(built_in);
        Ok(Self { rules, settings, today: Date::today() })
    }

    pub fn allows_file(&self, path: &str) -> bool {
        self.settings.allows_file(path)
    }

    pub fn allows_directory(&self, path: &str) -> bool {
        self.settings.allows_directory(path)
    }

    pub fn scan(&self, path: &str, content: &[u8]) -> Vec<Finding> {
        let rules: Vec<&Rule> = self.rules.iter().filter(|rule| rule.may_match(content)).collect();
        let mut findings = Vec::new();
        let mut line_start = 0;
        for (index, line) in content.split(|&byte| byte == b'\n').enumerate() {
            let from_line = &content[line_start..];
            line_start += line.len() + 1;
            let matches = matches_in(&rules, line);
            if matches.by_start.is_empty() || settings::has_inline_marker(line, self.today) {
                continue;
            }
            // Rules are filtered after matching. Otherwise a general rule would
            // report the very value whose specific rule was allowed.
            let reported = matches
                .by_start
                .into_iter()
                .filter(|(_, found)| !self.settings.allows_rule(&found.rule.id, path));
            findings.extend(reported.map(|(start, found)| {
                let secret = Secret::new(&line[start..found.end], continuation(&found, from_line));
                let checksum = found.rule.checksum_of(&line[start..found.end]);
                Finding {
                    commit: None,
                    path: path.to_owned(),
                    line: index + 1,
                    rule: found.rule.id.clone(),
                    severity: self.severity_of(found.rule, checksum),
                    checksum,
                    secret,
                    covered: covered(line, found.covered),
                }
            }));
        }
        findings
    }

    fn severity_of(&self, rule: &Rule, checksum: Checksum) -> Severity {
        let default = if checksum == Checksum::Mismatch { Severity::Low } else { rule.severity };
        self.settings.severity_of(&rule.id).unwrap_or(default)
    }
}

fn matches_in<'a>(rules: &[&'a Rule], line: &[u8]) -> Matches<'a> {
    let mut matches = Matches::default();
    for rule in rules {
        for range in rule.secrets_in(line) {
            matches.add(rule, range);
        }
    }
    matches
}

fn covered(line: &[u8], ranges: Vec<(&str, Range<usize>)>) -> Vec<Covered> {
    let to_covered = |(rule, range): (&str, Range<usize>)| Covered {
        rule: rule.to_owned(),
        secret: Secret::new(&line[range], b""),
    };
    ranges.into_iter().map(to_covered).collect()
}

/// The header of a private key is always the same, so only its body tells keys apart.
fn continuation<'a>(found: &Match, from_line: &'a [u8]) -> &'a [u8] {
    if found.rule.id != rules::PRIVATE_KEY {
        return b"";
    }
    let body = &from_line[found.end..];
    let body = &body[..body.len().min(MAX_KEY_BYTES)];
    let end = body.windows(KEY_END_MARKER.len()).position(|window| window == KEY_END_MARKER);
    end.map_or(b"", |end| &body[..end])
}
