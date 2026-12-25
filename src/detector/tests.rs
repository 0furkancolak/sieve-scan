use super::*;

fn github_token() -> String {
    ["gh", "p_", &"FAKE0".repeat(8)].concat()
}

fn scan(content: &[u8], settings: &str) -> Vec<Finding> {
    let settings = Settings::parse(settings.as_bytes()).unwrap();
    Detector::new(settings).unwrap().scan("file", content)
}

#[test]
fn reports_line_rule_and_masked_value() {
    let content = format!("first\r\nsecond\r\n{}\r\n", github_token());
    let expected = Finding {
        commit: None,
        path: "file".to_owned(),
        line: 3,
        rule: "github-token".to_owned(),
        severity: Severity::Critical,
        checksum: Checksum::Unknown,
        secret: Secret::new(github_token().as_bytes(), b""),
        covered: vec![],
    };
    assert_eq!(scan(content.as_bytes(), ""), [expected]);
}

#[test]
fn one_value_is_reported_once_by_the_most_specific_rule() {
    let content = format!("token = \"{}\"", github_token());
    let rules: Vec<_> = scan(content.as_bytes(), "").iter().map(|f| f.rule.clone()).collect();
    assert_eq!(rules, ["github-token"]);
}

#[test]
fn several_values_on_one_line_are_all_reported() {
    let content = format!("{} password='{}'", github_token(), "notreal123");
    let rules: Vec<_> = scan(content.as_bytes(), "").iter().map(|f| f.rule.clone()).collect();
    assert_eq!(rules, ["github-token", "quoted-assignment"]);
}

#[test]
fn an_allowed_rule_does_not_fall_through_to_a_general_one() {
    let content = format!("token = \"{}\"", github_token());
    assert_eq!(scan(content.as_bytes(), "rule github-token"), []);
}

#[test]
fn inline_marker_covers_only_its_own_line() {
    let token = github_token();
    let content = format!("{token} # sieve-scan:allow\n{token}\n");
    let lines: Vec<_> = scan(content.as_bytes(), "").iter().map(|f| f.line).collect();
    assert_eq!(lines, [2]);
}

#[test]
fn finds_secrets_next_to_invalid_utf8() {
    let content = [b"\xff\xfe ".as_slice(), github_token().as_bytes(), b" \xff"].concat();
    assert_eq!(scan(&content, "").len(), 1);
}

#[test]
fn values_that_are_not_utf8_are_judged_without_failing() {
    // Turkish text in Latin-5: every byte over 0x7f is a letter.
    let word = [b"password = \"".as_slice(), b"\xdeifreniz\xe7\xf6z", b"\""].concat();
    assert_eq!(scan(&word, ""), []);
    let mixed = [b"password = \"".as_slice(), b"\xdeifre", b"9876!\""].concat();
    assert_eq!(scan(&mixed, "").len(), 1);
}
