# secret-scan

Kodda şifre ve anahtar arar (küçük gitleaks).

## Requirements

- Scan a directory, or only the files staged in git, for keys and passwords using named rules plus an entropy check.
- Report file, line and rule. Never print the full secret: show only a short masked form.
- Allowlist by path, by rule and by an inline comment; non-zero exit code when something is found, so it works as a pre-commit hook. Document the hook, do not install it.
- Skip binary files and bound file size.
- Staged mode reads the staged content, not the working tree copy.
- Test secrets are obviously fake and assembled at run time, so that push protection does not block the repository.

## Done

Every check in `CLAUDE.md` passes, the program was run and its output seen, the README is complete, and a pull request to `main` is open with its CI green.
