//! How severe findings are, and which of them fail the scan.

mod support;

use support::{CLEAN, FAILED, FOUND, Workspace, fake_token};

const SETTINGS: &str = ".sieve-scan-allow";
const PASSWORD: &str = concat!("password = '", "notreal123'");
const PASSWORD_FINDING: &str = "a.txt:1: quoted-assignment ****\n";

#[test]
fn only_findings_at_or_above_the_threshold_fail_the_scan() {
    let workspace = Workspace::new();
    workspace.write("a.txt", PASSWORD);
    for level in ["low", "medium"] {
        workspace.scan(&["--fail-on", level]).assert(FOUND, PASSWORD_FINDING);
    }
    for level in ["high", "critical"] {
        workspace.scan(&["--fail-on", level]).assert(CLEAN, PASSWORD_FINDING);
    }
    workspace.write("b.txt", fake_token());
    let scan = workspace.scan(&["--fail-on", "critical"]);
    assert_eq!(scan.code, Some(FOUND));
    assert!(scan.stderr.contains("severity: 1 critical, 1 medium"), "{scan:?}");
}

#[test]
fn an_unknown_severity_is_an_error() {
    let workspace = Workspace::new();
    workspace.scan(&["--fail-on", "terrible"]).assert(FAILED, "");
    workspace.scan(&["--fail-on"]).assert(FAILED, "");
}

#[test]
fn settings_can_change_the_severity_of_a_rule() {
    let workspace = Workspace::new();
    workspace.write("a.txt", PASSWORD);
    workspace.write(SETTINGS, "severity quoted-assignment critical\n");
    workspace.scan(&["--fail-on", "critical"]).assert(FOUND, PASSWORD_FINDING);
    for broken in ["severity quoted-assignment", "severity quoted-assignment bad", "severity no-rule low"] {
        workspace.write(SETTINGS, broken);
        let scan = workspace.scan(&[]);
        scan.assert(FAILED, "");
        assert!(scan.stderr.contains(".sieve-scan-allow:1:"), "{scan:?}");
    }
}

#[test]
fn a_token_with_a_wrong_checksum_is_still_reported_but_not_severe() {
    let workspace = Workspace::new();
    workspace.write("a.txt", ["gh", "p_", &"FAKE00".repeat(6)].concat());
    let finding = "a.txt:1: github-token ghp_****\n";
    let scan = workspace.scan(&[]);
    scan.assert(FOUND, finding);
    assert!(scan.stderr.contains("wrong checksum"), "{scan:?}");
    workspace.scan(&["--fail-on", "medium"]).assert(CLEAN, finding);
}

/// Projects could define any name before the built-in rule of that name existed.
#[test]
fn a_rule_of_the_project_replaces_a_newer_built_in_rule() {
    let workspace = Workspace::new();
    workspace.write(SETTINGS, "define sendgrid-key our-[0-9]{12}\n");
    workspace.write("a.txt", ["our-", "123456789012"].concat());
    workspace.scan(&[]).assert(FOUND, "a.txt:1: sendgrid-key ****\n");
}
