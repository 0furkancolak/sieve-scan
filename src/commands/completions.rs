//! Completion scripts, made from one table so that the shells stay alike.

use crate::cli::HELPER_COMMANDS;
use crate::rules;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shell {
    Bash,
    Zsh,
    Fish,
}

struct CommandOption {
    name: &'static str,
    value: Value,
    summary: &'static str,
}

#[derive(Clone, Copy)]
enum Value {
    None,
    /// Cannot be completed.
    Any,
    File,
    OneOf(&'static str),
}

const SHELLS: &str = "bash zsh fish";

const OPTIONS: &[CommandOption] = &[
    option("--staged", Value::None, "scan the content staged in git"),
    option("--added-only", Value::None, "with --staged, only added lines"),
    option("--diff", Value::Any, "lines the branch added since this commit"),
    option("--history", Value::None, "scan the git history"),
    option("--since", Value::Any, "only commits after this one"),
    option("--respect-gitignore", Value::None, "skip files that git ignores"),
    option("--baseline", Value::File, "do not report findings listed in this file"),
    option("--write-baseline", Value::File, "accept all current findings"),
    option("--reason", Value::Any, "why new baseline entries are accepted"),
    option("--until", Value::Any, "last day of new baseline entries"),
    option("--format", Value::OneOf("text json sarif github html"), "output format"),
    option("--fail-on", Value::OneOf("low medium high critical"), "least severity that fails the scan"),
    option("--max-size", Value::Any, "skip larger files"),
    option("--archives", Value::None, "also scan inside zip, tar and gzip files"),
    option("--timeout", Value::Any, "seconds to wait for git"),
    option("--version", Value::None, "show the version"),
    option("--help", Value::None, "show the help"),
];

const fn option(name: &'static str, value: Value, summary: &'static str) -> CommandOption {
    CommandOption { name, value, summary }
}

pub fn script(shell: Shell) -> String {
    match shell {
        Shell::Bash => bash(),
        Shell::Zsh => zsh(),
        Shell::Fish => fish(),
    }
}

fn rule_ids() -> String {
    rules::ids().collect::<Vec<_>>().join(" ")
}

fn bash() -> String {
    let mut cases = String::new();
    for option in OPTIONS {
        let reply = match option.value {
            Value::None => continue,
            Value::Any => String::new(),
            Value::File => "COMPREPLY=($(compgen -f -- \"$cur\")); ".to_owned(),
            Value::OneOf(words) => format!("COMPREPLY=($(compgen -W \"{words}\" -- \"$cur\")); "),
        };
        cases.push_str(&format!("        {}) {reply}return ;;\n", option.name));
    }
    let names: Vec<&str> = OPTIONS.iter().map(|option| option.name).collect();
    format!(
        r#"# Load with: eval "$(sieve-scan completions bash)"
_sieve_scan() {{
    local cur=${{COMP_WORDS[COMP_CWORD]}} prev=${{COMP_WORDS[COMP_CWORD-1]}}
    COMPREPLY=()
    case "$prev" in
{cases}        explain) COMPREPLY=($(compgen -W "{rules}" -- "$cur")); return ;;
        completions) COMPREPLY=($(compgen -W "{SHELLS}" -- "$cur")); return ;;
    esac
    if [[ $cur == -* ]]; then
        COMPREPLY=($(compgen -W "{options}" -- "$cur"))
        return
    fi
    COMPREPLY=($(compgen -f -- "$cur"))
    if [[ $COMP_CWORD -eq 1 ]]; then
        COMPREPLY+=($(compgen -W "{commands}" -- "$cur"))
    fi
}}
complete -o filenames -F _sieve_scan sieve-scan
"#,
        rules = rule_ids(),
        options = names.join(" "),
        commands = HELPER_COMMANDS.join(" "),
    )
}

fn zsh() -> String {
    let mut arguments = String::new();
    for option in OPTIONS {
        let value = match option.value {
            Value::None => String::new(),
            Value::Any => ":value: ".to_owned(),
            Value::File => ":file:_files".to_owned(),
            Value::OneOf(words) => format!(":value:({words})"),
        };
        arguments.push_str(&format!("    '{}[{}]{value}' \\\n", option.name, option.summary));
    }
    format!(
        r#"#compdef sieve-scan
# Save as _sieve-scan in a directory of $fpath.
_sieve_scan() {{
  if (( CURRENT == 3 )); then
    case "$words[2]" in
      explain) compadd -- {rules}; return ;;
      completions) compadd -- {SHELLS}; return ;;
    esac
  fi
  if (( CURRENT == 2 )) && [[ "$words[2]" != -* ]]; then
    compadd -- {commands}
  fi
  _arguments \
{arguments}    '*:path:_files'
}}
if [[ "$funcstack[1]" == "_sieve-scan" ]]; then
  _sieve_scan "$@"
else
  compdef _sieve_scan sieve-scan
fi
"#,
        rules = rule_ids(),
        commands = HELPER_COMMANDS.join(" "),
    )
}

fn fish() -> String {
    let mut script = "# Save as ~/.config/fish/completions/sieve-scan.fish\n".to_owned();
    for option in OPTIONS {
        let value = match option.value {
            Value::None => String::new(),
            Value::Any => " -x".to_owned(),
            Value::File => " -r -F".to_owned(),
            Value::OneOf(words) => format!(" -x -a '{words}'"),
        };
        let name = option.name.trim_start_matches('-');
        script.push_str(&format!("complete -c sieve-scan -l {name}{value} -d '{}'\n", option.summary));
    }
    script.push_str(&format!(
        "complete -c sieve-scan -n __fish_use_subcommand -a '{}'\n",
        HELPER_COMMANDS.join(" ")
    ));
    for (command, words) in [("explain", rule_ids()), ("completions", SHELLS.to_owned())] {
        script.push_str(&format!(
            "complete -c sieve-scan -n '__fish_seen_subcommand_from {command}' -f -a '{words}'\n"
        ));
    }
    script
}
