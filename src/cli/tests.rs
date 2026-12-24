use super::*;

fn parse_words(words: &[&str]) -> Result<Command, ScanError> {
    parse(words.iter().map(OsString::from))
}

fn options(words: &[&str]) -> Options {
    match parse_words(words).unwrap() {
        Command::Scan(options) => options,
        other => panic!("{words:?} became {other:?}"),
    }
}

#[test]
fn scans_current_directory_by_default() {
    let expected = Options {
        source: Source::Path(PathBuf::from(".")),
        format: Format::Text,
        max_bytes: DEFAULT_MAX_BYTES,
        timeout: DEFAULT_TIMEOUT,
    };
    assert_eq!(options(&[]), expected);
}

#[test]
fn selects_the_source() {
    assert_eq!(options(&["src/a.rs"]).source, Source::Path(PathBuf::from("src/a.rs")));
    assert_eq!(options(&["-"]).source, Source::Stdin);
    let staged = options(&["--staged", "--timeout", "5"]);
    assert_eq!((staged.source, staged.timeout), (Source::Staged, Duration::from_secs(5)));
}

#[test]
fn reads_sizes_with_units() {
    for (size, bytes) in [("1", 1), ("2k", 2048), ("3M", 3 * 1024 * 1024), ("1G", LARGEST_MAX_BYTES)] {
        assert_eq!(options(&["--max-size", size]).max_bytes, bytes);
    }
    for size in ["", "0", "-1", "K", "1.5M", "1T", "2G", "99999999999999999999", "18014398509481985K", "ş"] {
        assert!(parse_words(&["--max-size", size]).is_err(), "{size:?} was accepted");
    }
}

#[test]
fn rejects_invalid_combinations() {
    let invalid: [&[&str]; 11] = [
        &["--unknown"],
        &["a", "b"],
        &["--staged", "a"],
        &["--staged", "-"],
        &["--timeout", "5"],
        &["--staged", "--timeout"],
        &["--staged", "--timeout", "0"],
        &["--staged", "--timeout", "-1"],
        &["--staged", "--timeout", "3601"],
        &["--format", "xml"],
        &["--max-size"],
    ];
    for words in invalid {
        assert!(parse_words(words).is_err(), "{words:?} was accepted");
    }
}
