mod support;

use std::fs;

use support::{CLEAN, FAILED, FOUND, Workspace, fake_token};

const FINDING: &str = "a.txt:1: github-token ghp_****\n";
const LIMIT: usize = 5 * 1024 * 1024;

#[test]
fn works_before_the_first_commit() {
    let workspace = Workspace::repository();
    workspace.write("a.txt", fake_token());
    workspace.scan(&["--staged"]).assert(CLEAN, "");
    workspace.git(&["add", "a.txt"]);
    workspace.scan(&["--staged"]).assert(FOUND, FINDING);
}

#[test]
fn reads_the_index_and_not_the_working_tree() {
    let workspace = Workspace::repository();
    workspace.write("a.txt", fake_token());
    workspace.write("b.txt", "clean");
    workspace.git(&["add", "."]);
    workspace.write("a.txt", "cleaned but not staged");
    workspace.write("b.txt", fake_token());
    workspace.scan(&["--staged"]).assert(FOUND, FINDING);
    fs::remove_file(workspace.root.join("a.txt")).unwrap();
    workspace.scan(&["--staged"]).assert(FOUND, FINDING);
}

#[test]
fn ignores_files_that_are_not_part_of_the_commit() {
    let workspace = Workspace::repository();
    workspace.write("old.txt", fake_token());
    workspace.write("deleted.txt", fake_token());
    workspace.git(&["add", "."]);
    workspace.git(&["commit", "--quiet", "-m", "first"]);
    workspace.git(&["rm", "--quiet", "deleted.txt"]);
    workspace.write("new.txt", "clean");
    workspace.git(&["add", "new.txt"]);
    let scan = workspace.scan(&["--staged"]);
    scan.assert(CLEAN, "");
    assert!(scan.stderr.contains("files scanned: 1"));
}

#[test]
fn paths_are_relative_to_the_repository_from_a_subdirectory() {
    let workspace = Workspace::repository();
    workspace.write("a.txt", fake_token());
    workspace.write("sub/ş b.txt", fake_token());
    workspace.git(&["add", "."]);
    let output =
        workspace.scanner().arg("--staged").current_dir(workspace.root.join("sub")).output().unwrap();
    let expected = format!("{FINDING}sub/ş b.txt:1: github-token ghp_****\n");
    support::Scan::from(output).assert(FOUND, &expected);
}

#[test]
fn allowlist_counts_only_when_it_is_staged() {
    let workspace = Workspace::repository();
    workspace.write("a.txt", fake_token());
    workspace.git(&["add", "a.txt"]);
    workspace.write(".sieve-scan-allow", "path a.txt\n");
    workspace.scan(&["--staged"]).assert(FOUND, FINDING);
    workspace.git(&["add", ".sieve-scan-allow"]);
    workspace.scan(&["--staged"]).assert(CLEAN, "");
}

#[test]
fn a_small_size_limit_does_not_apply_to_the_settings() {
    let workspace = Workspace::repository();
    workspace.write("a.txt", fake_token());
    workspace.write(".sieve-scan-allow", "path a.txt\n");
    workspace.git(&["add", "."]);
    workspace.scan(&["--staged", "--max-size", "1"]).assert(CLEAN, "");
}

#[test]
fn continues_after_binary_and_oversized_files() {
    let workspace = Workspace::repository();
    workspace.write("1-large.txt", " ".repeat(LIMIT + 1));
    workspace.write("2-binary", "\0\0");
    workspace.write("a.txt", fake_token());
    workspace.git(&["add", "."]);
    let scan = workspace.scan(&["--staged"]);
    scan.assert(FOUND, FINDING);
    assert!(scan.stderr.contains("1 binary, 1 too large"));
}

#[test]
fn outside_a_repository_it_fails() {
    let workspace = Workspace::new();
    // Repeated, because the message used to depend on which process was faster.
    for _ in 0..20 {
        let scan = workspace.scan(&["--staged"]);
        scan.assert(FAILED, "");
        assert_eq!(scan.stderr.lines().count(), 1, "{scan:?}");
        assert!(scan.stderr.starts_with("error: git: not a git repository"), "{scan:?}");
    }
}

#[test]
fn a_damaged_object_database_is_an_error() {
    let workspace = Workspace::repository();
    workspace.write("a.txt", fake_token());
    workspace.git(&["add", "a.txt"]);
    fs::remove_dir_all(workspace.root.join(".git/objects")).unwrap();
    fs::create_dir(workspace.root.join(".git/objects")).unwrap();
    let scan = workspace.scan(&["--staged"]);
    scan.assert(FAILED, "");
    assert!(scan.stderr.contains("a.txt is missing"), "{scan:?}");
}

#[test]
fn the_documented_hook_blocks_a_commit_until_it_is_clean() {
    let workspace = Workspace::repository();
    install_hook(&workspace);
    workspace.write("a.txt", fake_token());
    workspace.git(&["add", "a.txt"]);
    let blocked = workspace.try_git(&["commit", "-m", "blocked"]);
    assert_eq!(blocked.status.code(), Some(1), "{blocked:?}");
    let message = String::from_utf8(blocked.stderr).unwrap();
    let hints = message.lines().filter(|line| line.starts_with("hint: "));
    assert_eq!(hints.count(), 1, "{message}");
    assert!(message.contains("sieve-scan:allow") && message.contains(".sieve-scan-allow"));
    workspace.write("a.txt", "clean");
    // `commit -a` stages into a temporary index, which the hook must also see.
    workspace.git(&["commit", "--quiet", "-a", "-m", "clean"]);
    workspace.write("a.txt", fake_token());
    let blocked = workspace.try_git(&["commit", "-a", "-m", "blocked"]);
    assert_eq!(blocked.status.code(), Some(1), "{blocked:?}");
}

fn install_hook(workspace: &Workspace) {
    use std::os::unix::fs::PermissionsExt;
    let program = env!("CARGO_BIN_EXE_sieve-scan");
    let script = format!("#!/bin/sh\nexec '{program}' --staged\n");
    let hook = workspace.write(".git/hooks/pre-commit", script);
    fs::set_permissions(hook, fs::Permissions::from_mode(0o755)).unwrap();
}
