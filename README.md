<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="">

<h1>Sieve Scan</h1>

Finds passwords and keys left behind in your code, in the files you are about to commit and in the whole git history.

[Website](https://sieve-scan.nafru.com/en/) | [Download](https://github.com/0furkancolak/sieve-scan/releases/latest) | [Sponsor](https://github.com/sponsors/nafrucom)

English | [Türkçe](README.tr.md) | [Deutsch](README.de.md)

[![Release](https://img.shields.io/github/v/release/0furkancolak/sieve-scan)](https://github.com/0furkancolak/sieve-scan/releases/latest)
[![CI](https://github.com/0furkancolak/sieve-scan/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/sieve-scan/actions/workflows/ci.yml)
[![Licence](https://img.shields.io/badge/Licence-Apache--2.0-blue)](LICENSE)

</div>

![Sieve Scan lists three findings with masked values, then explains what to do about a leaked GitHub token](docs/ekran.png)

## Why

You paste an API key into the code for a quick test and forget it. When the repository becomes public or somebody shares a backup, the key goes with it. Deleting the line is not enough, because git keeps the old version.

Sieve Scan catches a secret before the commit and finds those already in the history. It masks every value it reports and sends nothing anywhere, so the scan itself does not become the next leak.

## Features

- **Never prints a value in full.** A finding looks like `ghp_****`. Values under 20 bytes are hidden completely.
- **Looks where you need it.** A directory, one file, standard input, the staged files, the lines a branch added, or the whole history with its commit messages.
- **Knows 87 kinds of secrets.** Keys of cloud, payment, package and messaging services, private keys, passwords in URLs, assigned values and random text. You can add the key format of your own company.
- **Says what to do next.** `sieve-scan explain` describes what a rule finds and the steps after a leak.
- **Works in old projects.** A baseline accepts today's findings with a reason and a last day, so that only new ones fail the check.
- **Handles false alarms in the open.** A comment silences one line, and `.sieve-scan-allow` covers paths and rules.
- **Reports for people and for CI.** Text, JSON, SARIF, HTML and GitHub annotations. With `--fail-on high`, only serious findings give exit code 1.

## Install

**macOS and Linux**, with [Homebrew](https://brew.sh):

```sh
brew install 0furkancolak/tap/sieve-scan
```

**Windows**, with [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install sieve-scan
```

**Installers and archives** are on [the page of the latest release](https://github.com/0furkancolak/sieve-scan/releases/latest):

| System | File |
| --- | --- |
| Windows (x86_64) | `-setup.exe`, installs for your user and adds the program to `PATH`, or `.zip` |
| Debian and Ubuntu (x86_64) | `.deb` |
| Other Linux (x86_64, glibc 2.35 or newer) | `.tar.gz` |
| macOS (Apple Silicon and Intel) | `.zip` |

The Mac package is signed and notarized by Apple. The Windows files are not signed, so Windows warns when you open a copy you downloaded by hand. You can check a download against the `SHA256SUMS` file on the same page. The git options need `git`.

**From source**, with Rust 1.89 or newer:

```sh
git clone https://github.com/0furkancolak/sieve-scan
cd sieve-scan
cargo install --locked --path .
```

## Quick start

```sh
sieve-scan                             # scan the current directory
sieve-scan --staged                    # scan what the next commit contains
sieve-scan --diff origin/main          # scan the lines your branch added
sieve-scan --history                   # scan every commit of every branch and tag
sieve-scan explain github-token        # what the rule finds, and what to do after a leak
```

The exit code is 0 when nothing was found, 1 for findings, and 2 when something could not be scanned.

To check every commit, create `.git/hooks/pre-commit` with this content and make it executable with `chmod +x .git/hooks/pre-commit`:

```sh
#!/bin/sh
exec sieve-scan --staged
```

To start in a project that already has findings, accept them once and report only new ones from then on:

```sh
sieve-scan --write-baseline .sieve-scan-baseline
sieve-scan --baseline .sieve-scan-baseline
```

## Limits

- **It does not find every secret.** Rules look for patterns, so they can miss a value or report harmless text. Values split over several lines are not joined.
- **A key in the history counts as leaked.** Revoke it at the service, even if the file is long gone. Sieve Scan does not test whether a key still works.
- **The baseline does not fully protect short passwords.** It stores a salted Argon2id fingerprint instead of the value, but whoever has the file can still guess common passwords one by one. Random keys are not at risk.
- The formats of services were written from documentation, known examples and the rules of Gitleaks, and tried with made-up values, not with real keys.
- A shallow clone, common in CI, lacks old commits. `--history` warns about that, and `--diff` may not work.
- Files over 5 MiB are skipped with a warning. `--max-size` changes this. Archives are opened only with `--archives`.
- **Nobody has used it by hand on Windows yet.** The tests run there on a Windows Server 2022 machine of GitHub. The Intel half of the Mac package ran with Rosetta, not on a real Intel Mac.

The [full list](docs/usage.md#limits) describes what each kind of rule leaves out.

## Documentation

- [Usage](docs/usage.md): every command and option, severities, the baseline file, the allow list, your own rules, all built-in rules and the full list of limits.
- [Changelog](CHANGELOG.md)
- [Security policy](SECURITY.md)

## Contributing

Bug reports and ideas are welcome as [issues](https://github.com/0furkancolak/sieve-scan/issues). Before you send a change, please run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked`. Security problems do not belong in a public issue. [SECURITY.md](SECURITY.md) describes how to report them privately.

## Support

Sieve Scan is free. If it helps you, you can support the work through [GitHub Sponsors](https://github.com/sponsors/nafrucom), and every feature stays free either way.

## Licence

[Apache-2.0](LICENSE). The patterns of some service rules are adapted from [Gitleaks](https://github.com/gitleaks/gitleaks) (MIT). The licences of the included libraries are in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).

Made by [Nafru](https://nafru.com). For anything else, use the [contact page](https://nafru.com/en/contact).
