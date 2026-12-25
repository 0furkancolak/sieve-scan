use std::io::Write;

use flate2::Compression;
use flate2::write::GzEncoder;

use super::*;
use crate::content::{Archives, Limits};
use crate::settings::Settings;

const PASSWORD: &[u8] = concat!("password = '", "notreal123'").as_bytes();

fn gzip(content: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(content).unwrap();
    encoder.finish().unwrap()
}

fn tar(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    for (name, content) in files {
        let mut header = tar::Header::new_ustar();
        header.set_size(content.len() as u64);
        builder.append_data(&mut header, name, *content).unwrap();
    }
    builder.into_inner().unwrap()
}

fn scan_all(bytes: &[u8]) -> Report {
    let limits = Limits { max_bytes: 1000, archives: Archives::Open };
    let mut report = Report::new(limits);
    scan("a", bytes, &Detector::new(Settings::default()).unwrap(), &mut report);
    report
}

fn paths(report: &Report) -> Vec<&str> {
    report.findings.iter().map(|finding| finding.path.as_str()).collect()
}

#[test]
fn nested_archives_are_opened_up_to_a_depth() {
    let mut bytes = PASSWORD.to_vec();
    for _ in 0..MAX_DEPTH {
        bytes = gzip(&bytes);
    }
    assert_eq!(paths(&scan_all(&bytes)), ["a!/a!/a!/a"]);
    let report = scan_all(&gzip(&bytes));
    assert!(report.findings.is_empty());
    assert!(report.unreadable[0].contains("inside each other"), "{:?}", report.unreadable);
}

#[test]
fn a_large_file_in_an_archive_is_skipped_but_the_rest_is_scanned() {
    let large = vec![b'x'; 2000];
    let bytes = gzip(&tar(&[("large", large.as_slice()), ("b/small", PASSWORD)]));
    let report = scan_all(&bytes);
    assert_eq!(paths(&report), ["a!/b/small"]);
    assert_eq!(report.too_large, ["a!/large"]);
}

#[test]
fn unpacked_data_and_entries_are_limited() {
    let budget = Budget { bytes: Cell::new(10), entries: Cell::new(1) };
    let mut endless = Metered { source: io::repeat(1), budget: &budget };
    assert!(endless.read_exact(&mut [0; 10]).is_ok());
    assert!(endless.read_exact(&mut [0; 1]).is_err());
    assert!(budget.use_entry().is_ok());
    assert!(budget.use_entry().is_err());
}

#[test]
fn damaged_archives_are_reported_and_never_panic() {
    let whole = gzip(&tar(&[("one", PASSWORD), ("two", PASSWORD)]));
    for length in 4..whole.len() - 8 {
        let report = scan_all(&whole[..length]);
        // Only padding may be missing without an error.
        let is_complete = paths(&report) == ["a!/one", "a!/two"];
        assert!(is_complete || !report.unreadable.is_empty(), "{length}");
    }
    let mut report = scan_all(b"PK\x03\x04 not really a zip file");
    assert_eq!(report.unreadable.len(), 1);
    report = scan_all(&tar(&[("one", PASSWORD)])[..600]);
    assert_eq!(report.unreadable.len(), 1);
}
