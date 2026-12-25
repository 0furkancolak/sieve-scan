use super::*;

fn matches(pattern: &str, path: &str) -> bool {
    Glob::new(pattern).unwrap().matches_file(path)
}

#[test]
fn single_star_stays_in_one_segment() {
    assert!(matches("docs/*.md", "docs/a.md"));
    assert!(!matches("docs/*.md", "docs/deep/a.md"));
    assert!(!matches("*.md", "docs/a.md"));
}

#[test]
fn double_star_crosses_segments() {
    assert!(matches("**/*.md", "a.md"));
    assert!(matches("**/*.md", "docs/deep/a.md"));
    assert!(matches("docs/**", "docs/deep/a.md"));
}

#[test]
fn special_characters_are_literal() {
    assert!(matches("a+b(1).txt", "a+b(1).txt"));
    assert!(!matches("a.txt", "abtxt"));
    assert!(matches("ş?.txt", "şı.txt"));
}

#[test]
fn trailing_slash_covers_the_directory_only() {
    let glob = Glob::new("target/").unwrap();
    assert!(glob.covers_directory("target"));
    assert!(glob.matches_file("target/debug/x"));
    assert!(!glob.covers_directory("target2"));
}

#[test]
fn single_segment_pattern_does_not_hide_nested_files() {
    let glob = Glob::new("docs/*").unwrap();
    assert!(glob.matches_file("docs/a"));
    assert!(!glob.covers_directory("docs"));
}
