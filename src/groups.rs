//! Findings that hold the same value, such as a password copied to several files.

use std::collections::{BTreeSet, HashMap};

use crate::detector::Finding;
use crate::rules;
use crate::secret::Secret;

#[cfg(test)]
mod tests;

pub struct Group<'a> {
    pub findings: Vec<&'a Finding>,
}

impl Group<'_> {
    pub fn files(&self) -> usize {
        self.findings.iter().map(|finding| finding.path.as_str()).collect::<BTreeSet<_>>().len()
    }
}

/// Only values that appear more than once, in the order of their first appearance.
pub fn repeated(findings: &[Finding]) -> Vec<Group<'_>> {
    let mut positions: HashMap<&Secret, usize> = HashMap::new();
    let mut groups: Vec<Group> = Vec::new();
    for finding in findings.iter().filter(|finding| is_comparable(finding)) {
        let position = *positions.entry(&finding.secret).or_insert(groups.len());
        if position == groups.len() {
            groups.push(Group { findings: Vec::new() });
        }
        groups[position].findings.push(finding);
    }
    groups.retain(|group| group.findings.len() > 1);
    groups
}

/// The header of every private key is the same, so without its body nothing is known.
fn is_comparable(finding: &Finding) -> bool {
    finding.rule != rules::PRIVATE_KEY || finding.secret.has_continuation()
}
