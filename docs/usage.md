# Sieve Scan: usage

[Main page](../README.md) | [Türkçe](usage.tr.md)

## Running it

```console
$ sieve-scan project
.env:1: unquoted-assignment ****
src/config.rs:2: github-token ghp_****
findings: 2, files scanned: 3, skipped: 1 binary, 0 too large, 0 unreadable
severity: 1 critical, 1 medium
hint: for a false alarm, add a `sieve-scan:allow` comment to the line or a path to .sieve-scan-allow, see --help
```

| Command | What it does |
| --- | --- |
| `sieve-scan [PATH]` | Scans a directory or a single file. Without a path it takes the current directory. |
| `sieve-scan -` | Scans standard input. |
| `sieve-scan --staged` | Reads the files of the next commit from the git index and scans them. |
| `sieve-scan --staged --added-only` | Reports only the newly added lines of these files. |
| `sieve-scan --diff origin/main` | Scans the lines that the current branch added since it left `origin/main`. |
| `sieve-scan --history` | Scans the history of all branches and tags, including commit messages. |
| `sieve-scan --history --since main` | Scans only the commits of the current branch that are not in `main`. |
| `sieve-scan rules` | Lists the rules and their severities. |
| `sieve-scan explain github-token` | Says what the rule finds and what to do if the value leaked. |
| `sieve-scan init` | Creates a sample `.sieve-scan-allow` file. An existing file is left alone. |
| `sieve-scan hook` | Prints the text of a pre-commit hook without installing it. |
| `sieve-scan completions bash` | Prints a completion script (`bash`, `zsh`, `fish`). |

In bash, completion can be loaded with `eval "$(sieve-scan completions bash)"`. This line also works in the bash 3.2 of macOS. For zsh and fish, the start of the script says where the file belongs.

If a name such as `rules` is also one of your directories, the tool reports an error and scans nothing. You can write `sieve-scan ./rules`.

| Option | What it does |
| --- | --- |
| `--respect-gitignore` | Skips files that git ignores. Ignored files that were added to git anyway are scanned. |
| `--baseline FILE` | Does not report the known findings in this file. |
| `--write-baseline FILE` | Accepts all current findings and writes them to the file. |
| `--reason TEXT`, `--until 2027-01-31` | With `--write-baseline`, records a reason and a last day for newly accepted findings. |
| `--fail-on high` | Only findings of this severity or above give exit code 1 (default `low`). |
| `--format FORMAT` | `text`, `json`, `sarif`, `html` or `github`. |
| `--archives` | Also looks inside zip, tar and gzip files. |
| `--max-size 20M` | Changes the limit for the size of a file (default 5M, at most 1G). |
| `--timeout 10` | Stops if git does not answer within 10 seconds (default 30, at most 3600). |
| `--version`, `--help` | Prints the version or all options. |

Findings go to standard output, the summary and warnings to standard error. During long scans a progress line appears on a terminal. It is not written when the output goes elsewhere.

| Exit code | Meaning |
| --- | --- |
| 0 | Nothing was found. |
| 1 | There is at least one finding, or one of the `--fail-on` severity or above. |
| 2 | The scan was not possible, or some files could not be read. |

### Severity

| Severity | Examples |
| --- | --- |
| `critical` | Private keys, and keys of GitHub, npm and Stripe |
| `high` | Tokens of other services, passwords in connection URLs |
| `medium` | Assignments such as `password = "..."`, JWT |
| `low` | Text that is reported only because it looks random |

You can change the severity of a rule in `.sieve-scan-allow` with `severity <rule> <severity>`. The checksum at the end of classic GitHub tokens (such as `ghp_`) is verified. If it does not match, the finding is still printed but counts as `low`, because it is most likely made up.

### Git history

```console
$ sieve-scan --history
8f7f0a3c91de:src/config.rs:2: github-token ghp_****
findings: 1, files scanned: 214, skipped: 3 binary, 0 too large, 0 unreadable
severity: 1 critical
```

A line starts with the first 12 characters of the commit. Findings in a message show `<commit message>` instead of a path. The same content is scanned once. A value that stays the same in a file is printed only for the commit where it first appeared. A key that remains in the history counts as leaked and must be replaced, even if it was deleted.

### Changes of a branch

`--diff` and `--added-only` report a finding in the new version of a file only if its line or value is not in the old version. A moved line does not count as new, and a renamed file is compared with its old version. `--diff` looks only at committed content.

### JSON output

```json
{
  "findings": [
    {"commit": null, "path": "src/config.rs", "line": 2, "rule": "github-token", "severity": "critical", "checksum": null, "masked": "ghp_****"}
  ],
  "same_value": [],
  "accepted": 0,
  "files_scanned": 3,
  "skipped_binary": 1,
  "skipped_too_large": [],
  "unreadable": [],
  "warnings": []
}
```

`commit` is set only for a scan of the history and is written in full. `checksum` is `"valid"` or `"mismatch"` for tokens that can be verified. `same_value` lists the places of every value that occurs more than once, without the value itself. If the scan is not possible, standard output stays empty and the error goes to standard error.

### SARIF, GitHub and HTML

- `--format sarif`: SARIF 2.1.0, which tools such as GitHub code scanning read.
- `--format github`: annotations that show findings next to the file in GitHub Actions.
- `--format html`: a report in a single file. It contains no scripts and loads nothing from outside.

```sh
sieve-scan --format html > report.html
sieve-scan --diff origin/main --format github
```

Values found in the history or in standard input have no file location in SARIF and GitHub output. The message names the place. SARIF and GitHub expect paths relative to the root of the repository, so run the tool there.

### The baseline file

To start using the tool in a project with old findings, you can accept those of today:

```console
$ sieve-scan --write-baseline .sieve-scan-baseline
$ sieve-scan --baseline .sieve-scan-baseline
```

From then on only new findings give exit code 1. A finding stays accepted when its line moves, and counts as new when the value or the path changes. Files written by older versions remain valid: an entry still holds when a more specific rule now finds the same value. Paths are written relative to the scanned directory, so use the file with the same root. `--staged` and `--history` write paths relative to the repository.

You can also record why findings were accepted and until when:

```console
$ sieve-scan --write-baseline .sieve-scan-baseline --reason "test server" --until 2027-01-31
```

This is added only to newly accepted findings and stands below the entry in the file, where you can also edit it by hand. After the last day (UTC) the finding is reported again. Updating the file without `--until` does not extend the time.

The file does not contain the value itself but a salted fingerprint calculated with Argon2id. **This does not fully protect short and predictable passwords:** somebody who gets the file can try likely passwords one by one. Argon2id slows down each attempt (about 19 MiB of memory), but a common password can still be found. Randomly generated keys do not have this risk. Changing the accepted passwords is still advisable.

### Pre-commit hook

The tool does not install the hook, it prints the text with `sieve-scan hook`. You can create the file `.git/hooks/pre-commit` in your project with this content:

```sh
#!/bin/sh
exec sieve-scan --staged
```

Except on Windows, the file has to be executable: `chmod +x .git/hooks/pre-commit`. From then on `git commit` stops when there is a finding. Graphical git programs may not use the `PATH` of your shell. If the hook cannot find `sieve-scan`, write the full path of the program. `git commit --no-verify` skips the hook once.

### Allow list

There are two ways to silence a false alarm:

- **Line:** add a `sieve-scan:allow` comment anywhere on the line. It affects only that line. `sieve-scan:allow until=2027-01-31` stops counting after that day.
- **Path and rule:** write them into the file `.sieve-scan-allow` at the root of the scanned directory. For a single file and for standard input, the file in the current directory is used.

```text
# A whole directory
path tests/fixtures/
# .snap files at any depth
path **/*.snap
# A whole rule
rule high-entropy
```

Paths are relative to the scanned directory. `*` and `?` stay within one directory name, `**` crosses directories. A faulty line or an unknown rule name stops the scan, so a typo does not go unnoticed.

With `--staged`, the allow list is read from the index as well. A change to the file has no effect until you run `git add .sieve-scan-allow`. `--history` uses the same file.

The settings file of a subdirectory is used if the file at the root has a line such as `include services/api`. That file may contain only `path` and `rule` lines and affects only its own directory. Files in subdirectories are not read on their own. Otherwise third-party code copied into the project could hide its own findings.

### Your own rules

`define` adds a rule in the same file. The name comes first, then the regular expression:

```text
define acme-key \bACME-[0-9]{4}-[0-9]{4}\b
define acme-login login=(\S{12,})
```

If the expression has a group, the first group is the secret, otherwise the whole match is. These rules run before the built-in ones. A name may contain lower case letters, digits and `-`. Every line is scanned on its own, so an expression cannot cross a line end. The syntax is that of the Rust library [regex](https://docs.rs/regex/latest/regex/#syntax). At most 100 rules can be added. Their severity is `high` and can be changed with `severity`.

## Installing from an archive

The archives for macOS and Windows are `.zip` files, the one for Linux is a `.tar.gz`. On Linux:

```sh
sha256sum --check --ignore-missing SHA256SUMS
tar -xzf sieve-scan-*-x86_64-unknown-linux-gnu.tar.gz
install -D sieve-scan-*-x86_64-unknown-linux-gnu/sieve-scan ~/.local/bin/sieve-scan
```

On macOS (where `shasum -a 256` can replace a missing `sha256sum`):

```sh
unzip sieve-scan-*-universal-apple-darwin.zip
mkdir -p ~/.local/bin
install -m 755 sieve-scan-*-universal-apple-darwin/sieve-scan ~/.local/bin/sieve-scan
```

`~/.local/bin` is not on the `PATH` of macOS, so you may have to add it.

## How it works

1. The files are collected. For a directory, subdirectories are walked, `.git` is skipped and symbolic links are not followed. For staged files the list comes from `git diff --cached` and the content from a single `git cat-file --batch` process. The copy in the working directory is not looked at. For the history and for branches, the output of `git rev-list` and `git diff-tree` is read as a stream. Only the identities of content already seen, the findings and the next batch of at most 16 MiB are kept in memory. Files are scanned in parallel on all cores (at most 16), and the order of the output does not change.
2. Files with a zero byte in the first 8000 bytes count as binary and are skipped. Text files over the size limit are skipped with a warning. UTF-16 files with a byte order mark are converted to UTF-8.
3. Every line goes through the rules below. If a value fits several rules, only the most specific one is reported.
4. The allow list and the baseline are applied and the value is masked. Values under 20 bytes are hidden completely, and of longer ones only the first 4 bytes are visible. The length is never shown. The summary names places where the same value is repeated.

| Rule | What it looks for |
| --- | --- |
| `private-key`, `putty-private-key`, `ssh2-private-key`, `age-secret-key`, `jwk-private-key` | Private keys |
| `aws-...`, `azure-...`, `google-...`, `digitalocean-token`, `heroku-api-key`, `cloudflare-origin-key`, `fly-token`, `netlify-token` | Cloud services |
| `vault-token`, `terraform-cloud-token`, `pulumi-token`, `doppler-token`, `onepassword-token` | Secret stores and infrastructure tools |
| `databricks-token`, `supabase-key`, `planetscale-token` | Data services |
| `stripe-...`, `square-token`, `braintree-token`, `shopify-token`, `flutterwave-key` | Payments and sales |
| `npm-token`, `pypi-token`, `rubygems-key`, `crates-io-token`, `nuget-key`, `clojars-token`, `docker-token`, `artifactory-key` | Package registries |
| `github-token`, `gitlab-...`, `atlassian-token`, `linear-key`, `notion-token`, `figma-token`, `airtable-token`, `postman-key` | Development and team services |
| `sentry-token`, `grafana-token`, `new-relic-key`, `dynatrace-token` | Monitoring services |
| `slack-...`, `discord-...`, `telegram-bot-token`, `teams-webhook`, `sendgrid-key`, `mailgun-key`, `mailchimp-key`, `brevo-key`, `resend-key` | Messaging and e-mail |
| `anthropic-api-key`, `openai-api-key`, `hugging-face-token`, `replicate-token`, `groq-key`, `openrouter-key`, `perplexity-key` | AI services |
| `jwt` | Signed JSON Web Tokens |
| `url-password` | Passwords of the form `scheme://user:<password>@server` |
| `url-parameter` | URL parameters such as `?api_key=...` |
| `authorization-header` | `Authorization: Bearer ...` (also `Basic` and `Token`) |
| `xml-element` | Elements such as `<password>...</password>` |
| `command-argument` | Command options followed by a space, such as `--password ...` |
| `connection-string` | Quoted connection strings such as `"Server=...;Password=..."` |
| `quoted-assignment` | Quoted values that are assigned or compared, such as `password = "..."`, including `config["password"] = "..."`, `b"..."` and `var password string = "..."` in Go |
| `php-define` | `define('DB_PASSWORD', '...')` in PHP |
| `unquoted-assignment` | Values without quotes, as in `.env` and YAML |
| `converted-assignment` | Values that are converted and assigned, such as `String::from("...")` and `[]byte("...")` |
| `named-argument` | Values passed to a function after their name, such as `setenv("PASSWORD", "...")` |
| `secret-setter` | Values passed to a function whose name ends in a secret name, such as `set_password("...")` and `.password("...")` |
| `high-entropy` | Text of 32 to 200 characters that looks random, whatever its name |

`high-entropy` reports text with a Shannon entropy of at least 4.5 bits per byte that contains lower case letters, upper case letters and digits. Hexadecimal hashes (commits, SHA-256) cannot reach this threshold.

git has to give each answer within the `--timeout`. When the time is up, the git process is ended and the scan stops with exit code 2.

## Limits

- The formats of services were written from documentation, known examples and the rules of Gitleaks, and tried with made-up values. They were not tried with real keys, and a rule becomes outdated if a service changes its format. A checksum is verified only for classic GitHub tokens.
- Rules are based on patterns. False alarms and missed values are possible, and nothing tests whether a key that was found is valid.
- `high-entropy` does not apply to lines of a commit message that contain a link, because random identifiers are normal in URLs.
- `--history` does not scan the messages of tags or commits that no branch or tag reaches. In a shallow clone, common in CI services, the missing commits cannot be scanned, and a warning says so.
- `--history` also scans merges whose result differs from all their parents, but the same value in the same file is printed once, even for different commits or lines.
- `--staged` scans the whole staged file and not only the changed lines. An old value in the file is reported too.
- For a directory, `.gitignore` is not considered without `--respect-gitignore`, because files such as `.env` are usually listed there. The option needs a git repository and does not enter submodules or nested repositories.
- `--diff` and `--added-only` do not report a second copy of a line that was already in the file. `--diff` needs the common history of the two branches and may not work in a shallow clone.
- `--archives` opens only zip (including relatives such as jar), tar and gzip. An archive can have at most 64 MiB, its unpacked content at most 512 MiB, and archives can be nested at most 3 deep. A damaged or encrypted archive counts as unreadable and gives exit code 2 if there is no other finding. In a parallel scan every core keeps its own archive in memory.
- The rule for URL parameters also reports the public tokens in badge links of READMEs (`badge.svg?token=...`).
- A second copy of a known finding in the same file does not count as new for the baseline. The baseline is always read from the given path and never from the index.
- Calculating fingerprints is slow on purpose. On a machine with four cores, a baseline of 12,600 entries was written in about 55 seconds.
- `.sieve-scan-allow` is read from the root of the scanned directory and not looked up in parent directories. Those in subdirectories need `include`.
- The assignment rules do not report values that are shorter than 8 characters, contain spaces or consist only of letters. The length is counted in characters and every alphabet counts as letters, including punctuation outside ASCII and emoji. `_`, `-`, `.`, `/` and `:` alone do not make a value count as a password.
- In values without quotes, characters such as dots, commas and parentheses count as code, and the value is not reported.
- In languages written without spaces, plain text with digits (such as `"密码至少8个字符"`) can cause a false alarm, because it cannot be told apart from a password of letters and digits.
- Types in the forms `name: Type = value` and `module::Type` are not reported. A type with a digit in its name that stands alone at the end of a line (`token: Pkcs8V1Der`) is reported, because it looks the same as a password in YAML.
- File paths with a placeholder, such as `{directory}/key-1.pem`, are not reported. Paths with digits and without a placeholder can be reported.
- No mode scans symbolic links or submodules.
- The assignment rules look at values whose name contains `password`, `passwd`, `pwd`, `passphrase`, `secret`, `token`, `credential`, `api_key`, `access_key`, `private_key`, `auth_key`, `encryption_key`, `signing_key` or `master_key`. The forms `DB_PASS` and `dbPass` are recognised. A plain `KEY` is not, because it is common in ordinary mappings.
- Values whose name ends in `count`, `length`, `limit`, `name`, `size`, `tokenizer` or `type` (`token_count`, `secretName`) are not reported by the assignment rules, because they describe a property of a secret and not the secret.
- A value passed to a function is reported in these cases: the function only converts it (known names such as `String::from`, `Some` and `[]byte`), a quoted secret name stands directly before it, or the name of the function ends in a secret name. Values without a name, such as `connect("server", "password1")`, are not reported. In Go only `string` is recognised as the type.
- Functions with a word such as `get`, `read`, `find`, `load` or `create` in their name (`get_password("db-1")`) are skipped, because they take a name or a path. Calls that take more text after the first argument, such as `set_password("service", "name", password)`, are skipped too. `check_password("...")` and `hash_password("...")` are reported.
- In Python, values with `{` inside `f"..."` are not reported, because they are formed at run time.
- In a connection string without quotes, a password that ends in `;` is not reported, because it looks like an ordinary line of code.
- An unquoted `pass: value` is not reported, because it looks like the `PASS: test_name` lines of test output.
- Unquoted comparisons with `==` are not reported, because the right side is usually a variable.
- Values that start with `$` and contain only letters, digits and underscores count as variables. Inside single quotes this applies only to names in capital letters: `'$ecret...'` is reported, and the same text in double quotes or without quotes is not.
- Short options such as `-p` are not reported, because they also stand for ports and paths. A value after `--password` that contains `/` counts as a file path.
- A short `Bearer` value without the name `Authorization` is not reported, because it cannot be told apart from ordinary text.
- The prefix of a token is not recognised when a letter or digit touches it (`xghp_...`), because it can also occur inside ordinary names.
- Values split over several lines are not joined. Private keys are recognised by their header line.
- UTF-16 files without a byte order mark count as binary, because they contain zero bytes.
- When a directory, staged files or the history are scanned, a file over the size limit causes a warning but does not change the exit code. If a single file or standard input is over the limit, the exit code is 2.
- Paths are compared with upper and lower case told apart. Even where the disk of a Mac does not do this, the line `path Build/` in `.sieve-scan-allow` does not cover the directory `build/`. The finding is reported, not hidden. For `.gitignore` the rules of git itself apply.
- On macOS, a file whose name is written in decomposed Unicode (NFD) appears with the name on disk when a directory is scanned, and with the name composed by git (NFC) in the git modes. An allow line or baseline entry for such a name does not match in the other mode, and the finding is reported again.
- It was tried on Linux, including shell completion in bash, zsh and fish. On macOS 27.3, Apple M4, it was built from source and tried on an APFS disk: the tests, a directory, a single file, standard input, the git modes, the baseline, archives, output formats, the pre-commit hook, and completion in bash 3.2 and zsh. Completion in fish, an exFAT disk and graphical git programs were **not tried** on macOS. The Intel half of the Mac package was tried with Rosetta, not on a real Intel Mac.
- On Windows the tests run on a Windows Server 2022 machine of GitHub, and nobody has used the tool there by hand. Paths in the output and in `.sieve-scan-allow` are written with `/` there too. The pre-commit hook works with Git for Windows. There is no completion script for PowerShell.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The fake keys in the tests are put together from parts at run time. The tests do not use the network. The release steps are in [docs/YAYIN.md](YAYIN.md) (in Turkish), the release notes in [CHANGELOG.md](../CHANGELOG.md). For security problems see [SECURITY.md](../SECURITY.md).
