#![allow(dead_code, reason = "each test binary uses a different part")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, Instant};

static NEXT_ID: AtomicU32 = AtomicU32::new(0);

pub const PATIENCE: Duration = Duration::from_secs(10);
pub const CLEAN: i32 = 0;
pub const FOUND: i32 = 1;
pub const FAILED: i32 = 2;

/// Assembled at run time, so that no complete token exists in the repository.
pub fn fake_token() -> String {
    ["gh", "p_", &"FAKE0".repeat(8)].concat()
}

/// A temporary directory that is removed when the test ends.
pub struct Workspace {
    pub root: PathBuf,
}

impl Workspace {
    pub fn new() -> Self {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let name = format!("sieve-scan-test-{}-{id}", std::process::id());
        let root = std::env::temp_dir().join(name);
        fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    pub fn repository() -> Self {
        let workspace = Self::new();
        workspace.git(&["init", "--quiet"]);
        workspace.git(&["config", "user.name", "Test"]);
        workspace.git(&["config", "user.email", "test@example.invalid"]);
        workspace
    }

    pub fn write(&self, name: &str, content: impl AsRef<[u8]>) -> PathBuf {
        let path = self.root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, content).unwrap();
        path
    }

    pub fn try_git(&self, args: &[&str]) -> Output {
        isolated(Command::new("git"), &self.root).args(args).output().unwrap()
    }

    pub fn git(&self, args: &[&str]) {
        let output = self.try_git(args);
        assert!(output.status.success(), "git {args:?}: {output:?}");
    }

    pub fn scanner(&self) -> Command {
        isolated(Command::new(env!("CARGO_BIN_EXE_sieve-scan")), &self.root)
    }

    pub fn scan(&self, args: &[&str]) -> Scan {
        Scan::from(self.scanner().args(args).output().unwrap())
    }
}

/// Git for Windows runs every hook, so there is nothing to set there.
pub fn make_executable(_path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(_path, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

pub fn wait_until(what: &str, mut condition: impl FnMut() -> bool) {
    let started = Instant::now();
    while !condition() {
        assert!(started.elapsed() < PATIENCE, "timed out waiting until {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// Keeps the developer's git settings, and an enclosing hook, out of the tests.
fn isolated(mut command: Command, directory: &Path) -> Command {
    command
        .current_dir(directory)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
    command
}

#[derive(Debug)]
pub struct Scan {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl Scan {
    #[track_caller]
    pub fn assert(&self, code: i32, stdout: &str) {
        assert_eq!(self.code, Some(code), "{self:?}");
        assert_eq!(self.stdout, stdout, "{self:?}");
    }
}

impl From<Output> for Scan {
    fn from(output: Output) -> Self {
        Self {
            code: output.status.code(),
            stdout: String::from_utf8(output.stdout).unwrap(),
            stderr: String::from_utf8(output.stderr).unwrap(),
        }
    }
}
