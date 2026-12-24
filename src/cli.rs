use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use crate::content::DEFAULT_MAX_BYTES;
use crate::error::ScanError;
use crate::output::Format;

#[cfg(test)]
mod tests;

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_TIMEOUT_SECONDS: u64 = 3600;
const LARGEST_MAX_BYTES: u64 = 1024 * 1024 * 1024;

pub const VERSION: &str = concat!("sieve-scan ", env!("CARGO_PKG_VERSION"), "\n");

pub const HELP: &str = "\
Finds keys and passwords in files and prints them masked.

Usage:
  sieve-scan [PATH]    scan a directory or a single file (default: .)
  sieve-scan -         scan standard input
  sieve-scan --staged  scan the content staged in git

Options:
  --staged            read staged content from the git index, not the working tree
  --format FORMAT     `text` (default) or `json`
  --max-size SIZE     skip larger files; bytes or a number with K, M or G
                      (default: 5M, max: 1G)
  --timeout SECONDS   stop if git does not answer in time (default: 30, max: 3600)
  -V, --version       show the version
  -h, --help          show this help

False alarms:
  Add a `sieve-scan:allow` comment to the line, or list a path or rule in
  .sieve-scan-allow. With --staged, run `git add` after either change.

Settings in .sieve-scan-allow, one per line:
  path <pattern>                    do not scan these files
  rule <id>                         do not report this rule
  define <id> <regular expression>  report matches, or group 1 if there is one

Exit codes:
  0  nothing found
  1  at least one finding
  2  the scan failed or could not read every file
";

#[derive(Debug, PartialEq)]
pub enum Command {
    Help,
    Version,
    Scan(Options),
}

#[derive(Debug, PartialEq)]
pub struct Options {
    pub source: Source,
    pub format: Format,
    pub max_bytes: u64,
    pub timeout: Duration,
}

#[derive(Debug, PartialEq)]
pub enum Source {
    Path(PathBuf),
    Stdin,
    Staged,
}

#[derive(Default)]
struct Arguments {
    input: Option<OsString>,
    staged: bool,
    format: Option<Format>,
    max_bytes: Option<u64>,
    timeout: Option<Duration>,
}

pub fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Command, ScanError> {
    let mut parsed = Arguments::default();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("-h" | "--help") => return Ok(Command::Help),
            Some("-V" | "--version") => return Ok(Command::Version),
            Some("--staged") => parsed.staged = true,
            Some("--format") => parsed.format = Some(parse_format(args.next())?),
            Some("--max-size") => parsed.max_bytes = Some(parse_size(args.next())?),
            Some("--timeout") => parsed.timeout = Some(parse_timeout(args.next())?),
            Some(option) if option.starts_with('-') && option != "-" => {
                return Err(ScanError::Usage(format!("unknown option {option:?}")));
            }
            _ if parsed.input.is_some() => return Err(usage("only one path can be scanned")),
            _ => parsed.input = Some(arg),
        }
    }
    into_options(parsed).map(Command::Scan)
}

fn into_options(parsed: Arguments) -> Result<Options, ScanError> {
    if parsed.timeout.is_some() && !parsed.staged {
        return Err(usage("--timeout only works with --staged"));
    }
    Ok(Options {
        format: parsed.format.unwrap_or(Format::Text),
        max_bytes: parsed.max_bytes.unwrap_or(DEFAULT_MAX_BYTES),
        timeout: parsed.timeout.unwrap_or(DEFAULT_TIMEOUT),
        source: select_source(parsed)?,
    })
}

fn select_source(parsed: Arguments) -> Result<Source, ScanError> {
    match (parsed.input, parsed.staged) {
        (None, true) => Ok(Source::Staged),
        (Some(_), true) => Err(usage("--staged does not take a path")),
        (Some(input), false) if input == "-" => Ok(Source::Stdin),
        (Some(input), false) => Ok(Source::Path(PathBuf::from(input))),
        (None, false) => Ok(Source::Path(PathBuf::from("."))),
    }
}

fn parse_format(value: Option<OsString>) -> Result<Format, ScanError> {
    match value.as_deref().and_then(|value| value.to_str()) {
        Some("text") => Ok(Format::Text),
        Some("json") => Ok(Format::Json),
        _ => Err(usage("--format needs `text` or `json`")),
    }
}

fn parse_timeout(value: Option<OsString>) -> Result<Duration, ScanError> {
    value
        .and_then(|value| value.to_str()?.parse().ok())
        .filter(|seconds| (1..=MAX_TIMEOUT_SECONDS).contains(seconds))
        .map(Duration::from_secs)
        .ok_or_else(|| usage("--timeout needs a whole number of seconds from 1 to 3600"))
}

fn parse_size(value: Option<OsString>) -> Result<u64, ScanError> {
    value
        .and_then(|value| bytes_in(value.to_str()?))
        .filter(|bytes| (1..=LARGEST_MAX_BYTES).contains(bytes))
        .ok_or_else(|| usage("--max-size needs a size from 1 to 1G, such as 500K or 20M"))
}

fn bytes_in(size: &str) -> Option<u64> {
    let (number, unit) = match size.chars().next_back()? {
        'k' | 'K' => (&size[..size.len() - 1], 1024),
        'm' | 'M' => (&size[..size.len() - 1], 1024 * 1024),
        'g' | 'G' => (&size[..size.len() - 1], 1024 * 1024 * 1024),
        _ => (size, 1),
    };
    number.parse::<u64>().ok()?.checked_mul(unit)
}

fn usage(reason: &str) -> ScanError {
    ScanError::Usage(reason.to_owned())
}
