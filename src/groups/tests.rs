use super::*;
use crate::rules::Checksum;
use crate::severity::Severity;

fn finding(path: &str, rule: &str, value: &str, continuation: &str) -> Finding {
    Finding {
        commit: None,
        path: path.to_owned(),
        line: 1,
        rule: rule.to_owned(),
        severity: Severity::Medium,
        checksum: Checksum::Unknown,
        secret: Secret::new(value.as_bytes(), continuation.as_bytes()),
        covered: vec![],
    }
}

#[test]
fn groups_equal_values_across_rules_and_files() {
    let findings = [
        finding("a", "quoted-assignment", "one", ""),
        finding("a", "quoted-assignment", "two", ""),
        finding("b", "unquoted-assignment", "one", ""),
        finding("b", "unquoted-assignment", "one", ""),
    ];
    let groups = repeated(&findings);
    assert_eq!(groups.len(), 1);
    assert_eq!((groups[0].findings.len(), groups[0].files()), (3, 2));
}

#[test]
fn private_keys_are_equal_only_if_their_body_is() {
    let header = "BEGIN";
    let unknown = [finding("a", "private-key", header, ""), finding("b", "private-key", header, "")];
    assert!(repeated(&unknown).is_empty());
    let different = [finding("a", "private-key", header, "x"), finding("b", "private-key", header, "y")];
    assert!(repeated(&different).is_empty());
    let same = [finding("a", "private-key", header, "x"), finding("b", "private-key", header, "x")];
    assert_eq!(repeated(&same).len(), 1);
}
