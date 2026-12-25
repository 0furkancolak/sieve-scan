use std::io::{self, Write};

use crate::detector::Finding;
use crate::error::ScanError;
use crate::report::Report;
use crate::rules;
use crate::single::STDIN_NAME;

mod github;
mod html;
mod json;
mod sarif;
mod text;

const CUSTOM_RULE: &str = "A value that fits a rule of this project";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Format {
    Text,
    Json,
    Sarif,
    /// Annotations in GitHub Actions.
    Github,
    Html,
}

pub fn write_report(report: &Report, format: Format) -> Result<(), ScanError> {
    let written = match format {
        Format::Text => {
            unless_closed(text::write_findings(report, &mut stdout())).and_then(|()| write_summary(report))
        }
        Format::Github => {
            unless_closed(github::write(report, &mut stdout())).and_then(|()| write_summary(report))
        }
        Format::Json => unless_closed(json::write(report, &mut stdout())),
        Format::Sarif => unless_closed(sarif::write(report, &mut stdout())),
        Format::Html => unless_closed(html::write(report, &mut stdout())),
    };
    written.map_err(|error| ScanError::io("write the report", error))
}

fn write_summary(report: &Report) -> io::Result<()> {
    unless_closed(text::write_summary(report, &mut io::stderr().lock()))
}

/// What a rule finds.
fn description(rule: &str) -> &'static str {
    rules::find(rule).map_or(CUSTOM_RULE, |rule| rule.title)
}

/// One sentence about a finding for formats that show it next to the code.
fn remark(finding: &Finding) -> String {
    let commit = finding.commit.as_ref().map_or(String::new(), |commit| format!(" in commit {commit}"));
    let place =
        if file_of(finding).is_some() { String::new() } else { format!(" at {}", text::place(finding)) };
    format!("{} ({}){commit}{place}", description(&finding.rule), finding.secret.masked())
}

/// The file as it is now. Other findings have no place that can be annotated.
fn file_of(finding: &Finding) -> Option<&str> {
    let is_file = finding.commit.is_none() && finding.path != STDIN_NAME;
    is_file.then_some(finding.path.as_str())
}

pub fn write_text(text: &str) -> Result<(), ScanError> {
    unless_closed(io::stdout().write_all(text.as_bytes()))
        .map_err(|error| ScanError::io("write the output", error))
}

pub fn write_error(error: &ScanError) -> io::Result<()> {
    writeln!(io::stderr(), "error: {}", text::printable(&error.to_string()))
}

fn stdout() -> impl Write {
    io::BufWriter::new(io::stdout().lock())
}

/// A reader such as `head` may stop early. That is its choice and not a failure.
fn unless_closed(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        other => other,
    }
}
