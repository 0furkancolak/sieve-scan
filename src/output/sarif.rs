//! SARIF 2.1.0, which code hosting services show next to the code.

use std::collections::BTreeMap;
use std::io::{self, Write};

use super::json::{array, string};
use super::{description, file_of, remark};
use crate::detector::Finding;
use crate::report::Report;
use crate::rules;
use crate::severity::Severity;

#[cfg(test)]
mod tests;

const SCHEMA: &str = "https://json.schemastore.org/sarif-2.1.0.json";
const CUSTOM_REVOKE: &str = "Revoke or change the value at the service that accepts it.";

pub fn write(report: &Report, out: &mut impl Write) -> io::Result<()> {
    let rules: BTreeMap<&str, Severity> =
        report.findings.iter().map(|finding| (finding.rule.as_str(), finding.severity)).collect();
    let rules: Vec<String> = rules.into_iter().map(|(id, severity)| rule(id, severity)).collect();
    let results: Vec<String> = report.findings.iter().map(result).collect();
    writeln!(
        out,
        "{{\"$schema\": {schema}, \"version\": \"2.1.0\", \"runs\": [{{
  \"tool\": {{\"driver\": {{\"name\": \"sieve-scan\", \"version\": {version}, \"rules\": {rules}}}}},
  \"invocations\": [{{\"executionSuccessful\": {success}, \"toolExecutionNotifications\": {problems}}}],
  \"results\": {results}
}}]}}",
        schema = string(SCHEMA),
        version = string(env!("CARGO_PKG_VERSION")),
        rules = array(&rules),
        success = report.unreadable.is_empty(),
        problems = array(&notifications(report)),
        results = array(&results),
    )?;
    out.flush()
}

fn rule(id: &str, severity: Severity) -> String {
    let revoke = rules::find(id).map_or(CUSTOM_REVOKE, |rule| rule.revoke);
    format!(
        "{{\"id\": {}, \"shortDescription\": {}, \"help\": {}, \"defaultConfiguration\": {{\"level\": \"{}\"}}, \"properties\": {{\"security-severity\": \"{}\", \"tags\": [\"security\"]}}}}",
        string(id),
        message(description(id)),
        message(revoke),
        level(severity),
        score(severity),
    )
}

fn result(finding: &Finding) -> String {
    let location = match file_of(finding) {
        Some(path) => format!(
            ", \"locations\": [{{\"physicalLocation\": {{\"artifactLocation\": {{\"uri\": {}}}, \"region\": {{\"startLine\": {}}}}}}}]",
            string(&to_uri(path)),
            finding.line
        ),
        None => String::new(),
    };
    format!(
        "{{\"ruleId\": {}, \"level\": \"{}\", \"message\": {}{location}}}",
        string(&finding.rule),
        level(finding.severity),
        message(&remark(finding)),
    )
}

fn notifications(report: &Report) -> Vec<String> {
    let problem =
        |level: &str, text: &str| format!("{{\"level\": \"{level}\", \"message\": {}}}", message(text));
    let unreadable = report.unreadable.iter().map(|text| problem("error", &format!("could not read {text}")));
    let too_large = report.too_large.iter().map(|path| problem("warning", &format!("too large: {path}")));
    let warnings = report.warnings.iter().map(|text| problem("warning", text));
    unreadable.chain(too_large).chain(warnings).collect()
}

fn message(text: &str) -> String {
    format!("{{\"text\": {}}}", string(text))
}

fn level(severity: Severity) -> &'static str {
    match severity {
        Severity::Critical | Severity::High => "error",
        Severity::Medium => "warning",
        Severity::Low => "note",
    }
}

/// GitHub sorts by this number, on the scale of CVSS.
fn score(severity: Severity) -> &'static str {
    match severity {
        Severity::Critical => "9.5",
        Severity::High => "8.0",
        Severity::Medium => "5.5",
        Severity::Low => "2.0",
    }
}

/// Encodes everything that has a meaning in a URI, except the separator.
fn to_uri(path: &str) -> String {
    let mut uri = String::with_capacity(path.len());
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}
