//! Single files, standard input, size limits, encodings and `--respect-gitignore`.

mod support;

use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::symlink;
use std::process::Stdio;

use support::{CLEAN, FAILED, FOUND, Scan, Workspace, fake_token};

fn scan_input(workspace: &Workspace, args: &[&str], input: &[u8]) -> Scan {
    let mut scanner = workspace
        .scanner()
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The scanner may stop reading early, which closes the pipe.
    let _ = scanner.stdin.take().unwrap().write_all(input);
    Scan::from(scanner.wait_with_output().unwrap())
}

fn utf16(text: &str, encode: fn(u16) -> [u8; 2]) -> Vec<u8> {
    format!("\u{feff}{text}").encode_utf16().flat_map(encode).collect()
}

#[test]
fn scans_a_single_file() {
    let workspace = Workspace::new();
    let path = workspace.write("src/a.txt", format!("\n{}", fake_token()));
    workspace.write("src/b.txt", fake_token());
    let expected = "src/a.txt:2: github-token ghp_****\n";
    workspace.scan(&["src/a.txt"]).assert(FOUND, expected);
    workspace.scan(&["./src/a.txt"]).assert(FOUND, expected);
    workspace.scan(&[path.canonicalize().unwrap().to_str().unwrap()]).assert(FOUND, expected);
}

#[test]
fn a_single_file_uses_the_settings_of_the_current_directory() {
    let workspace = Workspace::new();
    workspace.write("src/a.txt", fake_token());
    workspace.write(".sieve-scan-allow", "path src/\n");
    workspace.scan(&["src/a.txt"]).assert(CLEAN, "");
}

/// Editors pass the letter case that the user once typed.
#[cfg(windows)]
#[test]
fn an_absolute_path_in_other_letter_case_uses_the_same_settings() {
    let workspace = Workspace::new();
    workspace.write("project/src/a.txt", fake_token());
    let path = workspace.root.join("PROJECT").join("src").join("a.txt");
    let scan = |settings: &str| {
        workspace.write("project/.sieve-scan-allow", settings);
        let mut scanner = workspace.scanner();
        scanner.current_dir(workspace.root.join("project")).arg(&path);
        Scan::from(scanner.output().unwrap())
    };
    scan("path src/\n").assert(CLEAN, "");
    scan("").assert(FOUND, "src/a.txt:1: github-token ghp_****\n");
}

/// On macOS `/tmp` and `$TMPDIR` are symlinks, so editors pass such paths.
#[cfg(unix)]
#[test]
fn an_absolute_path_through_a_symlink_uses_the_same_settings() {
    let workspace = Workspace::new();
    workspace.write("project/src/a.txt", fake_token());
    symlink("project", workspace.root.join("alias")).unwrap();
    let path = workspace.root.join("alias/src/a.txt");
    let scan = |settings: &str| {
        workspace.write("project/.sieve-scan-allow", settings);
        let mut scanner = workspace.scanner();
        scanner.current_dir(workspace.root.join("project")).arg(&path);
        Scan::from(scanner.output().unwrap())
    };
    scan("path src/\n").assert(CLEAN, "");
    scan("").assert(FOUND, "src/a.txt:1: github-token ghp_****\n");
}

#[test]
fn a_requested_input_that_is_too_large_is_not_reported_as_clean() {
    let workspace = Workspace::new();
    workspace.write("a.txt", "12345");
    workspace.scan(&["--max-size", "5", "a.txt"]).assert(CLEAN, "");
    let file = workspace.scan(&["--max-size", "4", "a.txt"]);
    file.assert(FAILED, "");
    assert!(file.stderr.contains("a.txt: larger than 4 bytes"), "{file:?}");
    scan_input(&workspace, &["--max-size", "4", "-"], b"12345").assert(FAILED, "");
}

#[test]
fn scans_standard_input() {
    let workspace = Workspace::new();
    let input = format!("first\n{}\n", fake_token());
    let expected = "<stdin>:2: github-token ghp_****\n";
    scan_input(&workspace, &["-"], input.as_bytes()).assert(FOUND, expected);
    scan_input(&workspace, &["-"], b"").assert(CLEAN, "");
}

#[test]
fn max_size_changes_the_limit() {
    let workspace = Workspace::repository();
    let padding = " ".repeat(5 * 1024 * 1024);
    workspace.write("large.txt", format!("{}{padding}", fake_token()));
    workspace.git(&["add", "."]);
    let expected = "large.txt:1: github-token ghp_****\n";
    workspace.scan(&[]).assert(CLEAN, "");
    workspace.scan(&["--max-size", "6M"]).assert(FOUND, expected);
    workspace.scan(&["--staged", "--max-size", "6M"]).assert(FOUND, expected);
    let small = workspace.scan(&["--max-size", "1K"]);
    small.assert(CLEAN, "");
    assert!(small.stderr.contains("larger than 1024 bytes"), "{small:?}");
}

#[test]
fn reads_utf16_with_a_byte_order_mark() {
    let workspace = Workspace::new();
    let text = format!("ş\r\n{}\r\n", fake_token());
    workspace.write("big.txt", utf16(&text, u16::to_be_bytes));
    workspace.write("little.txt", utf16(&text, u16::to_le_bytes));
    // Cut in the middle of a character.
    let mut cut = utf16(&text, u16::to_le_bytes);
    cut.push(b'x');
    workspace.write("little2.txt", cut);
    workspace.scan(&[]).assert(
        FOUND,
        "big.txt:2: github-token ghp_****\n\
         little.txt:2: github-token ghp_****\n\
         little2.txt:2: github-token ghp_****\n",
    );
}

#[test]
fn respect_gitignore_skips_ignored_files_only() {
    let workspace = Workspace::repository();
    for name in ["ignored/a.txt", "tracked-but-ignored.log", "untracked.txt", "sub/ş b.txt", "deleted.txt"] {
        workspace.write(name, fake_token());
    }
    workspace.write(".gitignore", "ignored/\n*.log\n");
    workspace.git(&["add", "--force", "tracked-but-ignored.log", "deleted.txt"]);
    std::fs::remove_file(workspace.root.join("deleted.txt")).unwrap();
    #[cfg(unix)]
    symlink("untracked.txt", workspace.root.join("link.txt")).unwrap();
    let scan = workspace.scan(&["--respect-gitignore"]);
    scan.assert(
        FOUND,
        "sub/ş b.txt:1: github-token ghp_****\n\
         tracked-but-ignored.log:1: github-token ghp_****\n\
         untracked.txt:1: github-token ghp_****\n",
    );
    let sub = workspace.scan(&["--respect-gitignore", "sub"]);
    sub.assert(FOUND, "ş b.txt:1: github-token ghp_****\n");
}

#[test]
fn respect_gitignore_needs_a_repository() {
    let workspace = Workspace::new();
    workspace.write("a.txt", fake_token());
    let scan = workspace.scan(&["--respect-gitignore"]);
    scan.assert(FAILED, "");
    assert!(scan.stderr.starts_with("error: git: not a git repository"), "{scan:?}");
}
