use super::*;

fn finding() -> Finding {
    Finding { path: "a\n\x1b[2Jb".to_owned(), line: 3, rule: "jwt", masked: "eyJh****".to_owned() }
}

#[test]
fn exit_code_prefers_findings_over_read_errors() {
    let mut report = Report::default();
    assert_eq!(report.exit_code(), EXIT_CLEAN);
    report.add_unreadable("x", &io::Error::other("broken"));
    assert_eq!(report.exit_code(), EXIT_ERROR);
    report.findings.push(finding());
    assert_eq!(report.exit_code(), EXIT_FOUND);
}

#[test]
fn control_characters_in_paths_are_escaped() {
    let report = Report { findings: vec![finding()], ..Report::default() };
    let mut out = Vec::new();
    report.write_findings(&mut out).unwrap();
    let expected = "a\\u{a}\\u{1b}[2Jb:3: jwt eyJh****\n";
    assert_eq!(String::from_utf8(out).unwrap(), expected);
}
