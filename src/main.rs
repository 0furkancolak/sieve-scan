mod allowlist;
mod cli;
mod content;
mod detector;
mod directory;
mod entropy;
mod error;
mod git;
mod glob;
mod mask;
mod report;
mod rules;
mod staged;

use std::process::ExitCode;

use cli::Command;
use error::ScanError;

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(error) => {
            // Ignored on purpose: with stderr closed there is nowhere left to report to.
            let _ = report::write_error(&error);
            ExitCode::from(report::EXIT_ERROR)
        }
    }
}

fn run() -> Result<ExitCode, ScanError> {
    let report = match cli::parse(std::env::args_os().skip(1))? {
        Command::Help => {
            report::write_text(cli::HELP)?;
            return Ok(ExitCode::SUCCESS);
        }
        Command::Version => {
            report::write_text(cli::VERSION)?;
            return Ok(ExitCode::SUCCESS);
        }
        Command::Directory { root } => directory::scan(&root)?,
        Command::Staged { timeout } => staged::scan(timeout)?,
    };
    report.write()?;
    Ok(ExitCode::from(report.exit_code()))
}
