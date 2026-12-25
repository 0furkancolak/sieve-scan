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
        source: Source::Path { path: PathBuf::from("."), selection: Selection::AllFiles },
        baseline: BaselineUse::None,
        format: Format::Text,
        fail_on: Severity::Low,
        max_bytes: DEFAULT_MAX_BYTES,
        archives: Archives::Skip,
        timeout: DEFAULT_TIMEOUT,
    };
    assert_eq!(options(&[]), expected);
}

#[test]
fn selects_the_source() {
    let path = PathBuf::from("src/a.rs");
    assert_eq!(options(&["src/a.rs"]).source, Source::Path { path, selection: Selection::AllFiles });
    let path = PathBuf::from(".");
    assert_eq!(
        options(&["--respect-gitignore"]).source,
        Source::Path { path, selection: Selection::NotIgnored }
    );
    assert_eq!(options(&["--history"]).source, Source::History { since: None });
    let since = Some("main~3".to_owned());
    assert_eq!(options(&["--history", "--since", "main~3"]).source, Source::History { since });
    assert_eq!(options(&["-"]).source, Source::Stdin);
    let added = options(&["--added-only", "--staged"]);
    assert_eq!(added.source, Source::Staged { lines: Lines::Added });
    assert_eq!(options(&["--diff", "main"]).source, Source::Diff { base: "main".to_owned() });
    let staged = options(&["--staged", "--timeout", "5"]);
    assert_eq!(
        (staged.source, staged.timeout),
        (Source::Staged { lines: Lines::All }, Duration::from_secs(5))
    );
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
    let invalid: &[&[&str]] = &[
        &["--added-only"],
        &["--reason", "x"],
        &["--baseline", "a", "--until", "2999-01-01"],
        &["--write-baseline", "a", "--until", "2020-01-01"],
        &["--write-baseline", "a", "--until", "soon"],
        &["--write-baseline", "a", "--reason", " "],
        &["--write-baseline", "a", "--reason", "a\nb"],
        &["--history", "--added-only"],
        &["--diff"],
        &["--diff", "main", "a"],
        &["--diff", "main", "--staged"],
        &["--diff", "main", "--history"],
        &["--diff", "main", "--respect-gitignore"],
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
        &["--baseline"],
        &["--baseline", "a", "--write-baseline", "b"],
        &["--history", "--staged"],
        &["--history", "a"],
        &["--since", "HEAD"],
        &["--history", "--since"],
        &["--staged", "--respect-gitignore"],
        &["--history", "--respect-gitignore"],
        &["-", "--respect-gitignore"],
    ];
    for words in invalid {
        assert!(parse_words(words).is_err(), "{words:?} was accepted");
    }
}

#[test]
fn reads_baseline_options() {
    let path = PathBuf::from("known.txt");
    assert_eq!(options(&["--baseline", "known.txt"]).baseline, BaselineUse::Compare(path.clone()));
    assert_eq!(
        options(&["--write-baseline", "known.txt"]).baseline,
        BaselineUse::Write { path, note: Note::default() }
    );
}
