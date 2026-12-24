use std::ops::Range;

use regex::bytes::{Regex, RegexBuilder};

use crate::entropy;

#[cfg(test)]
mod tests;

/// In characters. The patterns count bytes, which is never less.
const MIN_LITERAL_LENGTH: usize = 8;
const MIN_LITERAL_ENTROPY: f64 = 2.0;
/// Hexadecimal text cannot exceed 4.0 bits, so hashes stay below this.
const MIN_RANDOM_ENTROPY: f64 = 4.5;
/// Longer runs are embedded images or bundles rather than keys.
const MAX_RANDOM_LENGTH: usize = 200;
const MIN_HASH_LENGTH: usize = 32;

/// Endings of names whose value says something about a secret without being one.
const DESCRIPTIVE_ENDINGS: &[&str] = &["count", "length", "limit", "name", "size", "tokenizer", "type"];

const FORMATTED_PREFIXES: &[&[u8]] = &[b"f", b"fr", b"rf"];

/// What a value must show, beyond matching the pattern, to be reported.
#[derive(Clone, Copy)]
enum Evidence {
    /// The format is distinctive enough.
    Format,
    /// Not a variable reference such as `${PASSWORD}`.
    NotReference,
    /// Also not a plain word such as `access_token`.
    Literal,
    /// Also not under a name such as `token_count`, which only describes a secret.
    Assigned,
    /// Also not a type or a path in source code, such as `base64::Encoded`.
    AssignedBare,
    /// Looks randomly generated.
    Random,
}

/// Words that make a name secret wherever they appear in it.
macro_rules! keyword {
    () => {
        concat!(
            r"(?:passw(?:or)?d|passphrase|pwd|secret|token|credential",
            r"|(?:api|access|private|auth|encryption|signing|master)[_-]?key)"
        )
    };
}

/// `DB_PASS` or `dbPass`, but not `bypass` or `passenger`.
macro_rules! abbreviated_password {
    () => {
        r"(?:_pass|(?-i:[a-z0-9]Pass))\b"
    };
}

pub const PRIVATE_KEY: &str = "private-key";
/// Compiled size, so that a pattern in a repository cannot exhaust the memory.
const MAX_CUSTOM_RULE_BYTES: usize = 1024 * 1024;

struct Definition {
    id: &'static str,
    evidence: Evidence,
    pattern: &'static str,
}

/// Ordered from specific to general: the first rule to claim a value names it.
/// Every pattern captures the secret itself in group 1. Token prefixes may follow
/// `_`, which `\b` alone does not accept as a boundary.
const DEFINITIONS: &[Definition] = &[
    Definition {
        id: PRIVATE_KEY,
        evidence: Evidence::Format,
        pattern: r"(-----BEGIN (?:[A-Z0-9]+ )*PRIVATE KEY(?: BLOCK)?-----)",
    },
    Definition {
        id: "aws-access-key-id",
        evidence: Evidence::Format,
        pattern: r"(?:\b|_)((?:AKIA|ASIA)[A-Z2-7]{16})(?:\b|_)",
    },
    Definition {
        id: "aws-secret-access-key",
        evidence: Evidence::Format,
        pattern: r#"(?i)aws_?secret_?(?:access_?)?key["']?\s*[:=]\s*["']?([a-z0-9/+]{40})(?:[^a-z0-9/+=]|$)"#,
    },
    Definition {
        id: "github-token",
        evidence: Evidence::Format,
        pattern: r"(?:\b|_)(gh[opusr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{60,})",
    },
    Definition {
        id: "gitlab-token",
        evidence: Evidence::Format,
        pattern: r"(?:\b|_)(glpat-[A-Za-z0-9_-]{20,})",
    },
    Definition {
        id: "slack-token",
        evidence: Evidence::Format,
        pattern: r"(?:\b|_)(xox[abeoprs]-[A-Za-z0-9-]{20,})",
    },
    Definition {
        id: "slack-webhook",
        evidence: Evidence::Format,
        pattern: r"hooks\.slack\.com/services/(T[A-Z0-9]+/B[A-Z0-9]+/[A-Za-z0-9]{20,})",
    },
    Definition {
        id: "stripe-key",
        evidence: Evidence::Format,
        pattern: r"(?:\b|_)([sr]k_(?:live|test)_[A-Za-z0-9]{16,})",
    },
    Definition {
        id: "google-api-key",
        evidence: Evidence::Format,
        pattern: r"(?:\b|_)(AIza[A-Za-z0-9_-]{35})",
    },
    Definition {
        id: "anthropic-api-key",
        evidence: Evidence::Format,
        pattern: r"(?:\b|_)(sk-ant-[A-Za-z0-9_-]{20,})",
    },
    Definition {
        id: "openai-api-key",
        evidence: Evidence::Format,
        pattern: r"(?:\b|_)(sk-(?:proj|svcacct|admin)-[A-Za-z0-9_-]{20,}|sk-[A-Za-z0-9]{48})",
    },
    Definition {
        id: "npm-token",
        evidence: Evidence::Format,
        pattern: r"(?:\b|_)(npm_[A-Za-z0-9]{36})(?:\b|_)",
    },
    Definition {
        id: "telegram-bot-token",
        evidence: Evidence::Format,
        pattern: r"(?:\b|_)([0-9]{8,10}:AA[A-Za-z0-9_-]{33})",
    },
    Definition {
        id: "jwt",
        evidence: Evidence::Format,
        pattern: r"(?:\b|_)(eyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,})",
    },
    Definition {
        id: "url-password",
        evidence: Evidence::NotReference,
        pattern: r#"[A-Za-z][A-Za-z0-9+.-]*://[^\s/:@"']*:([^\s/@"']{3,})@"#,
    },
    Definition {
        id: "authorization-header",
        evidence: Evidence::Literal,
        pattern: r#"(?i)\bauthorization["']?\s*[:=,]\s*["'`]?(?:bearer|basic|token)\s+([\w.~+/=-]{8,})"#,
    },
    Definition {
        id: "xml-element",
        evidence: Evidence::Assigned,
        pattern: concat!(
            r"(?i)<(?:[\w.:-]*",
            keyword!(),
            r"[\w.-]*|(?:[\w.:-]*[.:_-])?pass)(?:\s[^<>]*)?>([^\s<>]{8,})</",
        ),
    },
    Definition {
        id: "command-argument",
        evidence: Evidence::Literal,
        pattern: concat!(
            r"(?i)--(?:[\w-]*",
            keyword!(),
            r"|(?:[\w-]*-)?pass)[ \t]+",
            // A slash means a path, a leading dash the next option.
            r#"["']?([^\s"'`(){}\[\]<>;,/-][^\s"'`(){}\[\]<>;,/]{7,})(?:[\s"'`;,)]|$)"#,
        ),
    },
    Definition {
        id: "connection-string",
        evidence: Evidence::Literal,
        pattern: concat!(
            // An opening quote and other settings, as in `"Server=x;Password=..."`.
            r#"(?i)["'`](?:[\w .-]+=[^;"'`]*[;\s])*?\s*(?:password|pwd)\s*=\s*"#,
            r#"([^\s;"'`]{7,}[^\s;"'`\\])\s*\\?[;"'`]"#,
        ),
    },
    Definition {
        id: "quoted-assignment",
        evidence: Evidence::Assigned,
        pattern: concat!(
            r"(?i)(?:",
            keyword!(),
            r"[\w-]*|",
            abbreviated_password!(),
            r"|\bpass\b)",
            // Closing quote and bracket of the name, as in `config["password"]`.
            r#"\\?["']?\]?"#,
            // Go puts the type before `=`, Rust and TypeScript after a colon.
            r#"(?:\s+string\s*=|\s*(?::\s*&?(?:'static\s+)?\w+\s*=|=>|:=|\|\|=|[!=]?={1,2}|:))\s*"#,
            // Prefix of a Python or Rust literal, as in `b"..."` and `r#"..."#`.
            r##"(?:[bfru]{1,2}#{0,3})?"##,
            r#"\\?["'`]([^\s"'`]{7,}[^\s"'`\\])\\?["'`]"#,
        ),
    },
    Definition {
        id: "php-define",
        evidence: Evidence::Literal,
        pattern: concat!(
            r#"(?i)\bdefine\(\s*["'][\w-]*(?:"#,
            keyword!(),
            r"[\w-]*|",
            abbreviated_password!(),
            r#")["']\s*,\s*["']([^\s"']{8,})["']"#,
        ),
    },
    Definition {
        id: "unquoted-assignment",
        evidence: Evidence::AssignedBare,
        pattern: concat!(
            r"(?i)(?:",
            keyword!(),
            r"[\w-]*|",
            abbreviated_password!(),
            r")\s*[:=]\s*",
            // Brackets, dots and separators mean code such as `config.token`, not a value.
            r#"([^\s"'`(){}\[\]<>;,.:=&][^\s"'`(){}\[\]<>;,.]{7,})(?:\s|$)"#,
        ),
    },
    Definition {
        id: "high-entropy",
        evidence: Evidence::Random,
        pattern: r"(?:\bsha(?:256|384|512)-[A-Za-z0-9+/=]+)|([A-Za-z0-9+/_-]{32,}={0,2})",
    },
];

pub struct Rule {
    pub id: String,
    regex: Regex,
    evidence: Evidence,
}

impl Rule {
    /// A rule written by the user. Its first group, if any, selects the secret.
    pub fn custom(id: &str, pattern: &str) -> Result<Self, String> {
        let regex = RegexBuilder::new(pattern)
            .size_limit(MAX_CUSTOM_RULE_BYTES)
            .build()
            .map_err(|error| format!("invalid pattern: {error}"))?;
        if regex.is_match(b"") {
            return Err("the pattern also matches empty text".to_owned());
        }
        Ok(Self { id: id.to_owned(), regex, evidence: Evidence::Format })
    }

    /// Positions of the values on this line that look like secrets.
    pub fn secrets_in<'a>(&'a self, line: &'a [u8]) -> impl Iterator<Item = Range<usize>> + 'a {
        self.regex.captures_iter(line).filter_map(|captures| {
            let whole = captures.get(0)?;
            let secret = if self.regex.captures_len() > 1 { captures.get(1)? } else { whole };
            let candidate = Candidate { line, start: whole.start(), secret: secret.range() };
            let is_secret = !secret.is_empty() && self.evidence.is_met_by(&candidate);
            is_secret.then_some(candidate.secret)
        })
    }
}

/// A match on a line. It starts with the name and ends with the secret.
struct Candidate<'a> {
    line: &'a [u8],
    start: usize,
    secret: Range<usize>,
}

impl Candidate<'_> {
    fn value(&self) -> &[u8] {
        &self.line[self.secret.clone()]
    }

    fn is_literal(&self) -> bool {
        let quoting = Quoting::before(self.line, self.secret.start);
        !is_reference(self.value(), quoting) && is_literal_secret(self.value())
    }

    fn has_descriptive_name(&self) -> bool {
        describes_secret(&self.line[self.start..self.secret.start])
    }

    fn is_type_name(&self) -> bool {
        is_type_name(self.value(), &self.line[self.secret.end..])
    }
}

impl Evidence {
    fn is_met_by(self, candidate: &Candidate) -> bool {
        match self {
            Self::Format => true,
            Self::NotReference => !is_reference(candidate.value(), Quoting::Other),
            Self::Literal => candidate.is_literal(),
            Self::Assigned => candidate.is_literal() && !candidate.has_descriptive_name(),
            Self::AssignedBare => {
                candidate.is_literal() && !candidate.has_descriptive_name() && !candidate.is_type_name()
            }
            Self::Random => is_random(candidate.value()),
        }
    }
}

pub fn ids() -> impl Iterator<Item = &'static str> {
    DEFINITIONS.iter().map(|definition| definition.id)
}

pub fn compile() -> Result<Vec<Rule>, regex::Error> {
    DEFINITIONS.iter().map(compile_one).collect()
}

fn compile_one(definition: &Definition) -> Result<Rule, regex::Error> {
    // Without Unicode mode the patterns also work on files that are not UTF-8.
    let regex = RegexBuilder::new(definition.pattern).unicode(false).build()?;
    Ok(Rule { id: definition.id.to_owned(), regex, evidence: definition.evidence })
}

/// `text` starts with a name, possibly after the `<` of an XML element.
fn describes_secret(text: &[u8]) -> bool {
    let text = text.strip_prefix(b"<").unwrap_or(text);
    let is_part_of_name = |byte: &u8| is_name_byte(*byte) || *byte == b'-';
    let end = text.iter().position(|byte| !is_part_of_name(byte)).unwrap_or(text.len());
    let name = text[..end].to_ascii_lowercase();
    DESCRIPTIVE_ENDINGS.iter().any(|ending| name.ends_with(ending.as_bytes()))
}

#[derive(Clone, Copy, PartialEq)]
enum Quoting {
    Single,
    /// A Python literal such as `f"{user}-1"`.
    Formatted,
    Other,
}

impl Quoting {
    fn before(line: &[u8], start: usize) -> Self {
        let Some((quote, before)) = line[..start].split_last() else {
            return Self::Other;
        };
        let before = before.strip_suffix(b"\\").unwrap_or(before);
        let prefix_length = before.iter().rev().take_while(|byte| byte.is_ascii_alphabetic()).count();
        let prefix = before[before.len() - prefix_length..].to_ascii_lowercase();
        match quote {
            b'"' | b'\'' if FORMATTED_PREFIXES.contains(&prefix.as_slice()) => Self::Formatted,
            b'\'' => Self::Single,
            _ => Self::Other,
        }
    }
}

fn is_reference(value: &[u8], quoting: Quoting) -> bool {
    is_wrapped(value, b"{", b"}")
        || is_wrapped(value, b"<", b">")
        || is_wrapped(value, b"%", b"%")
        || is_wrapped(value, b"$(", b")")
        || is_variable(value, quoting)
        || (quoting == Quoting::Formatted && value.contains(&b'{'))
        || is_path_template(value)
        || contains(value, b"${")
        || contains(value, b"{{")
}

fn is_wrapped(value: &[u8], open: &[u8], close: &[u8]) -> bool {
    value.starts_with(open) && value.ends_with(close)
}

/// Shells do not expand `$name` in single quotes, so there it may be a password.
/// Conventional upper case names still count, because Compose files expand them.
fn is_variable(value: &[u8], quoting: Quoting) -> bool {
    let Some(name) = value.strip_prefix(b"$") else {
        return false;
    };
    let is_name = name.iter().copied().all(is_name_byte);
    let has_lowercase = name.iter().any(u8::is_ascii_lowercase);
    is_name && !(quoting == Quoting::Single && has_lowercase)
}

fn contains(value: &[u8], part: &[u8]) -> bool {
    value.windows(part.len()).any(|window| window == part)
}

/// A path such as `{directory}/key-1.pem`, which only names where a key is stored.
fn is_path_template(value: &[u8]) -> bool {
    let mut has_placeholder = false;
    let mut rest = value;
    while let Some((&first, tail)) = rest.split_first() {
        rest = if first == b'{' {
            has_placeholder = true;
            match skip_placeholder(tail) {
                Some(after) => after,
                None => return false,
            }
        } else if is_name_byte(first) || b"./-".contains(&first) {
            tail
        } else {
            return false;
        };
    }
    has_placeholder && value.contains(&b'/')
}

/// Takes the text after `{` and returns the text after `}`.
fn skip_placeholder(text: &[u8]) -> Option<&[u8]> {
    let end = text.iter().position(|&byte| !is_name_byte(byte))?;
    text[end..].strip_prefix(b"}")
}

fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// `rest` is the line after the value: `name: Type = value` declares a type.
fn is_type_name(value: &[u8], rest: &[u8]) -> bool {
    rest.trim_ascii_start().starts_with(b"=") || is_qualified_name(value)
}

/// Names joined by `::`, such as `module::Type`.
fn is_qualified_name(value: &[u8]) -> bool {
    let text = String::from_utf8_lossy(value);
    text.contains("::") && text.split("::").all(is_identifier)
}

fn is_identifier(name: &str) -> bool {
    !name.starts_with(|first: char| first.is_ascii_digit())
        && !name.is_empty()
        && name.bytes().all(is_name_byte)
}

fn is_literal_secret(value: &[u8]) -> bool {
    let text = String::from_utf8_lossy(value);
    text.chars().count() >= MIN_LITERAL_LENGTH
        && !text.chars().all(is_word_character)
        && entropy::bits_per_byte(value) >= MIN_LITERAL_ENTROPY
}

/// Any other alphabet counts as letters, including combining marks and bytes that
/// are not UTF-8. Digits of every alphabet do not.
fn is_word_character(character: char) -> bool {
    if character.is_ascii() {
        character.is_ascii_alphabetic() || "_-./:".contains(character)
    } else {
        !character.is_numeric()
    }
}

fn is_random(value: &[u8]) -> bool {
    value.len() <= MAX_RANDOM_LENGTH
        && !has_hash_segment(value)
        && value.iter().any(u8::is_ascii_lowercase)
        && value.iter().any(u8::is_ascii_uppercase)
        && value.iter().any(u8::is_ascii_digit)
        && entropy::bits_per_byte(value) >= MIN_RANDOM_ENTROPY
}

/// Recognizes links to a commit, such as `com/user/project/blob/<hash>/src`.
fn has_hash_segment(value: &[u8]) -> bool {
    value
        .split(|&byte| byte == b'/')
        .any(|segment| segment.len() >= MIN_HASH_LENGTH && segment.iter().all(u8::is_ascii_hexdigit))
}
