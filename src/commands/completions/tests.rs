use std::collections::BTreeSet;

use super::*;
use crate::cli::HELP;

fn long_options(text: &str) -> BTreeSet<&str> {
    let is_name = |character: char| character.is_ascii_lowercase() || character == '-';
    text.split(|character| !is_name(character))
        .filter(|word| word.starts_with("--") && word.len() > 2)
        .collect()
}

#[test]
fn the_table_and_the_help_name_the_same_options() {
    let table: BTreeSet<&str> = OPTIONS.iter().map(|option| option.name).collect();
    assert_eq!(table, long_options(HELP));
}

#[test]
fn every_script_offers_every_option_command_and_rule() {
    for shell in [Shell::Bash, Shell::Zsh, Shell::Fish] {
        let script = script(shell);
        for option in OPTIONS {
            assert!(script.contains(option.name.trim_start_matches('-')), "{shell:?} {}", option.name);
        }
        for word in HELPER_COMMANDS.iter().copied().chain(rules::ids()) {
            assert!(script.contains(word), "{shell:?} {word}");
        }
    }
}
