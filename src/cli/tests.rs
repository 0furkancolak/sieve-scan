use super::*;

fn parse_words(words: &[&str]) -> Result<Command, ScanError> {
    parse(words.iter().map(OsString::from))
}

#[test]
fn scans_current_directory_by_default() {
    let root = PathBuf::from(".");
    assert_eq!(parse_words(&[]).unwrap(), Command::Directory { root });
}

#[test]
fn reads_staged_mode_with_timeout() {
    let timeout = Duration::from_secs(5);
    assert_eq!(parse_words(&["--staged", "--timeout", "5"]).unwrap(), Command::Staged { timeout });
}

#[test]
fn rejects_invalid_combinations() {
    let invalid: [&[&str]; 8] = [
        &["--unknown"],
        &["a", "b"],
        &["--staged", "a"],
        &["--timeout", "5"],
        &["--staged", "--timeout"],
        &["--staged", "--timeout", "0"],
        &["--staged", "--timeout", "-1"],
        &["--staged", "--timeout", "3601"],
    ];
    for words in invalid {
        assert!(parse_words(words).is_err(), "{words:?} was accepted");
    }
}
