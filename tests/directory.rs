mod support;

use std::fs;
use std::process::Stdio;
use std::time::Instant;

use support::{CLEAN, FAILED, FOUND, PATIENCE, Scan, Workspace, fake_token};

const LIMIT: usize = 5 * 1024 * 1024;

#[test]
fn clean_directory_exits_with_zero() {
    let workspace = Workspace::new();
    workspace.write("src/main.rs", "fn main() {}\n");
    let scan = workspace.scan(&[]);
    scan.assert(CLEAN, "");
    assert!(scan.stderr.contains("files scanned: 1"));
    assert!(!scan.stderr.contains("hint: "));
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
    workspace.write("inline.txt", format!("{token} // sieve-scan:allow"));
    workspace.write("rule.txt", format!("password = '{}'", "notreal123"));
    workspace.write("real.txt", &token);
    workspace.write(".sieve-scan-allow", "path fixtures/\nrule quoted-assignment\n");
    workspace.scan(&[]).assert(FOUND, "real.txt:1: github-token ghp_****\n");
}

#[test]
fn broken_allowlist_stops_the_scan() {
    let workspace = Workspace::new();
    workspace.write("real.txt", fake_token());
    workspace.write(".sieve-scan-allow", "rule no-such-rule\n");
    let scan = workspace.scan(&[]);
    scan.assert(FAILED, "");
    assert!(scan.stderr.contains(".sieve-scan-allow:1: unknown rule"));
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
fn ignores_git_data() {
    let workspace = Workspace::new();
    workspace.write(".git/config", fake_token());
    workspace.scan(&[]).assert(CLEAN, "");
}

#[cfg(unix)]
#[test]
fn ignores_symlinks_and_pipes() {
    use std::os::unix::fs::symlink;
    let workspace = Workspace::new();
    let outside = Workspace::new();
    let target = outside.write("secret.txt", fake_token());
    symlink(target, workspace.root.join("link.txt")).unwrap();
    symlink(&workspace.root, workspace.root.join("loop")).unwrap();
    let pipe = workspace.root.join("pipe");
    make_pipe(&pipe);
    workspace.scan(&[]).assert(CLEAN, "");
}

#[cfg(unix)]
#[test]
fn an_allowlist_that_is_a_pipe_fails_instead_of_blocking() {
    let workspace = Workspace::new();
    make_pipe(&workspace.root.join(".sieve-scan-allow"));
    let mut scanner = workspace.scanner().stderr(Stdio::piped()).spawn().unwrap();
    let mut ended = false;
    let started = Instant::now();
    while !ended && started.elapsed() < PATIENCE {
        ended = scanner.try_wait().unwrap().is_some();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    scanner.kill().unwrap();
    let scan = Scan::from(scanner.wait_with_output().unwrap());
    scan.assert(FAILED, "");
    assert!(scan.stderr.contains("not a regular file"), "{scan:?}");
}

/// Comparing every value with every other one would take minutes here.
#[test]
fn a_huge_line_full_of_values_is_scanned_quickly() {
    let workspace = Workspace::new();
    let assignment = ["password=\"", "a1b2c3d4", "\" "].concat();
    let count = LIMIT / 2 / assignment.len();
    workspace.write("line.txt", assignment.repeat(count));
    let started = Instant::now();
    let scan = workspace.scan(&[]);
    assert_eq!(scan.code, Some(FOUND));
    assert_eq!(scan.stdout.lines().count(), count);
    assert!(started.elapsed() < PATIENCE, "took {:?}", started.elapsed());
}

#[cfg(unix)]
fn make_pipe(path: &std::path::Path) {
    assert!(std::process::Command::new("mkfifo").arg(path).status().unwrap().success());
}

/// Another program can keep a file for itself on Windows.
#[cfg(windows)]
#[test]
fn a_file_in_use_is_not_reported_as_clean() {
    use std::os::windows::fs::OpenOptionsExt;
    const SHARED_WITH_NOBODY: u32 = 0;
    let workspace = Workspace::new();
    let path = workspace.write("locked.txt", "text");
    let _locked = fs::File::options().read(true).share_mode(SHARED_WITH_NOBODY).open(path).unwrap();
    let scan = workspace.scan(&[]);
    scan.assert(FAILED, "");
    assert!(scan.stderr.contains("could not read locked.txt"), "{scan:?}");
}

#[cfg(unix)]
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

#[cfg(unix)]
fn set_mode(path: &std::path::Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

#[test]
fn prints_its_version() {
    let expected = concat!("sieve-scan ", env!("CARGO_PKG_VERSION"), "\n");
    for option in ["--version", "-V"] {
        Workspace::new().scan(&[option]).assert(CLEAN, expected);
    }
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
fn a_reader_that_stops_early_does_not_change_the_result() {
    let workspace = Workspace::new();
    let clean = scan_with_closed_output(&workspace, &["--help"]);
    assert_eq!((clean.code, clean.stderr.as_str()), (Some(CLEAN), ""));
    workspace.write("a.txt", fake_token());
    let found = scan_with_closed_output(&workspace, &[]);
    assert_eq!(found.code, Some(FOUND));
    assert!(!found.stderr.contains("error"), "{found:?}");
}

fn scan_with_closed_output(workspace: &Workspace, args: &[&str]) -> Scan {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let output = workspace.scanner().args(args).stdout(writer).stderr(Stdio::piped()).output();
    Scan::from(output.unwrap())
}

/// `/dev/full` exists only on Linux.
#[cfg(target_os = "linux")]
#[test]
fn a_full_disk_is_still_an_error() {
    let workspace = Workspace::new();
    workspace.write("a.txt", fake_token());
    let full = fs::File::create("/dev/full").unwrap();
    let output = workspace.scanner().stdout(full).stderr(Stdio::piped()).output();
    let scan = Scan::from(output.unwrap());
    assert_eq!(scan.code, Some(FAILED));
    assert!(scan.stderr.contains("cannot write the report"), "{scan:?}");
}

#[test]
fn a_repeated_value_is_pointed_out_without_showing_it() {
    let workspace = Workspace::new();
    for name in ["a.txt", "b.txt", "c.txt"] {
        workspace.write(name, ["password = '", "notreal123'"].concat());
    }
    let scan = workspace.scan(&[]);
    assert!(scan.stderr.contains("same value in 3 places, 3 files: a.txt:1, b.txt:1, c.txt:1\n"), "{scan:?}");
    assert!(!scan.stderr.contains("notreal"), "{scan:?}");
}
