//! Files inside zip, tar and gzip files, which are only opened with `--archives`.

mod support;

use std::io::{Cursor, Write};

use flate2::Compression;
use flate2::write::GzEncoder;
use support::{CLEAN, FAILED, FOUND, Workspace, fake_token};
use zip::write::SimpleFileOptions;

const TOKEN: &str = "github-token ghp_****\n";

fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, content) in files {
        writer.start_file(*name, options).unwrap();
        writer.write_all(content).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn tar_gz(name: &str, content: &[u8]) -> Vec<u8> {
    let mut builder = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
    let mut header = tar::Header::new_ustar();
    header.set_size(content.len() as u64);
    builder.append_data(&mut header, name, content).unwrap();
    builder.into_inner().unwrap().finish().unwrap()
}

#[test]
fn archives_are_binary_files_unless_asked_for() {
    let workspace = Workspace::new();
    workspace.write("a.zip", zip(&[("b/c.txt", fake_token().as_bytes())]));
    workspace.write("d.tar.gz", tar_gz("e.txt", format!("\n{}", fake_token()).as_bytes()));
    let scan = workspace.scan(&[]);
    scan.assert(CLEAN, "");
    assert!(scan.stderr.contains("2 binary"), "{scan:?}");
    let expected = format!("a.zip!/b/c.txt:1: {TOKEN}d.tar.gz!/e.txt:2: {TOKEN}");
    workspace.scan(&["--archives"]).assert(FOUND, &expected);
    workspace.scan(&["--archives", "a.zip"]).assert(FOUND, &format!("a.zip!/b/c.txt:1: {TOKEN}"));
}

#[test]
fn an_archive_in_an_archive_is_opened_and_paths_can_be_allowed() {
    let workspace = Workspace::new();
    let inner = tar_gz("e.txt", fake_token().as_bytes());
    workspace.write("a.zip", zip(&[("inner.tgz", &inner), ("x/f.txt", fake_token().as_bytes())]));
    workspace.write(".sieve-scan-allow", "path a.zip!/x/\n");
    workspace.scan(&["--archives"]).assert(FOUND, &format!("a.zip!/inner.tgz!/e.txt:1: {TOKEN}"));
}

#[test]
fn a_damaged_archive_is_an_error_but_does_not_stop_the_scan() {
    let workspace = Workspace::new();
    let whole = zip(&[("b.txt", fake_token().as_bytes())]);
    workspace.write("a.zip", &whole[..whole.len() / 2]);
    let scan = workspace.scan(&["--archives"]);
    scan.assert(FAILED, "");
    assert!(scan.stderr.contains("could not read a.zip"), "{scan:?}");
    workspace.write("c.txt", fake_token());
    workspace.scan(&["--archives"]).assert(FOUND, &format!("c.txt:1: {TOKEN}"));
}

#[test]
fn staged_archives_and_changes_in_them_are_found() {
    let workspace = Workspace::repository();
    workspace.write("a.zip", zip(&[("b.txt", fake_token().as_bytes())]));
    workspace.git(&["add", "."]);
    let expected = format!("a.zip!/b.txt:1: {TOKEN}");
    workspace.scan(&["--staged", "--archives"]).assert(FOUND, &expected);
    workspace.git(&["commit", "--quiet", "--message", "add"]);
    let other = format!("{}2", fake_token());
    let token = fake_token();
    let files: [(&str, &[u8]); 2] = [("b.txt", token.as_bytes()), ("c.txt", other.as_bytes())];
    workspace.write("a.zip", zip(&files));
    workspace.git(&["add", "."]);
    let expected = format!("a.zip!/c.txt:1: {TOKEN}");
    workspace.scan(&["--staged", "--added-only", "--archives"]).assert(FOUND, &expected);
}
