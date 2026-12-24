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

struct Match {
    rule: &'static str,
    range: Range<usize>,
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
            if matches.is_empty() || allowlist::has_inline_marker(line) {
                continue;
            }
            // Rules are filtered after matching. Otherwise a general rule would
            // report the very value whose specific rule was allowed.
            let reported = matches.into_iter().filter(|found| !allowlist.allows_rule(found.rule));
            findings.extend(reported.map(|found| Finding {
                path: path.to_owned(),
                line: index + 1,
                rule: found.rule,
                masked: mask::mask(&line[found.range]),
            }));
        }
        findings
    }

    fn matches_in(&self, line: &[u8]) -> Vec<Match> {
        let mut matches: Vec<Match> = Vec::new();
        for rule in &self.rules {
            for captures in rule.regex.captures_iter(line) {
                let Some(secret) = captures.get(1) else {
                    continue;
                };
                let range = secret.range();
                let claimed = matches.iter().any(|found| overlaps(&found.range, &range));
                if !claimed && rule.accepts(secret.as_bytes()) {
                    matches.push(Match { rule: rule.id, range });
                }
            }
        }
        matches.sort_by_key(|found| found.range.start);
        matches
    }
}

fn overlaps(a: &Range<usize>, b: &Range<usize>) -> bool {
    a.start < b.end && b.start < a.end
}
