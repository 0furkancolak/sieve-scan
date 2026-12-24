use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use crate::error::ScanError;

#[cfg(test)]
mod tests;

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_TIMEOUT_SECONDS: u64 = 3600;

pub const VERSION: &str = concat!("sieve-scan ", env!("CARGO_PKG_VERSION"), "\n");

pub const HELP: &str = "\
Finds keys and passwords in files and prints them masked.

Usage:
  sieve-scan [DIR]                         scan a directory (default: .)
  sieve-scan --staged [--timeout SECONDS]  scan the content staged in git

Options:
  --staged           read staged content from the git index, not the working tree
  --timeout SECONDS  stop if git does not answer in time (default: 30, max: 3600)
  -V, --version      show the version
  -h, --help         show this help

False alarms:
  Add a `sieve-scan:allow` comment to the line, or list a path or rule in
  .sieve-scan-allow. With --staged, run `git add` after either change.

Exit codes:
  0  nothing found
  1  at least one finding
  2  the scan failed or could not read every file
";

#[derive(Debug, PartialEq)]
pub enum Command {
    Help,
    Version,
    Directory { root: PathBuf },
    Staged { timeout: Duration },
}

#[derive(Default)]
struct Arguments {
    staged: bool,
    timeout: Option<Duration>,
    root: Option<PathBuf>,
}

pub fn parse(args: impl Iterator<Item = OsString>) -> Result<Command, ScanError> {
    let mut args = args;
    let mut parsed = Arguments::default();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("-h" | "--help") => return Ok(Command::Help),
            Some("-V" | "--version") => return Ok(Command::Version),
            Some("--staged") => parsed.staged = true,
            Some("--timeout") => parsed.timeout = Some(parse_timeout(args.next())?),
            Some(option) if option.starts_with('-') => {
                return Err(ScanError::Usage(format!("unknown option {option:?}")));
            }
            _ => set_root(&mut parsed, arg)?,
        }
    }
    into_command(parsed)
}

fn set_root(parsed: &mut Arguments, arg: OsString) -> Result<(), ScanError> {
    if parsed.root.is_some() {
        return Err(usage("only one directory can be scanned"));
    }
    parsed.root = Some(PathBuf::from(arg));
    Ok(())
}

fn parse_timeout(value: Option<OsString>) -> Result<Duration, ScanError> {
    value
        .and_then(|value| value.to_str()?.parse().ok())
        .filter(|seconds| (1..=MAX_TIMEOUT_SECONDS).contains(seconds))
        .map(Duration::from_secs)
        .ok_or_else(|| usage("--timeout needs a whole number of seconds from 1 to 3600"))
}

fn into_command(parsed: Arguments) -> Result<Command, ScanError> {
    match (parsed.staged, parsed.root, parsed.timeout) {
        (true, None, timeout) => Ok(Command::Staged { timeout: timeout.unwrap_or(DEFAULT_TIMEOUT) }),
        (true, Some(_), _) => Err(usage("--staged does not take a directory")),
        (false, _, Some(_)) => Err(usage("--timeout only works with --staged")),
        (false, root, None) => Ok(Command::Directory { root: root.unwrap_or_else(|| PathBuf::from(".")) }),
    }
}

fn usage(reason: &str) -> ScanError {
    ScanError::Usage(reason.to_owned())
}
