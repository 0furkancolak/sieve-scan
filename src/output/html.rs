//! A report in one file, without scripts and without anything loaded from elsewhere.

use std::collections::HashMap;
use std::io::{self, Write};

use super::description;
use super::text::{place, printable, severity_counts};
use crate::groups;
use crate::report::Report;

#[cfg(test)]
mod tests;

const HEAD: &str = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">
<title>sieve-scan report</title>
<style>
:root { color-scheme: light dark; --line: #8884; --critical: #b3123b; --high: #b45309; --medium: #1d6fa5; --low: #6b7280; }
@media (prefers-color-scheme: dark) { :root { --critical: #ff7a96; --high: #f5b05c; --medium: #7cc4f0; --low: #a5adba; } }
body { font: 16px/1.5 system-ui, sans-serif; max-width: 70rem; margin: 2rem auto; padding: 0 1rem; }
h1 { font-size: 1.5rem; } h2 { font-size: 1.15rem; margin-top: 2rem; }
.scroll { overflow-x: auto; }
table { border-collapse: collapse; width: 100%; }
th, td { text-align: left; vertical-align: top; padding: .4rem .75rem .4rem 0; border-bottom: 1px solid var(--line); }
code { font: .9em ui-monospace, monospace; }
.place { min-width: 14rem; overflow-wrap: anywhere; } .value { white-space: nowrap; }
.critical, .high, .medium, .low { font-weight: 600; }
.critical { color: var(--critical); } .high { color: var(--high); } .medium { color: var(--medium); } .low { color: var(--low); }
</style>
</head>
<body>
<h1>sieve-scan report</h1>
"#;

pub fn write(report: &Report, out: &mut impl Write) -> io::Result<()> {
    out.write_all(HEAD.as_bytes())?;
    write_summary(report, out)?;
    write_findings(report, out)?;
    write_problems(report, out)?;
    writeln!(out, "</body>\n</html>")?;
    out.flush()
}

fn write_summary(report: &Report, out: &mut impl Write) -> io::Result<()> {
    writeln!(
        out,
        "<p>{} findings, {} accepted, {} files scanned. Values are masked.</p>",
        report.findings.len(),
        report.accepted,
        report.scanned
    )?;
    if report.findings.is_empty() {
        return writeln!(out, "<p>Nothing was found.</p>");
    }
    writeln!(out, "<p>{}</p>", severity_counts(&report.findings))
}

fn write_findings(report: &Report, out: &mut impl Write) -> io::Result<()> {
    if report.findings.is_empty() {
        return Ok(());
    }
    let mut group_numbers: HashMap<*const _, usize> = HashMap::new();
    for (index, group) in groups::repeated(&report.findings).iter().enumerate() {
        group_numbers.extend(group.findings.iter().map(|&finding| (std::ptr::from_ref(finding), index + 1)));
    }
    writeln!(
        out,
        "<h2>Findings</h2>\n<div class=\"scroll\"><table>\n<tr><th>Severity</th><th>Place</th><th>Rule</th><th>Value</th><th>Same value</th></tr>"
    )?;
    for finding in &report.findings {
        let group = group_numbers.get(&std::ptr::from_ref(finding));
        writeln!(
            out,
            "<tr><td class=\"{severity}\">{severity}</td><td class=\"place\"><code>{}</code></td><td><code>{}</code><br>{}</td><td class=\"value\"><code>{}</code></td><td>{}</td></tr>",
            escaped(&place(finding)),
            escaped(&finding.rule),
            escaped(description(&finding.rule)),
            escaped(&finding.secret.masked()),
            group.map_or(String::new(), |number| format!("group {number}")),
            severity = finding.severity,
        )?;
    }
    writeln!(
        out,
        "</table></div>\n<p>Run <code>sieve-scan explain RULE</code> to see what to do after a leak.</p>"
    )
}

fn write_problems(report: &Report, out: &mut impl Write) -> io::Result<()> {
    let unreadable = report.unreadable.iter().map(|text| format!("could not read {text}"));
    let too_large = report.too_large.iter().map(|path| format!("skipped because of its size: {path}"));
    let problems: Vec<String> = unreadable.chain(too_large).chain(report.warnings.iter().cloned()).collect();
    if problems.is_empty() {
        return Ok(());
    }
    writeln!(out, "<h2>Not scanned</h2>\n<ul>")?;
    for problem in problems {
        writeln!(out, "<li>{}</li>", escaped(&printable(&problem)))?;
    }
    writeln!(out, "</ul>")
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
