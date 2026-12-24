use super::*;

fn parse_error(text: &str) -> String {
    match Settings::parse(text.as_bytes()) {
        Ok(_) => panic!("{text:?} was accepted"),
        Err(error) => error.to_string(),
    }
}

#[test]
fn reads_paths_rules_and_comments() {
    let text = "# fixtures\n\npath tests/data/\npath with space.txt\r\nrule  jwt\n";
    let settings = Settings::parse(text.as_bytes()).unwrap();
    assert!(settings.allows_directory("tests/data"));
    assert!(settings.allows_file("with space.txt"));
    assert!(settings.allows_rule("jwt"));
    assert!(!settings.allows_rule("github-token"));
    assert!(!settings.allows_file("src/main.rs"));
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
    assert!(Settings::parse(b"path \xff").is_err());
}

#[test]
fn finds_the_inline_marker() {
    assert!(has_inline_marker(b"x = 1 # sieve-scan:allow"));
    assert!(!has_inline_marker(b"x = 1 # sieve-scan"));
}

#[test]
fn custom_rules_are_known_regardless_of_order() {
    let settings = Settings::parse(b"rule acme-key\ndefine  acme-key  ACME-\\d+ x \n").unwrap();
    assert!(settings.allows_rule("acme-key"));
}

#[test]
fn the_number_of_custom_rules_is_limited() {
    let define = |count: usize| {
        (0..count).map(|number| format!("define r-{number} value-{number}\n")).collect::<String>()
    };
    assert!(Settings::parse(define(MAX_CUSTOM_RULES).as_bytes()).is_ok());
    assert!(parse_error(&define(MAX_CUSTOM_RULES + 1)).contains("more than 100 rules"));
}
