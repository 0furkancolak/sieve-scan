mod support;

use std::fs;
use std::os::unix::fs::symlink;
use std::process::{Command, Stdio};

use support::{CLEAN, FAILED, FOUND, Scan, Workspace, fake_token};

const LIMIT: usize = 5 * 1024 * 1024;

#[test]
fn clean_directory_exits_with_zero() {
    let workspace = Workspace::new();
    workspace.write("src/main.rs", "fn main() {}\n");
    let scan = workspace.scan(&[]);
    scan.assert(CLEAN, "");
    assert!(scan.stderr.contains("files scanned: 1"));
}

#[test]
fn reports_findings_in_order_without_the_secret() {
    let workspace = Workspace::new();
    workspace.write("b/deep/config", format!("\n\n{}\n", fake_token()));
    workspace.write(".env", format!("DB_PASSWORD={}\n", "notreal123"));
    let scan = workspace.scan(&["."]);
    scan.assert(FOUND, ".env:1: unquoted-assignment ****\nb/deep/config:3: github-token ghp_****\n");
    let output = scan.stdout + &scan.stderr;
    assert!(!output.contains("notreal") && !output.contains("FAKE"));
}

#[test]
fn allowlist_works_by_path_rule_and_inline_comment() {
    let workspace = Workspace::new();
    let token = fake_token();
    workspace.write("fixtures/a/b.txt", &token);
    workspace.write("inline.txt", format!("{token} // secret-scan:allow"));
    workspace.write("rule.txt", format!("password = '{}'", "notreal123"));
    workspace.write("real.txt", &token);
    workspace.write(".secret-scan-allow", "path fixtures/\nrule quoted-assignment\n");
    workspace.scan(&[]).assert(FOUND, "real.txt:1: github-token ghp_****\n");
}

#[test]
fn broken_allowlist_stops_the_scan() {
    let workspace = Workspace::new();
    workspace.write("real.txt", fake_token());
    workspace.write(".secret-scan-allow", "rule no-such-rule\n");
    let scan = workspace.scan(&[]);
    scan.assert(FAILED, "");
    assert!(scan.stderr.contains(".secret-scan-allow:1: unknown rule"));
}

#[test]
fn skips_binary_and_oversized_files_and_says_so() {
    let workspace = Workspace::new();
    workspace.write("binary", format!("\0{}", fake_token()));
    workspace.write("large.txt", format!("{}{}", fake_token(), " ".repeat(LIMIT)));
    let scan = workspace.scan(&[]);
    scan.assert(CLEAN, "");
    assert!(scan.stderr.contains("warning: skipped large.txt"));
    assert!(scan.stderr.contains("1 binary, 1 too large"));
}

#[test]
fn ignores_git_data_symlinks_and_pipes() {
    let workspace = Workspace::new();
    let outside = Workspace::new();
    let target = outside.write("secret.txt", fake_token());
    workspace.write(".git/config", fake_token());
    symlink(target, workspace.root.join("link.txt")).unwrap();
    symlink(&workspace.root, workspace.root.join("loop")).unwrap();
    let pipe = workspace.root.join("pipe");
    assert!(Command::new("mkfifo").arg(pipe).status().unwrap().success());
    workspace.scan(&[]).assert(CLEAN, "");
}

#[test]
fn a_file_that_cannot_be_read_is_not_reported_as_clean() {
    let workspace = Workspace::new();
    // Permissions do not stop root, so the result is checked only for other users.
    workspace.write("locked/a.txt", "text");
    let locked = workspace.root.join("locked");
    set_mode(&locked, 0o000);
    let unreadable = fs::read_dir(&locked).is_err();
    let scan = workspace.scan(&[]);
    set_mode(&locked, 0o755);
    if unreadable {
        scan.assert(FAILED, "");
        assert!(scan.stderr.contains("could not read locked"));
    }
}

fn set_mode(path: &std::path::Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

#[test]
fn missing_directory_and_unknown_option_fail() {
    let workspace = Workspace::new();
    let missing = workspace.scan(&["missing"]);
    missing.assert(FAILED, "");
    assert!(missing.stderr.contains("cannot scan missing"));
    workspace.scan(&["--no-such-option"]).assert(FAILED, "");
}

#[test]
fn closed_output_is_an_error_and_not_a_crash() {
    let workspace = Workspace::new();
    workspace.write("a.txt", fake_token());
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let output = workspace.scanner().stdout(writer).stderr(Stdio::piped()).output().unwrap();
    let scan = Scan::from(output);
    assert_eq!(scan.code, Some(FAILED));
    assert!(scan.stderr.contains("cannot write the report"));
}
