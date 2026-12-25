use super::*;
use crate::rules::Checksum;
use crate::secret::Secret;

#[test]
fn exit_code_prefers_findings_over_read_errors() {
    let mut report = Report::new(1);
    assert_eq!(report.exit_code(Severity::Low), EXIT_CLEAN);
    report.add_unreadable("x", &io::Error::other("broken"));
    assert_eq!(report.exit_code(Severity::Low), EXIT_ERROR);
    report.findings.push(Finding {
        commit: None,
        path: "a".to_owned(),
        line: 3,
        rule: "jwt".to_owned(),
        severity: Severity::Medium,
        checksum: Checksum::Unknown,
        secret: Secret::new(b"fake", b""),
        covered: vec![],
    });
    assert_eq!(report.exit_code(Severity::Low), EXIT_FOUND);
    assert_eq!(report.exit_code(Severity::Medium), EXIT_FOUND);
    // Not below the threshold, but still incomplete.
    assert_eq!(report.exit_code(Severity::High), EXIT_ERROR);
}
