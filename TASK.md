# sieve-scan

Kodda şifre ve anahtar arar (küçük gitleaks).

## Requirements

- Scan a directory, or only the files staged in git, for keys and passwords using named rules plus an entropy check.
- Report file, line and rule. Never print the full secret: show only a short masked form.
- Allowlist by path, by rule and by an inline comment; non-zero exit code when something is found, so it works as a pre-commit hook. Document the hook, do not install it.
- Skip binary files and bound file size.
- Staged mode reads the staged content, not the working tree copy.
- Test secrets are obviously fake and assembled at run time, so that push protection does not block the repository.
- History mode scans every commit reachable from any reference, or only those after a given commit. It reports commit, file, line and rule, scans the same blob once, and streams so that memory stays bounded.
- Scan a single file or standard input.
- JSON output, which never contains a secret in plain text.
- A baseline file accepts known findings, so that only new ones give exit code 1. It holds fingerprints and never the secrets; document what a fingerprint cannot protect.
- The size limit can be changed, UTF-16 files with a byte order mark are read, and ignoring files listed in `.gitignore` is optional.
- Users can add their own rules, a name and a regular expression, in the settings file.
- Rules cover the documented formats of common cloud, payment, messaging, package registry and database services, and check a documented checksum. A wrong checksum lowers the severity but does not hide the finding.
- Values passed to a function after a secret name, passed first to a function named after a secret, or converted from a literal, are found without more false alarms.
- `rules` lists the rules. `explain` says what a rule finds and what to do after a leak.
- Every finding has a severity. `--fail-on` sets the least severity that gives exit code 1.
- SARIF, GitHub annotation and self-contained HTML output, all masked.
- Scan only the lines a branch added since it left a commit, or only the added lines of staged files.
- History mode also scans commit messages.
- Scan on several threads with the same output as on one, and show progress on a terminal.
- An accepted finding can have a reason and a last day. After that day it is reported again.
- A settings file in a subdirectory counts if the root file includes it, and only for that subdirectory.
- Point out where the same value is repeated, without showing it.
- `init` creates sample settings, `hook` prints a pre-commit hook without installing it, and `completions` prints shell completions.
- Optionally scan inside zip, tar and gzip files, with limits on size, number of entries and nesting.
- Settings and baseline files of earlier versions keep working.
- Never send a value that was found to a service.
- It stays a terminal program without a graphical interface.

## Done

Every check in `CLAUDE.md` passes, the program was run and its output seen, the README is complete, and a pull request to `main` is open with its CI green.
