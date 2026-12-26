//! What `git_failures.rs` checks with shell scripts, for Windows, where only a real program can
//! stand in for `git`. A copy of this program with the name `git.exe` does that.

#[cfg(windows)]
mod support;

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    let program = std::env::current_exe().unwrap();
    if program.file_stem().is_some_and(|name| name == "git") {
        return fake_git::run(&program);
    }
    checks::silent_commands_are_stopped();
    checks::failing_commands_are_not_reported_as_clean();
    checks::missing_git_is_an_error();
    checks::killing_the_scan_leaves_no_git_process_behind();
}

#[cfg(windows)]
mod fake_git {
    use std::fs::File;
    use std::io::{self, BufRead, Write};
    use std::path::Path;
    use std::time::Duration;

    pub const SILENT_COMMAND: &str = "FAKE_GIT_SILENT";
    pub const FAILING_COMMAND: &str = "FAKE_GIT_FAILING";
    pub const PROCESS_LIST: &str = "pids";
    const FAILURE: i32 = 3;
    const LONGER_THAN_ANY_TEST: Duration = Duration::from_secs(60);

    pub fn run(program: &Path) {
        let mut list =
            File::options().append(true).create(true).open(program.with_file_name(PROCESS_LIST)).unwrap();
        writeln!(list, "{}", std::process::id()).unwrap();

        let command = std::env::args().nth(1).unwrap();
        let is_chosen = |variable| std::env::var(variable).is_ok_and(|name| name == command);
        if is_chosen(SILENT_COMMAND) {
            std::thread::sleep(LONGER_THAN_ANY_TEST);
        } else if is_chosen(FAILING_COMMAND) {
            std::process::exit(FAILURE);
        }
        match command.as_str() {
            "diff" => print!(":000000 100644 0 aaa A\0a.txt\0"),
            "cat-file" => answer_only_the_first_request(),
            _ => {}
        }
    }

    /// The first request is for the settings. Like the real command, it ends with its input.
    fn answer_only_the_first_request() {
        let mut requests = io::stdin().lock().lines();
        if let Some(Ok(name)) = requests.next() {
            println!("{name} missing");
        }
        requests.for_each(drop);
    }
}

#[cfg(windows)]
mod checks {
    use std::fs;
    use std::process::{Command, Stdio};
    use std::time::Instant;

    use super::fake_git::{FAILING_COMMAND, PROCESS_LIST, SILENT_COMMAND};
    use super::support::{FAILED, PATIENCE, Scan, Workspace, wait_until};

    struct FakeGit {
        workspace: Workspace,
    }

    impl FakeGit {
        fn new() -> Self {
            let workspace = Workspace::new();
            let directory = workspace.root.join("bin");
            fs::create_dir(&directory).unwrap();
            fs::copy(std::env::current_exe().unwrap(), directory.join("git.exe")).unwrap();
            Self { workspace }
        }

        fn scanner(&self, mode: &str) -> Command {
            let mut command = self.workspace.scanner();
            let path = std::env::var("PATH").unwrap();
            command.env("PATH", format!("{};{path}", self.workspace.root.join("bin").display()));
            command.args([mode, "--timeout", "1"]);
            command
        }

        fn process_ids(&self) -> Vec<String> {
            let list = fs::read_to_string(self.workspace.root.join("bin").join(PROCESS_LIST));
            list.unwrap_or_default().lines().map(str::to_owned).collect()
        }

        fn is_running(&self) -> bool {
            self.process_ids().iter().any(|id| {
                let filter = format!("PID eq {id}");
                let tasks = Command::new("tasklist").args(["/NH", "/FO", "CSV", "/FI", &filter]).output();
                String::from_utf8_lossy(&tasks.unwrap().stdout).contains(&format!("\"{id}\""))
            })
        }
    }

    pub fn silent_commands_are_stopped() {
        for (mode, command) in [
            ("--staged", "rev-parse"),
            ("--staged", "diff"),
            ("--staged", "cat-file"),
            ("--history", "rev-list"),
            ("--history", "diff-tree"),
        ] {
            let git = FakeGit::new();
            let started = Instant::now();
            let scan = Scan::from(git.scanner(mode).env(SILENT_COMMAND, command).output().unwrap());
            scan.assert(FAILED, "");
            assert!(scan.stderr.contains("did not answer within 1 seconds"), "{command}: {scan:?}");
            assert!(started.elapsed() < PATIENCE, "{command}");
            assert!(!git.is_running(), "{command}");
        }
    }

    pub fn failing_commands_are_not_reported_as_clean() {
        for (mode, command) in [
            ("--staged", "rev-parse"),
            ("--staged", "diff"),
            ("--staged", "cat-file"),
            ("--history", "rev-list"),
            ("--history", "diff-tree"),
        ] {
            let git = FakeGit::new();
            let scan = Scan::from(git.scanner(mode).env(FAILING_COMMAND, command).output().unwrap());
            scan.assert(FAILED, "");
            assert!(scan.stderr.contains("error: git: "), "{command}: {scan:?}");
        }
    }

    pub fn missing_git_is_an_error() {
        let workspace = Workspace::new();
        let output = workspace.scanner().arg("--staged").env("PATH", &workspace.root).output().unwrap();
        let scan = Scan::from(output);
        scan.assert(FAILED, "");
        assert!(scan.stderr.contains("cannot run git"), "{scan:?}");
    }

    pub fn killing_the_scan_leaves_no_git_process_behind() {
        let commands = ["rev-parse", "diff", "cat-file"];
        let git = FakeGit::new();
        let mut scanner = git
            .scanner("--staged")
            .args(["--timeout", "60"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        wait_until("git waits for requests", || git.process_ids().len() == commands.len());
        assert!(git.is_running());
        scanner.kill().unwrap();
        scanner.wait().unwrap();
        wait_until("git has ended", || !git.is_running());
    }
}
