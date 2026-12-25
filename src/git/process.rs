use std::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use crate::error::ScanError;

const EXIT_POLL_INTERVAL: Duration = Duration::from_millis(5);

/// Reads nothing and prints messages to our own stderr unless changed.
pub fn git(arguments: &[&str]) -> Command {
    let mut command = Command::new("git");
    command
        .args(arguments)
        // A partial clone must not start a download, or a password prompt, from a hook.
        .env("GIT_NO_LAZY_FETCH", "1")
        // Messages are recognized by their English prefix. On macOS git follows the
        // system language even if no locale variable is set.
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped());
    command
}

/// A running git command that is killed and reaped if it is dropped early.
pub struct GitProcess {
    child: Child,
}

impl GitProcess {
    pub fn spawn(command: &mut Command) -> Result<Self, ScanError> {
        let child = command.spawn().map_err(|error| ScanError::io("run git", error))?;
        Ok(Self { child })
    }

    pub fn take_input(&mut self) -> Result<ChildStdin, ScanError> {
        self.child.stdin.take().ok_or_else(|| ScanError::Git("its input is not available".to_owned()))
    }

    pub fn take_output(&mut self) -> Result<ChildStdout, ScanError> {
        self.child.stdout.take().ok_or_else(|| ScanError::Git("its output is not available".to_owned()))
    }

    pub fn take_errors(&mut self) -> Result<ChildStderr, ScanError> {
        self.child.stderr.take().ok_or_else(|| ScanError::Git("its error output is not available".to_owned()))
    }

    pub fn finish(mut self, timeout: Duration) -> Result<(), ScanError> {
        let status = self.wait(timeout)?;
        if status.success() {
            return Ok(());
        }
        Err(ScanError::Git(format!("command failed, {status}")))
    }

    fn wait(&mut self, timeout: Duration) -> Result<ExitStatus, ScanError> {
        let started = Instant::now();
        loop {
            let status = self.child.try_wait();
            if let Some(status) = status.map_err(|error| ScanError::io("wait for git", error))? {
                return Ok(status);
            }
            if started.elapsed() >= timeout {
                return Err(ScanError::GitTimeout(timeout));
            }
            thread::sleep(EXIT_POLL_INTERVAL);
        }
    }
}

impl Drop for GitProcess {
    fn drop(&mut self) {
        // Both calls fail harmlessly when the process has already been reaped.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn receive<T>(receiver: &Receiver<T>, timeout: Duration) -> Result<T, ScanError> {
    receiver.recv_timeout(timeout).map_err(|error| match error {
        RecvTimeoutError::Timeout => ScanError::GitTimeout(timeout),
        RecvTimeoutError::Disconnected => ScanError::Git("stopped unexpectedly".to_owned()),
    })
}
