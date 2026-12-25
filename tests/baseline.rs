mod support;

use std::fs;

use support::{CLEAN, FAILED, FOUND, Workspace, fake_token};

const BASELINE: &str = "known.txt";
/// Keeps the baseline itself out of the directory that is scanned.
const PROJECT: &str = "project";

fn password_line(value: &str) -> String {
    format!("password = '{value}'\n")
}

fn accept_current(workspace: &Workspace) {
    let scan = workspace.scan(&["--write-baseline", BASELINE, PROJECT]);
    scan.assert(CLEAN, "");
}

fn check(workspace: &Workspace) -> support::Scan {
    workspace.scan(&["--baseline", BASELINE, PROJECT])
}

#[test]
fn accepted_findings_pass_and_new_ones_do_not() {
    let workspace = Workspace::new();
    workspace.write("project/a.txt", fake_token());
    workspace.scan(&[PROJECT]).assert(FOUND, "a.txt:1: github-token ghp_****\n");
    accept_current(&workspace);
    let accepted = check(&workspace);
    accepted.assert(CLEAN, "");
    assert!(accepted.stderr.contains("accepted: 1"), "{accepted:?}");
    workspace.write("project/b.txt", fake_token());
    check(&workspace).assert(FOUND, "b.txt:1: github-token ghp_****\n");
}

#[test]
fn moving_a_line_keeps_it_accepted_but_changing_the_value_does_not() {
    let workspace = Workspace::new();
    workspace.write("project/a.txt", password_line("notreal123"));
    accept_current(&workspace);
    workspace.write("project/a.txt", format!("\n\n{}", password_line("notreal123")));
    check(&workspace).assert(CLEAN, "");
    workspace.write("project/a.txt", password_line("notreal124"));
    check(&workspace).assert(FOUND, "a.txt:1: quoted-assignment ****\n");
}

#[test]
fn a_different_private_key_in_the_same_file_is_new() {
    let workspace = Workspace::new();
    let key = |body: &str| {
        let (begin, end) = (["-----BEGIN PRIVATE", " KEY-----"], ["-----END PRIVATE", " KEY-----"]);
        format!("{}\n{body}\n{}\n", begin.concat(), end.concat())
    };
    workspace.write("project/key.pem", key("fake-one"));
    accept_current(&workspace);
    check(&workspace).assert(CLEAN, "");
    workspace.write("project/key.pem", key("fake-two"));
    check(&workspace).assert(FOUND, "key.pem:1: private-key ----****\n");
}

#[test]
fn the_file_does_not_contain_the_secret_and_is_salted() {
    let workspace = Workspace::new();
    workspace.write("project/a.txt", password_line("notreal123"));
    accept_current(&workspace);
    let first = fs::read_to_string(workspace.root.join(BASELINE)).unwrap();
    assert!(first.contains("a.txt") && !first.contains("notreal"));
    fs::remove_file(workspace.root.join(BASELINE)).unwrap();
    accept_current(&workspace);
    let second = fs::read_to_string(workspace.root.join(BASELINE)).unwrap();
    assert_ne!(first, second);
}

#[test]
fn updating_keeps_unchanged_lines() {
    let workspace = Workspace::new();
    workspace.write("project/a.txt", password_line("notreal123"));
    accept_current(&workspace);
    let first = fs::read_to_string(workspace.root.join(BASELINE)).unwrap();
    workspace.write("project/b.txt", password_line("notreal123"));
    accept_current(&workspace);
    let second = fs::read_to_string(workspace.root.join(BASELINE)).unwrap();
    let added: Vec<&str> = second.lines().filter(|line| !first.lines().any(|old| old == *line)).collect();
    assert!(added.len() == 1 && added[0].ends_with(" b.txt"), "{second}");
    assert_eq!(second.lines().count(), first.lines().count() + 1);
}

#[test]
fn does_not_overwrite_a_file_that_is_not_a_baseline() {
    let workspace = Workspace::new();
    workspace.write("project/a.txt", "clean");
    let other = workspace.write(BASELINE, "my notes\n");
    workspace.scan(&["--write-baseline", BASELINE, PROJECT]).assert(FAILED, "");
    assert_eq!(fs::read_to_string(other).unwrap(), "my notes\n");
}

#[test]
fn a_missing_or_broken_baseline_is_an_error() {
    let workspace = Workspace::new();
    workspace.write("project/a.txt", fake_token());
    let missing = check(&workspace);
    missing.assert(FAILED, "");
    assert!(missing.stderr.contains(BASELINE), "{missing:?}");
    accept_current(&workspace);
    let path = workspace.root.join(BASELINE);
    let valid = fs::read_to_string(&path).unwrap();
    for broken in ["", "nonsense\n", &format!("{valid}broken line\n"), &valid[..60]] {
        fs::write(&path, broken).unwrap();
        check(&workspace).assert(FAILED, "");
    }
}

#[test]
fn works_with_staged_content_and_history() {
    let workspace = Workspace::repository();
    workspace.write("a.txt", fake_token());
    workspace.git(&["add", "a.txt"]);
    workspace.git(&["commit", "--quiet", "--message", "add"]);
    workspace.scan(&["--history", "--write-baseline", BASELINE]).assert(CLEAN, "");
    workspace.scan(&["--history", "--baseline", BASELINE]).assert(CLEAN, "");
    workspace.write("a.txt", format!("\n{}", fake_token()));
    workspace.git(&["add", "a.txt"]);
    workspace.scan(&["--staged"]).assert(FOUND, "a.txt:2: github-token ghp_****\n");
    workspace.scan(&["--staged", "--baseline", BASELINE]).assert(CLEAN, "");
}

/// Newer rules give some values a more specific name.
#[test]
fn a_baseline_that_uses_an_older_rule_name_still_works() {
    let workspace = Workspace::new();
    let key = ["SG", ".", &"FAKE-0123456".repeat(2)[..22], ".", &"FAKE-0123456".repeat(4)[..43]].concat();
    workspace.write("project/a.txt", password_line(&key));
    accept_current(&workspace);
    let path = workspace.root.join(BASELINE);
    let current = fs::read_to_string(&path).unwrap();
    assert!(current.contains(" sendgrid-key "), "{current}");
    fs::write(&path, current.replace(" sendgrid-key ", " quoted-assignment ")).unwrap();
    check(&workspace).assert(CLEAN, "");
}

#[test]
fn a_reason_and_a_last_day_are_kept_for_each_entry() {
    let workspace = Workspace::new();
    workspace.write("project/a.txt", password_line("notreal123"));
    let args = ["--write-baseline", BASELINE, "--reason", "test server", "--until", "2999-12-31", PROJECT];
    workspace.scan(&args).assert(CLEAN, "");
    let first = fs::read_to_string(workspace.root.join(BASELINE)).unwrap();
    assert!(first.contains("a.txt\n  until 2999-12-31\n  reason test server\n"), "{first}");
    check(&workspace).assert(CLEAN, "");
    // A later entry gets its own note and does not change the first one.
    workspace.write("project/b.txt", password_line("notreal456"));
    accept_current(&workspace);
    let second = fs::read_to_string(workspace.root.join(BASELINE)).unwrap();
    assert_eq!(second.matches("until").count(), 1, "{second}");
    check(&workspace).assert(CLEAN, "");
}

#[test]
fn an_expired_entry_is_reported_until_it_gets_a_new_date() {
    let workspace = Workspace::new();
    workspace.write("project/a.txt", password_line("notreal123"));
    let path = workspace.root.join(BASELINE);
    let accept_until = |date| workspace.scan(&["--write-baseline", BASELINE, "--until", date, PROJECT]);
    accept_until("2999-12-31").assert(CLEAN, "");
    let expired = fs::read_to_string(&path).unwrap().replace("2999-12-31", "2020-01-01");
    fs::write(&path, &expired).unwrap();
    let finding = "a.txt:1: quoted-assignment ****\n";
    let scan = check(&workspace);
    scan.assert(FOUND, finding);
    assert!(scan.stderr.contains("until a date that has passed"), "{scan:?}");
    // Updating without a date must not turn it into a permanent exception.
    workspace.scan(&["--write-baseline", BASELINE, PROJECT]).assert(FOUND, finding);
    assert_eq!(fs::read_to_string(&path).unwrap(), expired);
    accept_until("2999-12-31").assert(CLEAN, "");
    check(&workspace).assert(CLEAN, "");
}
