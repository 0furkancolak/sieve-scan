use super::*;
use crate::secret::Secret;

#[test]
fn exit_code_prefers_findings_over_read_errors() {
    let mut report = Report::new(1);
    assert_eq!(report.exit_code(), EXIT_CLEAN);
    report.add_unreadable("x", &io::Error::other("broken"));
    assert_eq!(report.exit_code(), EXIT_ERROR);
    report.findings.push(Finding {
        commit: None,
        path: "a".to_owned(),
        line: 3,
        rule: "jwt".to_owned(),
        secret: Secret::new(b"fake", b""),
    });
    assert_eq!(report.exit_code(), EXIT_FOUND);
}
