use std::io::{self, IsTerminal, Write};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

#[cfg(test)]
mod tests;

/// Shorter work needs no progress line.
const QUIET_TIME: Duration = Duration::from_secs(1);
const UPDATE_INTERVAL: Duration = Duration::from_millis(100);
const CLEAR_LINE: &str = "\r\x1b[K";

/// A line on the terminal that counts finished work. Nothing is written if standard
/// error is not a terminal, so logs and hooks stay clean.
pub struct Progress {
    label: &'static str,
    total: Option<usize>,
    done: AtomicUsize,
    /// `None` without a terminal.
    line: Option<Mutex<Line>>,
}

struct Line {
    next_update: Instant,
    is_visible: bool,
}

impl Progress {
    /// `label` names the items in the plural.
    pub fn new(label: &'static str, total: Option<usize>) -> Self {
        let line = Line { next_update: Instant::now() + QUIET_TIME, is_visible: false };
        let line = io::stderr().is_terminal().then(|| Mutex::new(line));
        Self { label, total, done: AtomicUsize::new(0), line }
    }

    pub fn advance(&self) {
        let done = self.done.fetch_add(1, Ordering::Relaxed) + 1;
        // Another thread that holds the lock is already writing.
        let Some(Ok(mut line)) = self.line.as_ref().map(Mutex::try_lock) else {
            return;
        };
        let now = Instant::now();
        if now >= line.next_update {
            line.next_update = now + UPDATE_INTERVAL;
            line.is_visible = true;
            write(&format!("{CLEAR_LINE}{}", self.text(done)));
        }
    }

    fn text(&self, done: usize) -> String {
        match self.total {
            Some(total) => format!("{done} of {total} {}", self.label),
            None => format!("{done} {}", self.label),
        }
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        let line = self.line.as_mut().and_then(|line| line.get_mut().ok());
        if line.is_some_and(|line| line.is_visible) {
            write(CLEAR_LINE);
        }
    }
}

fn write(text: &str) {
    // Progress is a convenience, so failing to show it is not worth an error.
    let _ = io::stderr().write_all(text.as_bytes());
}
