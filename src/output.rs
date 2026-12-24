use std::io::{self, Write};

use crate::error::ScanError;
use crate::report::Report;

mod json;
mod text;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Format {
    Text,
    Json,
}

pub fn write_report(report: &Report, format: Format) -> Result<(), ScanError> {
    let written = match format {
        Format::Text => unless_closed(text::write_findings(report, &mut stdout()))
            .and_then(|()| unless_closed(text::write_summary(report, &mut io::stderr().lock()))),
        Format::Json => unless_closed(json::write(report, &mut stdout())),
    };
    written.map_err(|error| ScanError::io("write the report", error))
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
