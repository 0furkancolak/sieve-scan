use super::*;

fn parse_error(text: &str) -> String {
    match Allowlist::parse(text.as_bytes()) {
        Ok(_) => panic!("{text:?} was accepted"),
        Err(error) => error.to_string(),
    }
}

#[test]
fn reads_paths_rules_and_comments() {
    let text = "# fixtures\n\npath tests/data/\npath with space.txt\r\nrule  jwt\n";
    let allowlist = Allowlist::parse(text.as_bytes()).unwrap();
    assert!(allowlist.allows_directory("tests/data"));
    assert!(allowlist.allows_file("with space.txt"));
    assert!(allowlist.allows_rule("jwt"));
    assert!(!allowlist.allows_rule("github-token"));
    assert!(!allowlist.allows_file("src/main.rs"));
}

#[test]
fn reports_the_broken_line() {
    assert!(parse_error("path a\nnonsense\n").contains(":2:"));
    assert!(parse_error("path").contains(":1:"));
    assert!(parse_error("path /etc/x").contains("relative"));
}

#[test]
fn rejects_unknown_rules_and_lists_known_ones() {
    let error = parse_error("rule jtw");
    assert!(error.contains("\"jtw\"") && error.contains("github-token"));
}

#[test]
fn rejects_invalid_utf8() {
    assert!(Allowlist::parse(b"path \xff").is_err());
}

#[test]
fn finds_the_inline_marker() {
    assert!(has_inline_marker(b"x = 1 # secret-scan:allow"));
    assert!(!has_inline_marker(b"x = 1 # secret-scan"));
}
