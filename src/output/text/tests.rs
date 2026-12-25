use super::*;
use crate::detector::Finding;
use crate::secret::Secret;

fn written(commit: Option<&str>) -> String {
    let finding = Finding {
        commit: commit.map(str::to_owned),
        path: "a\n\x1b[2Jb".to_owned(),
        line: 3,
        rule: "jwt".to_owned(),
        severity: Severity::Medium,
        checksum: Checksum::Unknown,
        secret: Secret::new(concat!("eyJhbG", "ciOiJub25lIn0.fake").as_bytes(), b""),
        covered: vec![],
    };
    let mut report = Report::new(1);
    report.findings.push(finding);
    let mut out = Vec::new();
    write_findings(&report, &mut out).unwrap();
    String::from_utf8(out).unwrap()
}

#[test]
fn control_characters_in_paths_are_escaped() {
    assert_eq!(written(None), "a\\u{a}\\u{1b}[2Jb:3: jwt eyJh****\n");
}

#[test]
fn commits_are_shortened() {
    let line = written(Some("0123456789abcdef0123"));
    assert!(line.starts_with("0123456789ab:a"));
}
