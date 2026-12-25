mod archive;
mod baseline;
mod batch;
mod cli;
mod commands;
mod content;
mod date;
mod detector;
mod directory;
mod entropy;
mod error;
mod git;
mod glob;
mod groups;
mod history;
mod output;
mod parallel;
mod progress;
mod report;
mod rules;
mod scan;
mod secret;
mod settings;
mod severity;
mod single;
mod staged;

use std::process::ExitCode;

use cli::{BaselineUse, Command, Options};
use error::ScanError;

fn main() -> ExitCode {
    let result = match cli::parse(std::env::args_os().skip(1)) {
        Ok(Command::Help) => output::write_text(cli::HELP).map(|()| ExitCode::SUCCESS),
        Ok(Command::Version) => output::write_text(cli::VERSION).map(|()| ExitCode::SUCCESS),
        Ok(Command::Helper(command)) => {
            commands::run(&command).and_then(|text| output::write_text(&text)).map(|()| ExitCode::SUCCESS)
        }
        Ok(Command::Scan(options)) => scan(&options),
        Err(error) => Err(error),
    };
    result.unwrap_or_else(|error| {
        // Ignored on purpose: with stderr closed there is nowhere left to report to.
        let _ = output::write_error(&error);
        ExitCode::from(report::EXIT_ERROR)
    })
}

fn scan(options: &Options) -> Result<ExitCode, ScanError> {
    let mut report = scan::run(options)?;
    match &options.baseline {
        BaselineUse::None => {}
        BaselineUse::Compare(path) => baseline::apply(path, &mut report)?,
        BaselineUse::Write { path, note } => baseline::write(path, note, &mut report)?,
    }
    output::write_report(&report, options.format)?;
    Ok(ExitCode::from(report.exit_code(options.fail_on)))
}
