use crate::cli::{Options, Selection, Source};
use crate::content::Limits;
use crate::error::ScanError;
use crate::report::Report;
use crate::{directory, history, single, staged};

pub fn run(options: &Options) -> Result<Report, ScanError> {
    let report = Report::new(Limits { max_bytes: options.max_bytes, archives: options.archives });
    match &options.source {
        Source::Path { path, selection: Selection::NotIgnored } => {
            directory::scan_not_ignored(path, options.timeout, report)
        }
        Source::Path { path, .. } if path.exists() && !path.is_dir() => single::scan_file(path, report),
        Source::Path { path, .. } => directory::scan(path, report),
        Source::Stdin => single::scan_stdin(report),
        Source::Staged { lines } => staged::scan(*lines, options.timeout, report),
        Source::Diff { base } => staged::scan_diff(base, options.timeout, report),
        Source::History { since } => history::scan(since.as_deref(), options.timeout, report),
    }
}
