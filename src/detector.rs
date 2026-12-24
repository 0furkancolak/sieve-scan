use std::collections::BTreeMap;
use std::ops::Range;

use crate::allowlist::{self, Allowlist};
use crate::error::ScanError;
use crate::mask;
use crate::rules::{self, Rule};

#[cfg(test)]
mod tests;

/// Holds only the masked value, so the secret cannot leak through a report.
#[derive(Debug, PartialEq)]
pub struct Finding {
    pub path: String,
    pub line: usize,
    pub rule: &'static str,
    pub masked: String,
}

/// Values found on one line. They never overlap and are ordered by position.
#[derive(Default)]
struct Matches {
    by_start: BTreeMap<usize, Match>,
}

struct Match {
    rule: &'static str,
    end: usize,
}

impl Matches {
    /// Only the nearest earlier value can overlap, so a line with very many
    /// values does not need a comparison with each of them.
    fn overlaps(&self, range: &Range<usize>) -> bool {
        self.by_start.range(..range.end).next_back().is_some_and(|(_, nearest)| nearest.end > range.start)
    }

    fn add(&mut self, rule: &'static str, range: Range<usize>) {
        self.by_start.insert(range.start, Match { rule, end: range.end });
    }
}

pub struct Detector {
    rules: Vec<Rule>,
}

impl Detector {
    pub fn new() -> Result<Self, ScanError> {
        Ok(Self { rules: rules::compile()? })
    }

    pub fn scan(&self, path: &str, content: &[u8], allowlist: &Allowlist) -> Vec<Finding> {
        let mut findings = Vec::new();
        for (index, line) in content.split(|&byte| byte == b'\n').enumerate() {
            let matches = self.matches_in(line);
            if matches.by_start.is_empty() || allowlist::has_inline_marker(line) {
                continue;
            }
            // Rules are filtered after matching. Otherwise a general rule would
            // report the very value whose specific rule was allowed.
            let reported =
                matches.by_start.into_iter().filter(|(_, found)| !allowlist.allows_rule(found.rule));
            findings.extend(reported.map(|(start, found)| Finding {
                path: path.to_owned(),
                line: index + 1,
                rule: found.rule,
                masked: mask::mask(&line[start..found.end]),
            }));
        }
        findings
    }

    fn matches_in(&self, line: &[u8]) -> Matches {
        let mut matches = Matches::default();
        for rule in &self.rules {
            for captures in rule.regex.captures_iter(line) {
                let Some(secret) = captures.get(1) else {
                    continue;
                };
                let range = secret.range();
                if !matches.overlaps(&range) && rule.accepts(line, &range) {
                    matches.add(rule.id, range);
                }
            }
        }
        matches
    }
}
