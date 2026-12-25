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
    assert!(settings.allows_rule("jwt", "a.txt"));
    assert!(!settings.allows_rule("github-token", "a.txt"));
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
    let today = Date::parse("2027-01-31").unwrap();
    assert!(has_inline_marker(b"x = 1 # sieve-scan:allow", today));
    assert!(has_inline_marker(b"x = 1 # sieve-scan:allow only a test", today));
    assert!(!has_inline_marker(b"x = 1 # sieve-scan", today));
}

#[test]
fn an_inline_marker_can_end_on_a_day() {
    let today = Date::parse("2027-01-31").unwrap();
    for valid in ["until=2027-01-31", "until=2027-02-01 replaced by then", "until=2030-01-01\r"] {
        assert!(has_inline_marker(format!("x /* sieve-scan:allow {valid}").as_bytes(), today), "{valid}");
    }
    for over in ["until=2027-01-30", "until=soon", "until=", "until=2027-02-30"] {
        assert!(!has_inline_marker(format!("x # sieve-scan:allow {over}").as_bytes(), today), "{over}");
    }
}

#[test]
fn custom_rules_are_known_regardless_of_order() {
    let settings = Settings::parse(b"rule acme-key\ndefine  acme-key  ACME-\\d+ x \n").unwrap();
    assert!(settings.allows_rule("acme-key", "a.txt"));
}

#[test]
fn the_number_of_custom_rules_is_limited() {
    let define = |count: usize| {
        (0..count).map(|number| format!("define r-{number} value-{number}\n")).collect::<String>()
    };
    assert!(Settings::parse(define(MAX_CUSTOM_RULES).as_bytes()).is_ok());
    assert!(parse_error(&define(MAX_CUSTOM_RULES + 1)).contains("more than 100 rules"));
}

fn with_included(root: &str, included: &str) -> Result<Settings, ScanError> {
    Settings::load_with(|name| {
        let text = match name {
            FILE_NAME => root,
            "sub/dir/.sieve-scan-allow" => included,
            _ => return Ok(None),
        };
        Ok(Some(Content::Text(text.as_bytes().to_vec())))
    })
}

#[test]
fn included_settings_only_cover_their_directory() {
    let settings = with_included("include sub/dir/\n", "path data/\nrule jwt\n").unwrap();
    assert!(settings.allows_file("sub/dir/data/a.txt"));
    assert!(settings.allows_directory("sub/dir/data"));
    assert!(settings.allows_rule("jwt", "sub/dir/b.txt"));
    for outside in ["data/a.txt", "sub/data/a.txt", "sub/dir2/data/a.txt"] {
        assert!(!settings.allows_file(outside), "{outside}");
        assert!(!settings.allows_rule("jwt", outside), "{outside}");
    }
}

#[test]
fn included_settings_cannot_change_the_rest_of_the_project() {
    for line in ["define a-b abc", "severity jwt low", "include x", "rule no-such-rule", "nonsense"] {
        let error = with_included("include sub/dir", line).err().unwrap().to_string();
        assert!(error.starts_with("sub/dir/.sieve-scan-allow:"), "{error}");
    }
    assert!(with_included("include sub/dir\ndefine a-b abc", "rule a-b").is_ok());
    for path in ["", "/etc", "../x", "./x", "a//b", "missing"] {
        let error = with_included(&format!("include {path}"), "").err().unwrap().to_string();
        assert!(error.starts_with(".sieve-scan-allow:1:"), "{error}");
    }
}
