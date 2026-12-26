# Changelog

## 0.2.0

- The licence is Apache-2.0 instead of MIT
- A setup program for Windows and a `.deb` package for Debian and Ubuntu
- The Mac package also runs on Macs with an Intel processor.
- Package for Windows (x86_64).
- Installation with Homebrew and Scoop.

## 0.1.0

The first version.

- Scans a directory, a file, standard input, staged files, the lines a branch added, or the whole git history with
  its commit messages. Can look inside zip, tar and gzip files.
- 87 built-in rules for the keys of services, assigned values, values passed to functions and random text. Projects
  can add their own.
- Every finding has a severity, and `--fail-on` chooses which ones give exit code 1.
- Text, JSON, SARIF, HTML and GitHub annotation output. Values are always masked.
- False alarms can be allowed by line, path or rule, and known findings accepted in a baseline with a reason and a
  last day.
- `rules`, `explain`, `init`, `hook` and `completions` commands.
