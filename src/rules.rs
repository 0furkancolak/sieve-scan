//! Built-in rules and the rules a project defines itself.

// First, because its macros are only visible to the modules below it.
#[macro_use]
mod names;

mod checksum;
mod definitions;
mod evidence;
mod functions;
mod services;

use std::ops::Range;

use regex::bytes::{Regex, RegexBuilder};

use crate::severity::Severity;
pub use checksum::Checksum;
use evidence::{Candidate, Evidence};

#[cfg(test)]
mod tests;

pub const PRIVATE_KEY: &str = "private-key";
pub const HIGH_ENTROPY: &str = "high-entropy";
/// Compiled size, so that a pattern in a repository cannot exhaust the memory.
const MAX_CUSTOM_RULE_BYTES: usize = 1024 * 1024;

/// A built-in rule. Its pattern captures the secret itself in group 1.
pub struct Definition {
    pub id: &'static str,
    pub severity: Severity,
    /// What the value is.
    pub title: &'static str,
    /// Where to make a leaked value useless.
    pub revoke: &'static str,
    origin: Origin,
    evidence: Evidence,
    pattern: &'static str,
}

#[derive(Clone, Copy, PartialEq)]
enum Origin {
    FirstVersion,
    /// Added after projects could define rules. If a project already uses the name,
    /// its own rule replaces this one, so that old settings files keep working.
    Later,
}

pub struct Rule {
    pub id: String,
    pub severity: Severity,
    regex: Regex,
    evidence: Evidence,
    scope: Scope,
}

#[derive(Clone, Copy, PartialEq)]
enum Scope {
    /// Matches in a line also match in the whole file, so one search can rule it out.
    AnyPosition,
    /// Written by the user and may depend on where a line starts.
    Line,
}

impl Rule {
    /// A rule written by the user. Its first group, if any, selects the secret.
    pub fn custom(id: &str, pattern: &str) -> Result<Self, String> {
        let regex = RegexBuilder::new(pattern)
            .size_limit(MAX_CUSTOM_RULE_BYTES)
            .build()
            .map_err(|error| format!("invalid pattern: {error}"))?;
        if regex.is_match(b"") {
            return Err("the pattern also matches empty text".to_owned());
        }
        Ok(Self {
            id: id.to_owned(),
            severity: Severity::High,
            regex,
            evidence: Evidence::Format,
            scope: Scope::Line,
        })
    }

    /// False only if no line of the content can match.
    pub fn may_match(&self, content: &[u8]) -> bool {
        self.scope == Scope::Line || self.regex.is_match(content)
    }

    /// Positions of the values on this line that look like secrets.
    pub fn secrets_in<'a>(&'a self, line: &'a [u8]) -> impl Iterator<Item = Range<usize>> + 'a {
        self.regex.captures_iter(line).filter_map(|captures| {
            let whole = captures.get(0)?;
            let secret = if self.regex.captures_len() > 1 { captures.get(1)? } else { whole };
            let candidate = Candidate { line, start: whole.start(), secret: secret.range() };
            let is_secret = !secret.is_empty() && self.evidence.is_met_by(&candidate);
            is_secret.then_some(candidate.secret)
        })
    }

    pub fn checksum_of(&self, secret: &[u8]) -> Checksum {
        checksum::check(&self.id, secret)
    }
}

/// Ordered from specific to general: the first rule to claim a value names it.
pub fn definitions() -> impl Iterator<Item = &'static Definition> {
    [definitions::FORMATS, services::SERVICES, definitions::GENERIC, functions::FUNCTIONS]
        .into_iter()
        .flatten()
}

pub fn find(id: &str) -> Option<&'static Definition> {
    definitions().find(|definition| definition.id == id)
}

pub fn ids() -> impl Iterator<Item = &'static str> {
    definitions().map(|definition| definition.id)
}

/// A project cannot define a rule with this name.
pub fn is_reserved(id: &str) -> bool {
    find(id).is_some_and(|definition| definition.origin == Origin::FirstVersion)
}

pub fn compile() -> Result<Vec<Rule>, regex::Error> {
    definitions().map(compile_one).collect()
}

fn compile_one(definition: &Definition) -> Result<Rule, regex::Error> {
    // Without Unicode mode the patterns also work on files that are not UTF-8.
    let regex = RegexBuilder::new(definition.pattern).unicode(false).build()?;
    Ok(Rule {
        id: definition.id.to_owned(),
        severity: definition.severity,
        regex,
        evidence: definition.evidence,
        scope: Scope::AnyPosition,
    })
}
