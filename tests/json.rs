mod support;

use serde_json::{Value, json};
use support::{CLEAN, FAILED, FOUND, Scan, Workspace, fake_token};

fn parse(scan: &Scan) -> Value {
    serde_json::from_str(&scan.stdout).unwrap_or_else(|error| panic!("{error}: {scan:?}"))
}

#[test]
fn describes_findings_without_the_secret() {
    let workspace = Workspace::new();
    // Windows does not allow quotes and control characters in names.
    let name = if cfg!(windows) { "a 'b' ş.txt" } else { "a \"b\"\n\u{1b}ş.txt" };
    workspace.write(name, format!("\n{}", fake_token()));
    workspace.write("binary", "\0");
    let scan = workspace.scan(&["--format", "json"]);
    assert_eq!(scan.code, Some(FOUND));
    let expected = json!({
        "findings": [{
            "commit": null,
            "path": name,
            "line": 2,
            "rule": "github-token",
            "severity": "critical",
            "checksum": null,
            "masked": "ghp_****",
        }],
        "same_value": [],
        "accepted": 0,
        "files_scanned": 1,
        "skipped_binary": 1,
        "skipped_too_large": [],
        "unreadable": [],
        "warnings": [],
    });
    assert_eq!(parse(&scan), expected);
    assert_eq!(scan.stderr, "");
    assert!(!scan.stdout.contains("FAKE"));
}

#[test]
fn lists_the_places_of_a_repeated_value() {
    let workspace = Workspace::new();
    workspace.write("a.txt", fake_token());
    workspace.write("b.txt", format!("\n{}", fake_token()));
    let report = parse(&workspace.scan(&["--format", "json"]));
    let place = |path: &str, line: u32| json!({"commit": null, "path": path, "line": line});
    assert_eq!(report["same_value"], json!([[place("a.txt", 1), place("b.txt", 2)]]));
}

#[test]
fn is_valid_without_findings_and_lists_skipped_files() {
    let workspace = Workspace::new();
    workspace.write("a.txt", "12345");
    let scan = workspace.scan(&["--format", "json", "--max-size", "4"]);
    assert_eq!(scan.code, Some(CLEAN));
    let report = parse(&scan);
    assert_eq!(report["findings"], json!([]));
    assert_eq!(report["skipped_too_large"], json!(["a.txt"]));
}

#[test]
fn history_findings_name_the_full_commit() {
    let workspace = Workspace::repository();
    workspace.write("a.txt", fake_token());
    workspace.git(&["add", "."]);
    workspace.git(&["commit", "--quiet", "--message", "add"]);
    let report = parse(&workspace.scan(&["--history", "--format", "json"]));
    let commit = report["findings"][0]["commit"].as_str().unwrap();
    assert_eq!(commit.len(), 40);
}

#[test]
fn text_is_the_default_and_other_formats_are_rejected() {
    let workspace = Workspace::new();
    workspace.scan(&["--format", "text"]).assert(CLEAN, "");
    workspace.scan(&["--format", "xml"]).assert(FAILED, "");
    workspace.scan(&["--format"]).assert(FAILED, "");
}
