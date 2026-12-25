//! `--diff`, `--staged --added-only` and commit messages.

mod support;

use support::{CLEAN, FAILED, FOUND, Workspace, fake_token};

const TOKEN: &str = "github-token ghp_****\n";

fn commit(workspace: &Workspace, message: &str) {
    workspace.git(&["add", "--all"]);
    workspace.git(&["commit", "--quiet", "--allow-empty", "--message", message]);
}

fn other_token() -> String {
    format!("{}2", fake_token())
}

/// A repository whose first commit already contains a token.
fn old_project() -> Workspace {
    let workspace = Workspace::repository();
    workspace.git(&["checkout", "--quiet", "-b", "main"]);
    workspace.write("a.txt", format!("{}\n", fake_token()));
    commit(&workspace, "old");
    workspace
}

#[test]
fn added_only_ignores_what_the_file_already_had() {
    let workspace = old_project();
    workspace.write("a.txt", format!("new line\n{}\n", fake_token()));
    workspace.git(&["add", "."]);
    workspace.scan(&["--staged"]).assert(FOUND, &format!("a.txt:2: {TOKEN}"));
    workspace.scan(&["--staged", "--added-only"]).assert(CLEAN, "");
    workspace.write("a.txt", format!("{}\n{}\n", fake_token(), other_token()));
    workspace.git(&["add", "."]);
    workspace.scan(&["--staged", "--added-only"]).assert(FOUND, &format!("a.txt:2: {TOKEN}"));
}

#[test]
fn a_renamed_file_is_compared_with_its_old_content() {
    let workspace = old_project();
    workspace.git(&["mv", "a.txt", "b.txt"]);
    workspace.scan(&["--staged"]).assert(FOUND, &format!("b.txt:1: {TOKEN}"));
    workspace.scan(&["--staged", "--added-only"]).assert(CLEAN, "");
}

#[test]
fn diff_reports_only_what_the_branch_added() {
    let workspace = old_project();
    workspace.git(&["checkout", "--quiet", "-b", "feature"]);
    workspace.scan(&["--diff", "main"]).assert(CLEAN, "");
    workspace.write("a.txt", format!("{}\n{}\n", fake_token(), other_token()));
    commit(&workspace, "feature");
    // Later work on the base is not a change of this branch.
    workspace.git(&["checkout", "--quiet", "main"]);
    workspace.write("main.txt", other_token());
    commit(&workspace, "main goes on");
    workspace.git(&["checkout", "--quiet", "feature"]);
    workspace.write("not-committed.txt", other_token());
    let expected = format!("a.txt:2: {TOKEN}");
    workspace.scan(&["--diff", "main"]).assert(FOUND, &expected);
    workspace.scan(&["--diff", "HEAD"]).assert(CLEAN, "");
}

#[test]
fn diff_needs_a_commit_with_common_history() {
    let workspace = old_project();
    for unknown in ["no-such-branch", "--all", ""] {
        let scan = workspace.scan(&["--diff", unknown]);
        scan.assert(FAILED, "");
        assert!(scan.stderr.contains("unknown commit"), "{scan:?}");
    }
    workspace.git(&["checkout", "--quiet", "--orphan", "unrelated"]);
    commit(&workspace, "unrelated");
    workspace.scan(&["--diff", "main"]).assert(FAILED, "");
}

#[test]
fn history_covers_commit_messages_even_without_changes() {
    let workspace = Workspace::repository();
    workspace.write("a.txt", "clean");
    commit(&workspace, "first");
    commit(&workspace, &format!("empty commit\n\nused {}", fake_token()));
    let scan = workspace.scan(&["--history"]);
    assert_eq!(scan.code, Some(FOUND), "{scan:?}");
    assert!(scan.stdout.ends_with(&format!(":<commit message>:3: {TOKEN}")), "{scan:?}");
    assert!(scan.stderr.contains("files scanned: 1"), "{scan:?}");
    workspace.scan(&["--history", "--since", "HEAD"]).assert(CLEAN, "");
    workspace.write(".sieve-scan-allow", "path <commit message>\n");
    workspace.git(&["add", "."]);
    workspace.scan(&["--history"]).assert(CLEAN, "");
}

#[test]
fn history_covers_the_message_of_a_merge() {
    let workspace = old_project();
    workspace.git(&["checkout", "--quiet", "-b", "side"]);
    workspace.write("b.txt", "b");
    commit(&workspace, "side");
    workspace.git(&["checkout", "--quiet", "main"]);
    workspace.git(&["merge", "--quiet", "--no-ff", "--message", &other_token(), "side"]);
    let scan = workspace.scan(&["--history"]);
    assert!(scan.stdout.contains(&format!(":<commit message>:1: {TOKEN}")), "{scan:?}");
}
