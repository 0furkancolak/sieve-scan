//! Replaces `git` with small scripts to check timeouts, broken answers and cleanup.

mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use support::{FAILED, Scan, Workspace};

const PATIENCE: Duration = Duration::from_secs(10);
const LIST_ONE_FILE: &str = r"printf ':000000 100644 0 aaa A\0a.txt\0'";

/// Answers the request for the allowlist, then stays silent.
const ONLY_ALLOWLIST: &str = "read -r name; echo \"$name missing\"; exec grep no-such-request";

struct FakeGit {
    workspace: Workspace,
}

impl FakeGit {
    /// The bodies run for `git diff` and `git cat-file`.
    fn new(diff: &str, cat_file: &str) -> Self {
        let workspace = Workspace::new();
        let script = format!(
            "#!/bin/sh\necho $$ > \"{}/pid\"\nif [ \"$1\" = diff ]; then\n{diff}\nelse\n{cat_file}\nfi\n",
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
        command.args(["--staged", "--timeout", "1"]).env("PATH", format!("{}:{path}", bin.display()));
        command
    }

    fn scan(&self) -> Scan {
        Scan::from(self.scanner().output().unwrap())
    }

    fn pid(&self) -> Option<String> {
        let pid = fs::read_to_string(self.workspace.root.join("pid")).ok()?;
        pid.strip_suffix('\n').map(str::to_owned)
    }

    fn is_running(&self) -> bool {
        let pid = self.pid().unwrap();
        let output = Command::new("ps").args(["-o", "stat=", "-p", &pid]).output().unwrap();
        let state = String::from_utf8(output.stdout).unwrap();
        // A zombie has ended and only waits for its parent to collect it.
        !state.trim().is_empty() && !state.trim().starts_with('Z')
    }
}

fn wait_until(what: &str, condition: impl Fn() -> bool) {
    let started = Instant::now();
    while !condition() {
        assert!(started.elapsed() < PATIENCE, "timed out waiting until {what}");
        thread::sleep(Duration::from_millis(10));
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
    let mut scanner =
        git.scanner().args(["--timeout", "60"]).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    let ready = git.workspace.root.join("bin/git.ready");
    wait_until("git waits for requests", || ready.exists());
    assert!(git.is_running());
    scanner.kill().unwrap();
    scanner.wait().unwrap();
    wait_until("git has ended", || !git.is_running());
}
