use std::io::{self, Write};

use crate::detector::Finding;
use crate::groups::{self, Group};
use crate::report::Report;
use crate::rules::Checksum;

#[cfg(test)]
mod tests;

pub fn write(report: &Report, out: &mut impl Write) -> io::Result<()> {
    writeln!(out, "{{")?;
    let findings: Vec<String> = report.findings.iter().map(finding).collect();
    let groups: Vec<String> = groups::repeated(&report.findings).iter().map(group).collect();
    writeln!(out, "  \"findings\": {},", array(&findings))?;
    writeln!(out, "  \"same_value\": {},", array(&groups))?;
    writeln!(out, "  \"accepted\": {},", report.accepted)?;
    writeln!(out, "  \"files_scanned\": {},", report.scanned)?;
    writeln!(out, "  \"skipped_binary\": {},", report.binary)?;
    writeln!(out, "  \"skipped_too_large\": {},", strings(&report.too_large))?;
    writeln!(out, "  \"unreadable\": {},", strings(&report.unreadable))?;
    writeln!(out, "  \"warnings\": {}", strings(&report.warnings))?;
    writeln!(out, "}}")?;
    out.flush()
}

/// The places of one value.
fn group(group: &Group) -> String {
    let places: Vec<String> = group
        .findings
        .iter()
        .map(|finding| {
            let commit = finding.commit.as_deref().map_or("null".to_owned(), string);
            let path = string(&finding.path);
            format!("{{\"commit\": {commit}, \"path\": {path}, \"line\": {}}}", finding.line)
        })
        .collect();
    format!("[{}]", places.join(", "))
}

fn finding(finding: &Finding) -> String {
    let commit = finding.commit.as_deref().map_or("null".to_owned(), string);
    let checksum = match finding.checksum {
        Checksum::Unknown => "null",
        Checksum::Valid => "\"valid\"",
        Checksum::Mismatch => "\"mismatch\"",
    };
    format!(
        "{{\"commit\": {commit}, \"path\": {}, \"line\": {}, \"rule\": {}, \"severity\": {}, \"checksum\": {checksum}, \"masked\": {}}}",
        string(&finding.path),
        finding.line,
        string(&finding.rule),
        string(finding.severity.name()),
        string(&finding.secret.masked()),
    )
}

fn strings(values: &[String]) -> String {
    let values: Vec<String> = values.iter().map(|value| string(value)).collect();
    array(&values)
}

pub fn array(items: &[String]) -> String {
    if items.is_empty() {
        return "[]".to_owned();
    }
    format!("[\n    {}\n  ]", items.join(",\n    "))
}

pub fn string(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        match character {
            '"' | '\\' => quoted.extend(['\\', character]),
            // Every control character lies below U+00A0, so four digits are enough.
            _ if character.is_control() => quoted.push_str(&format!("\\u{:04x}", u32::from(character))),
            _ => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}
