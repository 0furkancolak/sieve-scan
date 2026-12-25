use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::baseline::Note;
use crate::commands::Shell;
use crate::content::{Archives, DEFAULT_MAX_BYTES};
use crate::date::Date;
use crate::error::ScanError;
use crate::output::Format;
use crate::severity::Severity;

mod help;

#[cfg(test)]
mod tests;

pub use help::{HELP, VERSION};

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_TIMEOUT_SECONDS: u64 = 3600;
const MAX_REASON_LENGTH: usize = 200;
const LARGEST_MAX_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Debug, PartialEq)]
pub enum Command {
    Help,
    Version,
    Helper(HelperCommand),
    Scan(Options),
}

#[derive(Debug, PartialEq)]
pub enum HelperCommand {
    Rules,
    Explain(String),
    Init,
    Hook,
    Completions(Shell),
}

pub const HELPER_COMMANDS: &[&str] = &["rules", "explain", "init", "hook", "completions"];

#[derive(Debug, PartialEq)]
pub struct Options {
    pub source: Source,
    pub baseline: BaselineUse,
    pub format: Format,
    pub fail_on: Severity,
    pub max_bytes: u64,
    pub archives: Archives,
    pub timeout: Duration,
}

#[derive(Debug, PartialEq)]
pub enum Source {
    Path {
        path: PathBuf,
        selection: Selection,
    },
    Stdin,
    Staged {
        lines: Lines,
    },
    /// Lines that the current branch added since it left this commit.
    Diff {
        base: String,
    },
    History {
        since: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lines {
    All,
    Added,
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
    Write {
        path: PathBuf,
        note: Note,
    },
}

#[derive(Default)]
struct Arguments {
    input: Option<OsString>,
    staged: bool,
    added_only: bool,
    diff: Option<String>,
    history: bool,
    since: Option<String>,
    respect_gitignore: bool,
    baseline: BaselineUse,
    reason: Option<String>,
    until: Option<Date>,
    format: Option<Format>,
    fail_on: Option<Severity>,
    max_bytes: Option<u64>,
    archives: bool,
    timeout: Option<Duration>,
}

pub fn parse(args: impl Iterator<Item = OsString>) -> Result<Command, ScanError> {
    let args: Vec<OsString> = args.collect();
    match args.split_first() {
        Some((name, rest)) if HELPER_COMMANDS.iter().any(|command| name == command) => {
            parse_helper(name, rest).map(Command::Helper)
        }
        _ => parse_scan(args.into_iter()),
    }
}

fn parse_helper(name: &OsStr, arguments: &[OsString]) -> Result<HelperCommand, ScanError> {
    let arguments: Vec<&str> =
        arguments.iter().map(|argument| argument.to_str().unwrap_or_default()).collect();
    match (name.to_str().unwrap_or_default(), arguments.as_slice()) {
        // Before these commands existed, such a call scanned the directory. A script
        // that relies on it must not pass without scanning anything.
        (name, []) if Path::new(name).exists() => Err(ScanError::Usage(format!(
            "{name:?} is a command and also a path here, use ./{name} to scan it"
        ))),
        ("rules", []) => Ok(HelperCommand::Rules),
        ("init", []) => Ok(HelperCommand::Init),
        ("hook", []) => Ok(HelperCommand::Hook),
        ("explain", [id]) => Ok(HelperCommand::Explain((*id).to_owned())),
        ("explain", _) => Err(usage("`explain` needs one rule, `rules` lists them")),
        ("completions", ["bash"]) => Ok(HelperCommand::Completions(Shell::Bash)),
        ("completions", ["zsh"]) => Ok(HelperCommand::Completions(Shell::Zsh)),
        ("completions", ["fish"]) => Ok(HelperCommand::Completions(Shell::Fish)),
        ("completions", _) => Err(usage("`completions` needs `bash`, `zsh` or `fish`")),
        (name, _) => Err(ScanError::Usage(format!("{name:?} takes no arguments"))),
    }
}

fn parse_scan(mut args: impl Iterator<Item = OsString>) -> Result<Command, ScanError> {
    let mut parsed = Arguments::default();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("-h" | "--help") => return Ok(Command::Help),
            Some("-V" | "--version") => return Ok(Command::Version),
            Some("--staged") => parsed.staged = true,
            Some("--added-only") => parsed.added_only = true,
            Some("--diff") => parsed.diff = Some(parse_commit("--diff", args.next())?),
            Some("--history") => parsed.history = true,
            Some("--since") => parsed.since = Some(parse_commit("--since", args.next())?),
            Some("--respect-gitignore") => parsed.respect_gitignore = true,
            Some("--baseline") => {
                let path = parse_baseline_path(&parsed.baseline, args.next())?;
                parsed.baseline = BaselineUse::Compare(path);
            }
            Some("--write-baseline") => {
                let path = parse_baseline_path(&parsed.baseline, args.next())?;
                parsed.baseline = BaselineUse::Write { path, note: Note::default() };
            }
            Some("--reason") => parsed.reason = Some(parse_reason(args.next())?),
            Some("--until") => parsed.until = Some(parse_until(args.next())?),
            Some("--format") => parsed.format = Some(parse_format(args.next())?),
            Some("--fail-on") => parsed.fail_on = Some(parse_severity(args.next())?),
            Some("--max-size") => parsed.max_bytes = Some(parse_size(args.next())?),
            Some("--archives") => parsed.archives = true,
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
    let uses_git = parsed.staged || parsed.diff.is_some() || parsed.history || parsed.respect_gitignore;
    if parsed.timeout.is_some() && !uses_git {
        return Err(usage("--timeout only works with --staged, --diff, --history or --respect-gitignore"));
    }
    Ok(Options {
        baseline: select_baseline(&mut parsed)?,
        format: parsed.format.unwrap_or(Format::Text),
        fail_on: parsed.fail_on.unwrap_or(Severity::Low),
        max_bytes: parsed.max_bytes.unwrap_or(DEFAULT_MAX_BYTES),
        archives: if parsed.archives { Archives::Open } else { Archives::Skip },
        timeout: parsed.timeout.unwrap_or(DEFAULT_TIMEOUT),
        source: select_source(parsed)?,
    })
}

fn select_baseline(parsed: &mut Arguments) -> Result<BaselineUse, ScanError> {
    let given = Note { reason: parsed.reason.take(), until: parsed.until };
    match std::mem::take(&mut parsed.baseline) {
        BaselineUse::Write { path, .. } => Ok(BaselineUse::Write { path, note: given }),
        _ if given != Note::default() => Err(usage("--reason and --until only work with --write-baseline")),
        other => Ok(other),
    }
}

fn select_source(parsed: Arguments) -> Result<Source, ScanError> {
    if parsed.since.is_some() && !parsed.history {
        return Err(usage("--since only works with --history"));
    }
    if parsed.added_only && !parsed.staged {
        return Err(usage("--added-only only works with --staged"));
    }
    let modes = [parsed.staged, parsed.diff.is_some(), parsed.history];
    match modes.iter().filter(|is_used| **is_used).count() {
        0 => {
            let selection =
                if parsed.respect_gitignore { Selection::NotIgnored } else { Selection::AllFiles };
            return select_path(parsed.input, selection);
        }
        1 => {}
        _ => return Err(usage("only one of --staged, --diff and --history can be used")),
    }
    if parsed.input.is_some() {
        return Err(usage("--staged, --diff and --history do not take a path"));
    }
    if parsed.respect_gitignore {
        return Err(usage("--respect-gitignore only works with a directory"));
    }
    Ok(match parsed.diff {
        Some(base) => Source::Diff { base },
        None if parsed.history => Source::History { since: parsed.since },
        None => Source::Staged { lines: if parsed.added_only { Lines::Added } else { Lines::All } },
    })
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

fn parse_commit(option: &str, value: Option<OsString>) -> Result<String, ScanError> {
    value
        .and_then(|value| value.into_string().ok())
        .ok_or_else(|| ScanError::Usage(format!("{option} needs a commit")))
}

fn parse_baseline_path(current: &BaselineUse, value: Option<OsString>) -> Result<PathBuf, ScanError> {
    if *current != BaselineUse::None {
        return Err(usage("only one of --baseline and --write-baseline can be used"));
    }
    value.map(PathBuf::from).ok_or_else(|| usage("--baseline and --write-baseline need a file"))
}

fn parse_reason(value: Option<OsString>) -> Result<String, ScanError> {
    value
        .and_then(|value| Some(value.to_str()?.trim().to_owned()))
        .filter(|reason| (1..=MAX_REASON_LENGTH).contains(&reason.chars().count()))
        .filter(|reason| !reason.contains(char::is_control))
        .ok_or_else(|| usage("--reason needs one line of at most 200 characters"))
}

fn parse_until(value: Option<OsString>) -> Result<Date, ScanError> {
    value
        .and_then(|value| Date::parse(value.to_str()?))
        .filter(|until| *until >= Date::today())
        .ok_or_else(|| usage("--until needs a date that has not passed, such as 2027-01-31"))
}

fn parse_format(value: Option<OsString>) -> Result<Format, ScanError> {
    match value.as_deref().and_then(|value| value.to_str()) {
        Some("text") => Ok(Format::Text),
        Some("json") => Ok(Format::Json),
        Some("sarif") => Ok(Format::Sarif),
        Some("github") => Ok(Format::Github),
        Some("html") => Ok(Format::Html),
        _ => Err(usage("--format needs `text`, `json`, `sarif`, `github` or `html`")),
    }
}

fn parse_severity(value: Option<OsString>) -> Result<Severity, ScanError> {
    value
        .and_then(|value| Severity::parse(value.to_str()?))
        .ok_or_else(|| usage("--fail-on needs `low`, `medium`, `high` or `critical`"))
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
