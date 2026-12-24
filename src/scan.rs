use crate::cli::{Options, Source};
use crate::error::ScanError;
use crate::report::Report;
use crate::{directory, single, staged};

pub fn run(options: &Options) -> Result<Report, ScanError> {
    let report = Report::new(options.max_bytes);
    match &options.source {
        Source::Path(path) if path.exists() && !path.is_dir() => single::scan_file(path, report),
        Source::Path(path) => directory::scan(path, report),
        Source::Stdin => single::scan_stdin(report),
        Source::Staged => staged::scan(options.timeout, report),
    }
}
