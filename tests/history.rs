mod support;

use std::fs;

use support::{CLEAN, FAILED, FOUND, Workspace, fake_token};

const FINDING: &str = "a.txt:1: github-token ghp_****\n";

fn commit(workspace: &Workspace, message: &str) -> String {
    workspace.git(&["add", "--all"]);
    workspace.git(&["commit", "--quiet", "--message", message]);
    head(workspace)
}

fn head(workspace: &Workspace) -> String {
    let output = workspace.try_git(&["rev-parse", "HEAD"]);
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn finding(commit: &str, rest: &str) -> String {
    format!("{}:{rest}", &commit[..12])
}

#[test]
fn finds_a_secret_that_was_removed_later() {
    let workspace = Workspace::repository();
    workspace.write("a.txt", fake_token());
    let first = commit(&workspace, "add");
    workspace.write("a.txt", "clean");
    commit(&workspace, "clean");
    workspace.scan(&[]).assert(CLEAN, "");
    let scan = workspace.scan(&["--history"]);
    scan.assert(FOUND, &finding(&first, FINDING));
    assert!(scan.stderr.contains("files scanned: 2"), "{scan:?}");
}

#[test]
fn the_same_content_is_scanned_once() {
    let workspace = Workspace::repository();
    workspace.write("a.txt", fake_token());
    let first = commit(&workspace, "add");
    workspace.git(&["mv", "a.txt", "b.txt"]);
    commit(&workspace, "move");
    let scan = workspace.scan(&["--history"]);
    scan.assert(FOUND, &finding(&first, FINDING));
    assert!(scan.stderr.contains("files scanned: 1"), "{scan:?}");
}

#[test]
fn an_unchanged_secret_is_reported_only_where_it_first_appeared() {
    let workspace = Workspace::repository();
    workspace.write("a.txt", fake_token());
    let first = commit(&workspace, "add");
    for number in 0..3 {
        workspace.write("a.txt", format!("{}\n{number}", fake_token()));
        commit(&workspace, "edit another line");
    }
    workspace.scan(&["--history"]).assert(FOUND, &finding(&first, FINDING));
}

#[test]
fn content_allowed_under_one_path_is_still_found_under_another() {
    let workspace = Workspace::repository();
    workspace.write(".sieve-scan-allow", "path fixtures/\n");
    workspace.write("fixtures/a.txt", fake_token());
    commit(&workspace, "allowed");
    workspace.write("a.txt", fake_token());
    let second = commit(&workspace, "not allowed");
    workspace.scan(&["--history"]).assert(FOUND, &finding(&second, FINDING));
}

#[test]
fn covers_other_branches_and_content_created_by_a_merge() {
    let workspace = Workspace::repository();
    workspace.write("base.txt", "base");
    commit(&workspace, "base");
    workspace.git(&["checkout", "--quiet", "-b", "side"]);
    workspace.write("base.txt", "side");
    commit(&workspace, "side");
    workspace.git(&["checkout", "--quiet", "-b", "other", "HEAD~1"]);
    workspace.write("base.txt", "other");
    commit(&workspace, "other");
    assert!(!workspace.try_git(&["merge", "side"]).status.success());
    workspace.write("base.txt", fake_token());
    let merge = commit(&workspace, "merge");
    workspace.git(&["checkout", "--quiet", "side"]);
    let expected = finding(&merge, "base.txt:1: github-token ghp_****\n");
    workspace.scan(&["--history"]).assert(FOUND, &expected);
}

#[test]
fn since_limits_the_scan_to_newer_commits() {
    let workspace = Workspace::repository();
    workspace.write("old.txt", fake_token());
    let old = commit(&workspace, "old");
    workspace.scan(&["--history", "--since", "HEAD"]).assert(CLEAN, "");
    workspace.write("a.txt", format!("{}1", fake_token()));
    let new = commit(&workspace, "new");
    workspace.scan(&["--history", "--since", &old]).assert(FOUND, &finding(&new, FINDING));
    for unknown in ["no-such-commit", "--all", ""] {
        let scan = workspace.scan(&["--history", "--since", unknown]);
        scan.assert(FAILED, "");
        assert!(scan.stderr.contains("unknown commit"), "{scan:?}");
    }
}

#[test]
fn an_empty_repository_is_clean_and_no_repository_is_an_error() {
    Workspace::repository().scan(&["--history"]).assert(CLEAN, "");
    let outside = Workspace::new().scan(&["--history"]);
    outside.assert(FAILED, "");
    assert!(outside.stderr.starts_with("error: git: not a git repository"), "{outside:?}");
}

#[test]
fn a_damaged_history_is_an_error() {
    let workspace = Workspace::repository();
    workspace.write("a.txt", "one");
    let first = commit(&workspace, "one");
    workspace.write("a.txt", "two");
    commit(&workspace, "two");
    fs::remove_file(workspace.root.join(".git/objects").join(&first[..2]).join(&first[2..])).unwrap();
    workspace.scan(&["--history"]).assert(FAILED, "");
}

#[test]
fn paths_are_relative_to_the_repository_from_a_subdirectory() {
    let workspace = Workspace::repository();
    workspace.write("a.txt", fake_token());
    workspace.write("sub/b.txt", "clean");
    let first = commit(&workspace, "add");
    let output = workspace.scanner().arg("--history").current_dir(workspace.root.join("sub")).output();
    support::Scan::from(output.unwrap()).assert(FOUND, &finding(&first, FINDING));
}

#[test]
fn a_shallow_clone_is_reported_as_incomplete() {
    let origin = Workspace::repository();
    origin.write("a.txt", fake_token());
    commit(&origin, "add");
    origin.write("a.txt", "clean");
    commit(&origin, "clean");
    let clone = Workspace::new();
    let path = origin.root.to_str().unwrap();
    let url =
        if cfg!(windows) { format!("file:///{}", path.replace('\\', "/")) } else { format!("file://{path}") };
    clone.git(&["clone", "--quiet", "--depth", "1", &url, "."]);
    let scan = clone.scan(&["--history"]);
    scan.assert(CLEAN, "");
    assert!(scan.stderr.contains("warning: this is a shallow clone"), "{scan:?}");
    let json = clone.scan(&["--history", "--format", "json"]);
    assert!(json.stdout.contains("shallow clone"), "{json:?}");
}
