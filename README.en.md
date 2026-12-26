<p align="center"><img src="assets/logo/logo.svg" width="180" alt="A round sieve that kept one key"></p>

# sieve-scan

[Türkçe, with every detail](README.md)

A small command line program that finds forgotten passwords and keys in your code. It scans a directory, a single
file, standard input, the files staged in git, the lines a branch added, or the whole git history. It never prints a
value in full and never sends it anywhere.

## Installation

**macOS and Linux**, with [Homebrew](https://brew.sh). The Mac package runs on Apple Silicon and Intel:

```sh
brew install 0furkancolak/tap/sieve-scan
```

**Windows**, with [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install sieve-scan
```

Installers are on [the page of the latest release](https://github.com/0furkancolak/sieve-scan/releases/latest): `-setup.exe` for Windows, `.deb` for Debian and Ubuntu. The Windows file is not signed, so Windows warns when it is opened.

The git modes need `git`.

**From a package:** see [Releases](https://github.com/0furkancolak/sieve-scan/releases) for macOS (Apple Silicon and
Intel), Windows (x86_64) and Linux (x86_64, glibc 2.35 or newer). `SHA256SUMS` lists the checksums.

```sh
# Linux
tar -xzf sieve-scan-*-x86_64-unknown-linux-gnu.tar.gz
install -D sieve-scan-*-x86_64-unknown-linux-gnu/sieve-scan ~/.local/bin/sieve-scan

# macOS, where ~/.local/bin is not in PATH by default
unzip sieve-scan-*-universal-apple-darwin.zip
mkdir -p ~/.local/bin
install -m 755 sieve-scan-*-universal-apple-darwin/sieve-scan ~/.local/bin/sieve-scan
```

The Mac package is signed and approved by Apple. The Windows package is not signed, so Windows warns when a copy
downloaded by hand is opened.

**From source**, with Rust 1.89 or newer, in a copy of the repository:

```sh
cargo install --locked --path .
```

## Examples

```console
$ sieve-scan project
.env:1: unquoted-assignment ****
src/config.rs:2: github-token ghp_****
findings: 2, files scanned: 3, skipped: 1 binary, 0 too large, 0 unreadable
severity: 1 critical, 1 medium
hint: for a false alarm, add a `sieve-scan:allow` comment to the line or a path to .sieve-scan-allow, see --help
```

```sh
sieve-scan --staged                        # what the next commit contains
sieve-scan --diff origin/main              # what this branch adds
sieve-scan --history                       # every version of every file, and commit messages
sieve-scan --archives                      # also inside zip, tar and gzip files
sieve-scan --fail-on high --format sarif   # also: json, html, github
sieve-scan --write-baseline known.txt      # accept what is there today
sieve-scan --baseline known.txt            # and report only what is new
sieve-scan explain github-token            # what a rule finds, what to do after a leak
sieve-scan hook                            # print a pre-commit hook, without installing it
```

The exit code is 0 if nothing was found, 1 for findings and 2 if the scan failed. `sieve-scan --help` lists every
option and the settings of `.sieve-scan-allow`, where you can allow paths and add your own rules.

## Limits

- Rules look for patterns. They can miss a secret or report harmless text, and whether a key still works is not tried.
- The formats of services were tested with made-up values only, never with real keys.
- A baseline holds salted Argon2id fingerprints instead of values. They do not fully protect short, guessable passwords.
- Values that are split over several lines are not joined. Symbolic links and submodules are not followed.
- It was tried on Linux, and on macOS 27.3, Apple M4, built from source on an APFS disk. On macOS, fish completions,
  exFAT disks and graphical git clients were **not tried**. The Intel half of the Mac package was tried with Rosetta,
  not on a real Intel Mac.
- On Windows the tests run on a Windows Server 2022 machine of GitHub, but nobody has used the tool there by hand.
  Paths are written with `/` there too, in the output and in `.sieve-scan-allow`. The pre-commit hook works with Git for
  Windows. There is no completion script for PowerShell.

The [Turkish README](README.md#sınırlar) has the complete list.

## Licence

[Apache-2.0](LICENSE). The patterns of some rules are adapted from [Gitleaks](https://github.com/gitleaks/gitleaks) (MIT,
Copyright (c) 2019 Zachary Rice). [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) has its licence and those of the
libraries. To report a vulnerability, see [SECURITY.md](SECURITY.md).
