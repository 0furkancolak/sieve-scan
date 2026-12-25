use crate::error::ScanError;
use crate::rules;
use crate::settings::Settings;

const CUSTOM_TITLE: &str = "A value that fits a rule of this project, defined in its settings file";
const CUSTOM_REVOKE: &str = "Revoke or change the value at the service that accepts it.";

pub fn explain(id: &str, settings: &Settings) -> Result<String, ScanError> {
    let custom = settings.custom_rules().iter().find(|rule| rule.id == id);
    let (title, revoke, default) = match (custom, rules::find(id)) {
        (Some(rule), _) => (CUSTOM_TITLE, CUSTOM_REVOKE, rule.severity),
        (None, Some(rule)) => (rule.title, rule.revoke, rule.severity),
        (None, None) => return Err(ScanError::Usage(format!("unknown rule {id:?}, `rules` lists them"))),
    };
    let severity = settings.severity_of(id).unwrap_or(default);
    Ok(format!(
        "\
{id} ({severity})
{title}.

If it leaked:
  1. Make the old value useless. {revoke}
  2. Create a new one and keep it out of the repository, for example in an
     environment variable or a secret store.
  3. Look for use you do not recognize in the logs of the service.
  4. Remove it from the git history, for example with
     `git filter-repo --replace-text`, and ask everyone to clone again.
     This does not replace step 1: others may already have a copy.

If it is a false alarm:
  - add a `sieve-scan:allow` comment to the line, or
  - add `path <pattern>` or `rule {id}` to .sieve-scan-allow
"
    ))
}
