pub const VERSION: &str = concat!("sieve-scan ", env!("CARGO_PKG_VERSION"), "\n");

pub const HELP: &str = "\
Finds keys and passwords in files and prints them masked.

Usage:
  sieve-scan [PATH]    scan a directory or a single file (default: .)
  sieve-scan -         scan standard input
  sieve-scan --staged [--added-only]
                       scan the files staged in git
  sieve-scan --diff COMMIT
                       scan the lines that the current branch added since it
                       left COMMIT, such as `origin/main`
  sieve-scan --history [--since COMMIT]
                       scan every version of every file, and every commit
                       message, in the git history

  sieve-scan rules           list the rules
  sieve-scan explain RULE    what a rule finds and what to do after a leak
  sieve-scan init            create a sample .sieve-scan-allow
  sieve-scan hook            print a pre-commit hook, without installing it
  sieve-scan completions SHELL
                             print completions for `bash`, `zsh` or `fish`

Options:
  --staged            read staged content from the git index, not the working tree
  --added-only        with --staged, only lines that the file did not have before
  --since COMMIT      with --history, only commits after this one on the current branch
  --respect-gitignore skip files that git ignores, unless they are tracked
  --baseline FILE     do not report findings listed in this file
  --write-baseline FILE
                      accept all current findings and write them to this file
  --reason TEXT       with --write-baseline, why the new entries are accepted
  --until DATE        with --write-baseline, the last day on which the new entries
                      are accepted, such as 2027-01-31
  --format FORMAT     `text` (default), `json`, `sarif`, `html` or `github`, which
                      shows findings as annotations in GitHub Actions
  --fail-on SEVERITY  exit with 0 if every finding is below `low` (default), `medium`,
                      `high` or `critical`
  --max-size SIZE     skip larger files; bytes or a number with K, M or G
                      (default: 5M, max: 1G)
  --archives          also scan the files inside zip, tar and gzip files
  --timeout SECONDS   stop if git does not answer in time (default: 30, max: 3600)
  -V, --version       show the version
  -h, --help          show this help

False alarms:
  Add a `sieve-scan:allow` comment to the line, optionally with a last day as in
  `sieve-scan:allow until=2027-01-31`, or list a path or rule in
  .sieve-scan-allow. With --staged, --diff and --history this file is read from
  the git index, so run `git add` after changing it.

Settings in .sieve-scan-allow, one per line:
  path <pattern>                    do not scan these files
  rule <id>                         do not report this rule
  severity <id> <level>             change how severe findings of this rule are
  define <id> <regular expression>  report matches, or group 1 if there is one
  include <directory>               also use `path` and `rule` lines from there

Exit codes:
  0  nothing found
  1  at least one finding, or one that --fail-on asks for
  2  the scan failed or could not read every file
";
