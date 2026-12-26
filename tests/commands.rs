//! `rules`, `explain`, `init`, `hook` and `completions`.

mod support;

use std::fs;

use support::{CLEAN, FAILED, FOUND, Workspace, fake_token};

const SETTINGS: &str = ".sieve-scan-allow";

#[test]
fn rules_lists_built_in_and_project_rules_with_their_severity() {
    let workspace = Workspace::new();
    workspace.write(SETTINGS, "define acme-key ACME-[0-9]+\nseverity jwt critical\n");
    let scan = workspace.scan(&["rules"]);
    assert_eq!(scan.code, Some(CLEAN), "{scan:?}");
    let line = |id: &str| scan.stdout.lines().find(|line| line.split_whitespace().nth(1) == Some(id));
    assert!(line("acme-key").unwrap().starts_with("high"));
    assert!(line("jwt").unwrap().starts_with("critical"));
    assert!(line("high-entropy").unwrap().starts_with("low"));
}

#[test]
fn every_rule_can_be_explained() {
    let workspace = Workspace::new();
    workspace.write(SETTINGS, "define acme-key ACME-[0-9]+\n");
    let list = workspace.scan(&["rules"]).stdout;
    for id in list.lines().filter_map(|line| line.split_whitespace().nth(1)) {
        let scan = workspace.scan(&["explain", id]);
        assert_eq!(scan.code, Some(CLEAN), "{scan:?}");
        assert!(scan.stdout.starts_with(&format!("{id} (")), "{scan:?}");
        assert!(scan.stdout.contains("filter-repo"), "{scan:?}");
    }
    workspace.scan(&["explain", "no-such-rule"]).assert(FAILED, "");
    workspace.scan(&["explain"]).assert(FAILED, "");
}

#[test]
fn init_creates_settings_that_change_nothing_and_never_replaces_a_file() {
    let workspace = Workspace::new();
    workspace.scan(&["init"]).assert(CLEAN, "created .sieve-scan-allow\n");
    workspace.write("a.txt", fake_token());
    workspace.scan(&[]).assert(FOUND, "a.txt:1: github-token ghp_****\n");
    let path = workspace.write(SETTINGS, "path a.txt\n");
    workspace.scan(&["init"]).assert(FAILED, "");
    assert_eq!(fs::read_to_string(path).unwrap(), "path a.txt\n");
}

#[test]
fn every_example_in_the_sample_settings_is_valid() {
    let workspace = Workspace::new();
    workspace.scan(&["init"]);
    let sample = fs::read_to_string(workspace.root.join(SETTINGS)).unwrap();
    let keywords = ["path ", "rule ", "severity ", "define ", "include "];
    let is_example = |line: &&str| keywords.iter().any(|keyword| line.starts_with(keyword));
    let examples: Vec<&str> =
        sample.lines().filter_map(|line| line.strip_prefix("# ")).filter(is_example).collect();
    assert_eq!(examples.len(), 6, "{examples:?}");
    workspace.write("services/api/.sieve-scan-allow", "rule jwt\n");
    workspace.write(SETTINGS, examples.join("\n"));
    workspace.scan(&[]).assert(CLEAN, "");
}

#[test]
fn the_printed_hook_is_not_installed_but_works() {
    let workspace = Workspace::repository();
    let hook = workspace.scan(&["hook"]);
    assert_eq!(hook.code, Some(CLEAN));
    let path = workspace.root.join(".git/hooks/pre-commit");
    assert!(!path.exists());
    let program = env!("CARGO_BIN_EXE_sieve-scan");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, hook.stdout.replace("exec sieve-scan", &format!("exec '{program}'"))).unwrap();
    support::make_executable(&path);
    workspace.write("a.txt", fake_token());
    workspace.git(&["add", "a.txt"]);
    assert!(!workspace.try_git(&["commit", "--quiet", "--message", "x"]).status.success());
    workspace.write("a.txt", "clean");
    workspace.git(&["add", "a.txt"]);
    workspace.git(&["commit", "--quiet", "--message", "x"]);
}

/// These names used to be ordinary paths, and a scan that does not happen must not pass.
#[test]
fn a_path_named_like_a_command_is_not_silently_ignored() {
    let workspace = Workspace::new();
    workspace.write("rules/a.txt", fake_token());
    let scan = workspace.scan(&["rules"]);
    scan.assert(FAILED, "");
    assert!(scan.stderr.contains("./rules"), "{scan:?}");
    workspace.scan(&["./rules"]).assert(FOUND, "a.txt:1: github-token ghp_****\n");
}

/// On Windows, `bash` may be the one of a Linux subsystem.
#[cfg(unix)]
#[test]
fn bash_completes_options_values_and_rules() {
    let workspace = Workspace::new();
    let script = workspace.scan(&["completions", "bash"]);
    workspace.write("completions.bash", &script.stdout);
    let complete = |words: &str, index: usize| {
        let test = format!(
            "source completions.bash; COMP_WORDS=({words}); COMP_CWORD={index}; _sieve_scan; echo ${{COMPREPLY[*]}}"
        );
        let output = std::process::Command::new("bash")
            .args(["-c", &test])
            .current_dir(&workspace.root)
            .output()
            .unwrap();
        assert!(output.stderr.is_empty(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    assert_eq!(complete("sieve-scan --hist", 1), "--history\n");
    assert_eq!(complete("sieve-scan --format js", 2), "json\n");
    assert_eq!(complete("sieve-scan explain github-t", 2), "github-token\n");
    assert_eq!(complete("sieve-scan ini", 1), "init\n");
    assert_eq!(complete("sieve-scan --baseline comp", 2), "completions.bash\n");
}

/// macOS ships bash 3.2, where `source <(...)` defines nothing.
#[cfg(unix)]
#[test]
fn the_documented_line_loads_completions_in_the_system_bash() {
    let workspace = Workspace::new();
    let script = workspace.scan(&["completions", "bash"]).stdout;
    let load = script.lines().next().unwrap().strip_prefix("# Load with: ").unwrap();
    let load = load.replace("sieve-scan", env!("CARGO_BIN_EXE_sieve-scan"));
    let test = format!("{load}; complete -p sieve-scan");
    let output = std::process::Command::new("/bin/bash").args(["-c", &test]).output().unwrap();
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn an_included_settings_file_covers_its_directory_in_every_mode() {
    let workspace = Workspace::repository();
    workspace.write(SETTINGS, "include api\n");
    workspace.write("api/.sieve-scan-allow", "path fixtures/\n");
    workspace.write("api/fixtures/a.txt", fake_token());
    workspace.write("fixtures/b.txt", fake_token());
    let expected = "fixtures/b.txt:1: github-token ghp_****\n";
    workspace.scan(&[]).assert(FOUND, expected);
    workspace.git(&["add", "."]);
    workspace.scan(&["--staged"]).assert(FOUND, expected);
    // Without `include` the file has no effect, as before.
    workspace.write(SETTINGS, "");
    assert_eq!(workspace.scan(&[]).stdout.lines().count(), 2);
    workspace.write(SETTINGS, "include missing\n");
    workspace.scan(&[]).assert(FAILED, "");
}
