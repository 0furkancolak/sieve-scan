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
  sieve-scan --history [--since COMMIT]
                       scan every version of every file in the git history

Options:
  --staged            read staged content from the git index, not the working tree
  --since COMMIT      with --history, only commits after this one on the current branch
  --respect-gitignore skip files that git ignores, unless they are tracked
  --baseline FILE     do not report findings listed in this file
  --write-baseline FILE
                      accept all current findings and write them to this file
  --format FORMAT     `text` (default) or `json`
  --max-size SIZE     skip larger files; bytes or a number with K, M or G
                      (default: 5M, max: 1G)
  --timeout SECONDS   stop if git does not answer in time (default: 30, max: 3600)
  -V, --version       show the version
  -h, --help          show this help

False alarms:
  Add a `sieve-scan:allow` comment to the line, or list a path or rule in
  .sieve-scan-allow. With --staged and --history this file is read from the git
  index, so run `git add` after changing it.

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
    pub baseline: BaselineUse,
    pub format: Format,
    pub max_bytes: u64,
    pub timeout: Duration,
}

#[derive(Debug, PartialEq)]
pub enum Source {
    Path { path: PathBuf, selection: Selection },
    Stdin,
    Staged,
    History { since: Option<String> },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Selection {
    AllFiles,
    NotIgnored,
}

#[derive(Debug, Default, PartialEq)]
pub enum BaselineUse {
    #[default]
    None,
    Compare(PathBuf),
    Write(PathBuf),
}

#[derive(Default)]
struct Arguments {
    input: Option<OsString>,
    staged: bool,
    history: bool,
    since: Option<String>,
    respect_gitignore: bool,
    baseline: BaselineUse,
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
            Some("--history") => parsed.history = true,
            Some("--since") => parsed.since = Some(parse_commit(args.next())?),
            Some("--respect-gitignore") => parsed.respect_gitignore = true,
            Some("--baseline") => {
                let path = parse_baseline_path(&parsed.baseline, args.next())?;
                parsed.baseline = BaselineUse::Compare(path);
            }
            Some("--write-baseline") => {
                let path = parse_baseline_path(&parsed.baseline, args.next())?;
                parsed.baseline = BaselineUse::Write(path);
            }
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

fn into_options(mut parsed: Arguments) -> Result<Options, ScanError> {
    let uses_git = parsed.staged || parsed.history || parsed.respect_gitignore;
    if parsed.timeout.is_some() && !uses_git {
        return Err(usage("--timeout only works with --staged, --history or --respect-gitignore"));
    }
    Ok(Options {
        baseline: std::mem::take(&mut parsed.baseline),
        format: parsed.format.unwrap_or(Format::Text),
        max_bytes: parsed.max_bytes.unwrap_or(DEFAULT_MAX_BYTES),
        timeout: parsed.timeout.unwrap_or(DEFAULT_TIMEOUT),
        source: select_source(parsed)?,
    })
}

fn select_source(parsed: Arguments) -> Result<Source, ScanError> {
    if parsed.since.is_some() && !parsed.history {
        return Err(usage("--since only works with --history"));
    }
    let selection = if parsed.respect_gitignore { Selection::NotIgnored } else { Selection::AllFiles };
    match (parsed.staged, parsed.history, parsed.input) {
        (true, true, _) => Err(usage("--staged and --history cannot be combined")),
        (true, _, Some(_)) | (_, true, Some(_)) => Err(usage("--staged and --history do not take a path")),
        (false, false, input) => select_path(input, selection),
        _ if selection == Selection::NotIgnored => {
            Err(usage("--respect-gitignore only works with a directory"))
        }
        (true, ..) => Ok(Source::Staged),
        (_, true, _) => Ok(Source::History { since: parsed.since }),
    }
}

fn select_path(input: Option<OsString>, selection: Selection) -> Result<Source, ScanError> {
    let path = PathBuf::from(input.unwrap_or_else(|| ".".into()));
    if selection == Selection::NotIgnored && !path.is_dir() {
        return Err(usage("--respect-gitignore only works with a directory"));
    }
    if path.as_os_str() == "-" {
        return Ok(Source::Stdin);
    }
    Ok(Source::Path { path, selection })
}

fn parse_commit(value: Option<OsString>) -> Result<String, ScanError> {
    value.and_then(|value| value.into_string().ok()).ok_or_else(|| usage("--since needs a commit"))
}

fn parse_baseline_path(current: &BaselineUse, value: Option<OsString>) -> Result<PathBuf, ScanError> {
    if *current != BaselineUse::None {
        return Err(usage("only one of --baseline and --write-baseline can be used"));
    }
    value.map(PathBuf::from).ok_or_else(|| usage("--baseline and --write-baseline need a file"))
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
