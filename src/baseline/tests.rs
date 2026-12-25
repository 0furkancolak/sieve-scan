use super::*;

const SALT: &str = "salt 000102030405060708090a0b0c0d0e0f\n";

fn line(path: &str) -> String {
    format!("{} jwt {path}\n", "ab".repeat(32))
}

#[test]
fn a_file_is_read_back_unchanged() {
    let text = format!("{HEADER}\n{SALT}{}{}{END}\n", line(" a b.txt"), line("c"));
    let baseline = parse(&text).unwrap();
    assert_eq!(baseline.entries.len(), 2);
    assert_eq!(render(&baseline.salt, &baseline.entries), text);
}

#[test]
fn incomplete_or_changed_files_are_rejected() {
    for text in [
        String::new(),
        format!("{HEADER}\n"),
        format!("{HEADER}\n{SALT}"),
        format!("{HEADER}\n{SALT}{}", line("a")),
        format!("{HEADER}\n{SALT}{END}\n{}", line("a")),
        format!("{HEADER}\n{SALT}abcd jwt a\n{END}\n"),
        format!("{HEADER}\n{SALT}{} jwt\n{END}\n", "ab".repeat(32)),
        format!("sieve-scan-baseline 2\n{SALT}{END}\n"),
        format!("{HEADER}\nsalt 00\n{END}\n"),
    ] {
        assert!(parse(&text).is_none(), "{text:?} was accepted");
    }
}

#[test]
fn escaped_paths_fit_on_a_line_and_stay_distinct() {
    let paths = ["a\nb", "a\\u{a}b", "a\\nb", "a b"];
    let escaped: HashSet<String> = paths.iter().map(|path| escaped(path)).collect();
    assert_eq!(escaped.len(), paths.len());
    assert!(escaped.iter().all(|path| !path.contains('\n')));
}

#[test]
fn notes_are_read_back_and_need_the_newer_header() {
    let notes = "  until 2027-01-31\n  reason a test key, see README\n";
    let text = format!("{HEADER_WITH_NOTES}\n{SALT}{}{notes}{}{END}\n", line("a"), line("b"));
    let baseline = parse(&text).unwrap();
    assert_eq!(render(&baseline.salt, &baseline.entries), text);
    let until = Date::parse("2027-01-31");
    let reason = Some("a test key, see README".to_owned());
    assert_eq!(baseline.entries.values().next(), Some(&Note { reason, until }));
    for broken in [
        format!("{HEADER}\n{SALT}{}{notes}{END}\n", line("a")),
        format!("{HEADER_WITH_NOTES}\n{SALT}{notes}{}{END}\n", line("a")),
        format!("{HEADER_WITH_NOTES}\n{SALT}{}  until soon\n{END}\n", line("a")),
        format!("{HEADER_WITH_NOTES}\n{SALT}{}  other\n{END}\n", line("a")),
    ] {
        assert!(parse(&broken).is_none(), "{broken:?} was accepted");
    }
}
