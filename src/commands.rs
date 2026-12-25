//! Commands that print or create something instead of scanning.

mod completions;
mod explain;

use std::fs::File;
use std::io::{ErrorKind, Write};
use std::path::Path;

use crate::cli::HelperCommand;
use crate::error::ScanError;
use crate::rules;
use crate::settings::{self, Settings};

pub use completions::Shell;

const HOOK: &str = "#!/bin/sh
# Save this as .git/hooks/pre-commit and run: chmod +x .git/hooks/pre-commit
exec sieve-scan --staged
";

const SAMPLE_SETTINGS: &str = "\
# Settings of sieve-scan. Lines that start with # have no effect.
# Paths are relative to this directory. `*` stays inside a name, `**` does not.

# Do not scan these files:
# path tests/fixtures/
# path **/*.snap

# Do not report a rule (`sieve-scan rules` lists them):
# rule high-entropy

# Change how severe the findings of a rule are: low, medium, high or critical.
# severity url-password critical

# Add a rule. Group 1 is the secret, or the whole match if there is no group:
# define acme-key \\bACME-[0-9]{4}-[0-9]{4}\\b

# Also use the `path` and `rule` lines of a settings file in this directory:
# include services/api
";

/// Returns the text to print.
pub fn run(command: &HelperCommand) -> Result<String, ScanError> {
    match command {
        HelperCommand::Rules => list_rules(),
        HelperCommand::Explain(id) => explain::explain(id, &project_settings()?),
        HelperCommand::Init => create_settings(),
        HelperCommand::Hook => Ok(HOOK.to_owned()),
        HelperCommand::Completions(shell) => Ok(completions::script(*shell)),
    }
}

fn project_settings() -> Result<Settings, ScanError> {
    Settings::load(Path::new("."))
}

fn list_rules() -> Result<String, ScanError> {
    let settings = project_settings()?;
    let mut text = String::new();
    for rule in settings.custom_rules() {
        let severity = settings.severity_of(&rule.id).unwrap_or(rule.severity);
        text.push_str(&rule_line(&rule.id, severity, "defined by this project"));
    }
    let is_replaced = |id: &str| settings.custom_rules().iter().any(|rule| rule.id == id);
    for rule in rules::definitions().filter(|rule| !is_replaced(rule.id)) {
        let severity = settings.severity_of(rule.id).unwrap_or(rule.severity);
        text.push_str(&rule_line(rule.id, severity, rule.title));
    }
    Ok(text)
}

fn rule_line(id: &str, severity: crate::severity::Severity, title: &str) -> String {
    format!("{severity:<8}  {id:<24}  {title}\n")
}

/// Never replaces a file, because it may hold decisions of the project.
fn create_settings() -> Result<String, ScanError> {
    let name = settings::FILE_NAME;
    let mut file = File::create_new(name).map_err(|error| match error.kind() {
        ErrorKind::AlreadyExists => ScanError::Usage(format!("{name} already exists")),
        _ => ScanError::io(format!("create {name}"), error),
    })?;
    file.write_all(SAMPLE_SETTINGS.as_bytes())
        .map_err(|error| ScanError::io(format!("write {name}"), error))?;
    Ok(format!("created {name}\n"))
}
