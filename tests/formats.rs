//! SARIF, GitHub annotations and HTML.

mod support;

use std::io::Write;
use std::process::Stdio;

use serde_json::{Value, json};
use support::{CLEAN, FOUND, Scan, Workspace, fake_token};

const FORMATS: [&str; 5] = ["text", "json", "sarif", "github", "html"];

fn sarif(scan: &Scan) -> Value {
    serde_json::from_str(&scan.stdout).unwrap_or_else(|error| panic!("{error}: {scan:?}"))
}

#[test]
fn no_format_contains_a_secret_or_its_repetition() {
    let workspace = Workspace::new();
    let secret = concat!("notreal", "123");
    workspace.write("a.txt", format!("{}{secret}'\n{}", "password = '", fake_token()));
    workspace.write("b.txt", format!("{}{secret}'", "password = '"));
    for format in FORMATS {
        let scan = workspace.scan(&["--format", format]);
        assert_eq!(scan.code, Some(FOUND), "{scan:?}");
        assert!(scan.stdout.contains("quoted-assignment"), "{scan:?}");
        for output in [&scan.stdout, &scan.stderr] {
            assert!(!output.contains("notreal") && !output.contains("FAKE"), "{format}: {scan:?}");
        }
    }
}

#[test]
fn sarif_describes_rules_and_places() {
    let workspace = Workspace::new();
    workspace.write("a b.txt", format!("\n{}", fake_token()));
    let report = sarif(&workspace.scan(&["--format", "sarif"]));
    assert_eq!(report["version"], "2.1.0");
    let run = &report["runs"][0];
    assert_eq!(run["tool"]["driver"]["rules"][0]["id"], "github-token");
    assert_eq!(run["invocations"][0]["executionSuccessful"], true);
    let result = &run["results"][0];
    assert_eq!((&result["ruleId"], &result["level"]), (&json!("github-token"), &json!("error")));
    let expected = json!({"artifactLocation": {"uri": "a%20b.txt"}, "region": {"startLine": 2}});
    assert_eq!(result["locations"][0]["physicalLocation"], expected);
}

#[test]
fn sarif_reports_what_could_not_be_scanned() {
    let workspace = Workspace::new();
    workspace.write("a.txt", "12345");
    let scan = workspace.scan(&["--format", "sarif", "--max-size", "4", "a.txt"]);
    let invocation = &sarif(&scan)["runs"][0]["invocations"][0];
    assert_eq!(invocation["executionSuccessful"], false);
    assert_eq!(invocation["toolExecutionNotifications"][0]["level"], "error");
}

#[test]
fn findings_without_a_current_file_have_no_location() {
    let workspace = Workspace::repository();
    workspace.write("a.txt", fake_token());
    workspace.git(&["add", "."]);
    workspace.git(&["commit", "--quiet", "--message", "add"]);
    let report = sarif(&workspace.scan(&["--history", "--format", "sarif"]));
    let result = &report["runs"][0]["results"][0];
    assert_eq!(result.get("locations"), None);
    assert!(result["message"]["text"].as_str().unwrap().contains("a.txt:1"));
    let mut scanner = workspace
        .scanner()
        .args(["--format", "github", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    scanner.stdin.take().unwrap().write_all(fake_token().as_bytes()).unwrap();
    let scan = Scan::from(scanner.wait_with_output().unwrap());
    scan.assert(FOUND, "::error title=github-token::A GitHub token (ghp_****) at <stdin>:1\n");
}

#[test]
fn github_annotations_follow_the_severity() {
    let workspace = Workspace::new();
    workspace.write("a,1.txt", format!("{}\n{}notreal123'", fake_token(), "password = '"));
    let expected = "::error file=a%2C1.txt,line=1,title=github-token::A GitHub token (ghp_****)\n\
        ::warning file=a%2C1.txt,line=2,title=quoted-assignment::A quoted value assigned to a name such as `password` (****)\n";
    workspace.scan(&["--format", "github"]).assert(FOUND, expected);
}

#[test]
fn html_is_self_contained_and_escapes_names() {
    let workspace = Workspace::new();
    // Windows does not allow `<` and `>` in names.
    let (name, escaped) = if cfg!(windows) {
        ("a&b.txt", "a&amp;b.txt")
    } else {
        ("<script>alert(1)<script>.txt", "&lt;script&gt;alert(1)")
    };
    workspace.write(name, fake_token());
    let scan = workspace.scan(&["--format", "html"]);
    assert_eq!(scan.code, Some(FOUND));
    assert!(scan.stdout.starts_with("<!doctype html>") && scan.stdout.ends_with("</html>\n"));
    assert!(scan.stdout.contains(escaped), "{scan:?}");
    for unwanted in ["<script", "http://", "https://", "src="] {
        assert!(!scan.stdout.contains(unwanted), "{unwanted}");
    }
    workspace.write(".sieve-scan-allow", "rule github-token\n");
    let clean = workspace.scan(&["--format", "html"]);
    assert_eq!(clean.code, Some(CLEAN));
    assert!(clean.stdout.contains("Nothing was found"));
}
