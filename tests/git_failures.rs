//! Replaces `git` with small scripts to check timeouts, broken answers and cleanup.
//! `git_failures_windows.rs` does this where scripts cannot be started as programs.
#![cfg(unix)]

mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};
use std::time::Instant;

use support::{FAILED, PATIENCE, Scan, Workspace, wait_until};

const LIST_ONE_FILE: &str = r"printf ':000000 100644 0 aaa A\0a.txt\0'";

/// Answers the request for the allowlist, then stays silent.
const ONLY_ALLOWLIST: &str = "read -r name; echo \"$name missing\"; exec grep no-such-request";

struct FakeGit {
    workspace: Workspace,
}

impl FakeGit {
    /// The bodies run for `git diff` and `git cat-file`.
    fn new(diff: &str, cat_file: &str) -> Self {
        Self::with_check("exit 0", diff, cat_file)
    }

    /// `check` runs for `git rev-parse`.
    fn with_check(check: &str, diff: &str, cat_file: &str) -> Self {
        let workspace = Workspace::new();
        let script = format!(
            "#!/bin/sh\necho $$ >> \"{}/pids\"\nif [ \"$1\" = rev-parse ]; then\n{check}\nelif [ \"$1\" = diff ]; then\n{diff}\nelse\n{cat_file}\nfi\n",
            workspace.root.display()
        );
        let git = workspace.write("bin/git", script);
        fs::set_permissions(git, fs::Permissions::from_mode(0o755)).unwrap();
        Self { workspace }
    }

    fn scanner(&self) -> Command {
        let path = std::env::var("PATH").unwrap();
        let bin = self.workspace.root.join("bin");
        let mut command = self.workspace.scanner();
        command.args(["--timeout", "1"]).env("PATH", format!("{}:{path}", bin.display()));
        command
    }

    fn scan(&self) -> Scan {
        Scan::from(self.scanner().arg("--staged").output().unwrap())
    }

    /// True if any of the commands that were started is still running.
    fn is_running(&self) -> bool {
        let pids = fs::read_to_string(self.workspace.root.join("pids")).unwrap();
        pids.lines().any(|pid| {
            let output = Command::new("ps").args(["-o", "stat=", "-p", pid]).output().unwrap();
            let state = String::from_utf8(output.stdout).unwrap();
            // A zombie has ended and only waits for its parent to collect it.
            !state.trim().is_empty() && !state.trim().starts_with('Z')
        })
    }
}

fn assert_times_out(git: &FakeGit) {
    let started = Instant::now();
    let scan = git.scan();
    scan.assert(FAILED, "");
    assert!(scan.stderr.contains("did not answer within 1 seconds"), "{scan:?}");
    assert!(started.elapsed() < PATIENCE);
    assert!(!git.is_running());
}

#[test]
fn a_hanging_repository_check_is_stopped() {
    assert_times_out(&FakeGit::with_check("exec sleep 60", "exit 0", "exit 0"));
    assert_times_out(&FakeGit::with_check("exec sleep 60 2>&-", "exit 0", "exit 0"));
}

/// Otherwise the reason would be in the language of the system, and keep its prefix.
#[test]
fn git_is_asked_for_english_messages() {
    let git = FakeGit::with_check("echo \"fatal: locale $LC_ALL\" >&2; exit 1", "exit 0", "exit 0");
    let mut scanner = git.scanner();
    let output = scanner.arg("--staged").env("LC_ALL", "tr_TR.UTF-8").output().unwrap();
    let scan = Scan::from(output);
    scan.assert(FAILED, "");
    assert_eq!(scan.stderr, "error: git: locale C\n");
}

#[test]
fn git_that_ends_early_always_gives_the_same_message() {
    let git = FakeGit::new(LIST_ONE_FILE, "exit 0");
    for _ in 0..20 {
        assert_eq!(git.scan().stderr, "error: git: stopped unexpectedly\n");
    }
}

/// Runs a separate body for each command that `--history` starts.
fn fake_history(rev_list: &str, diff_tree: &str) -> FakeGit {
    let body = format!(
        "case \"$1\" in\nrev-list) {rev_list} ;;\ndiff-tree) {diff_tree} ;;\n*) {ONLY_ALLOWLIST} ;;\nesac"
    );
    FakeGit::new("exit 1", &body)
}

fn scan_history(git: &FakeGit) -> Scan {
    Scan::from(git.scanner().arg("--history").output().unwrap())
}

#[test]
fn a_hanging_history_command_is_stopped() {
    let wait_for_input = "exec grep no-such-request";
    for git in [
        fake_history("exec sleep 60", wait_for_input),
        fake_history("exit 0", "exec sleep 60"),
        fake_history("exit 0", "exec sleep 60 >&-"),
    ] {
        let scan = scan_history(&git);
        scan.assert(FAILED, "");
        assert!(scan.stderr.contains("did not answer within 1 seconds"), "{scan:?}");
        assert!(!git.is_running());
    }
}

#[test]
fn a_history_list_that_fails_is_not_reported_as_clean() {
    for git in [fake_history("exit 3", "exit 0"), fake_history("exit 0", "exit 3")] {
        let scan = scan_history(&git);
        scan.assert(FAILED, "");
        assert!(scan.stderr.contains("command failed"), "{scan:?}");
    }
}

#[test]
fn a_hanging_list_command_is_stopped() {
    assert_times_out(&FakeGit::new("exec sleep 60", ONLY_ALLOWLIST));
}

#[test]
fn a_list_command_that_never_exits_is_stopped() {
    assert_times_out(&FakeGit::new("exec sleep 60 >&-", ONLY_ALLOWLIST));
}

#[test]
fn a_hanging_content_command_is_stopped() {
    assert_times_out(&FakeGit::new(LIST_ONE_FILE, "exec sleep 60"));
}

#[test]
fn broken_answers_are_errors() {
    for (diff, cat_file) in [
        ("echo garbage", ONLY_ALLOWLIST),
        ("exit 3", ONLY_ALLOWLIST),
        (LIST_ONE_FILE, "exit 0"),
        (LIST_ONE_FILE, "read -r request; echo garbage"),
        (LIST_ONE_FILE, "read -r request; echo 'aaa blob 100'; echo cut"),
    ] {
        let scan = FakeGit::new(diff, cat_file).scan();
        scan.assert(FAILED, "");
        assert!(scan.stderr.contains("error: "), "{scan:?}");
    }
}

#[test]
fn missing_git_is_an_error() {
    let workspace = Workspace::new();
    let output = workspace.scanner().arg("--staged").env("PATH", &workspace.root).output().unwrap();
    let scan = Scan::from(output);
    scan.assert(FAILED, "");
    assert!(scan.stderr.contains("cannot run git"), "{scan:?}");
}

#[test]
fn killing_the_scan_leaves_no_git_process_behind() {
    // Reads requests and keeps its output open like the real command, but never answers.
    let git = FakeGit::new(LIST_ONE_FILE, "echo ready > \"$0.ready\"; exec grep no-such-request");
    let mut scanner = git
        .scanner()
        .args(["--staged", "--timeout", "60"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let ready = git.workspace.root.join("bin/git.ready");
    wait_until("git waits for requests", || ready.exists());
    assert!(git.is_running());
    scanner.kill().unwrap();
    scanner.wait().unwrap();
    wait_until("git has ended", || !git.is_running());
}
