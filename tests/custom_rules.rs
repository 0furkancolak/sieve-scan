mod support;

use support::{CLEAN, FAILED, FOUND, Workspace, fake_token};

const SETTINGS: &str = ".sieve-scan-allow";

fn acme_key() -> String {
    ["ACME", "-1234", "-5678"].concat()
}

#[test]
fn reports_values_found_by_a_custom_rule() {
    let workspace = Workspace::repository();
    workspace.write(SETTINGS, "define acme-key \\bACME-\\d{4}-\\d{4}\\b\n");
    workspace.write("a.txt", format!("id {}\n", acme_key()));
    workspace.scan(&[]).assert(FOUND, "a.txt:1: acme-key ****\n");
    workspace.git(&["add", "."]);
    workspace.scan(&["--staged"]).assert(FOUND, "a.txt:1: acme-key ****\n");
}

#[test]
fn a_group_selects_the_secret_part() {
    let workspace = Workspace::new();
    workspace.write(SETTINGS, "define acme-login login=(\\S{24})\n");
    workspace.write("a.txt", format!("login={}\n", "abcd".repeat(6)));
    workspace.scan(&[]).assert(FOUND, "a.txt:1: acme-login abcd****\n");
}

#[test]
fn custom_rules_go_first_and_can_be_allowed() {
    let workspace = Workspace::new();
    workspace.write("a.txt", fake_token());
    let rule = "define our-token gh[p]_\\w+\n";
    workspace.write(SETTINGS, rule);
    workspace.scan(&[]).assert(FOUND, "a.txt:1: our-token ghp_****\n");
    workspace.write(SETTINGS, format!("rule our-token\n{rule}"));
    workspace.scan(&[]).assert(CLEAN, "");
}

#[test]
fn invalid_rules_stop_the_scan() {
    let workspace = Workspace::new();
    for (rule, reason) in [
        ("define acme-key", "expected `define"),
        ("define acme-key (", "invalid pattern"),
        ("define acme-key a*", "empty text"),
        ("define Acme_Key abc", "lower case"),
        ("define jwt abc", "already exists"),
        ("define a-b abc\ndefine a-b abd", "already exists"),
        ("define acme-key \\w{1000}{1000}", "invalid pattern"),
    ] {
        workspace.write(SETTINGS, rule);
        let scan = workspace.scan(&[]);
        scan.assert(FAILED, "");
        assert!(scan.stderr.contains(reason), "{rule}: {scan:?}");
    }
}
