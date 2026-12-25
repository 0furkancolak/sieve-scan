//! Decides whether a value that fits a pattern looks like a secret.

use std::ops::Range;

use crate::entropy;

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

/// In the name of a function: its argument is a name, a path or source text, and the
/// secret is at most the result.
const LOOKUP_WORDS: &[&str] = &[
    "create", "delete", "describe", "expect", "fetch", "find", "from", "get", "has", "is", "list", "load",
    "lookup", "next", "parse", "peek", "query", "raw", "read", "remove", "request", "resolve", "retrieve",
];

const FORMATTED_PREFIXES: &[&[u8]] = &[b"f", b"fr", b"rf"];

/// What a value must show, beyond matching the pattern, to be reported.
#[derive(Clone, Copy)]
pub enum Evidence {
    /// The format is distinctive enough.
    Format,
    /// Not a variable reference such as `${PASSWORD}`.
    NotReference,
    /// Also not a plain word such as `access_token`.
    Literal,
    /// Also not under a name such as `token_count`, which only describes a secret.
    Assigned,
    /// Also not given to a function such as `get_password`, which takes a name.
    Received,
    /// Also not a type or a path in source code, such as `base64::Encoded`.
    AssignedBare,
    /// Looks randomly generated.
    Random,
}

/// A match on a line. It starts with the name and ends with the secret.
pub struct Candidate<'a> {
    pub line: &'a [u8],
    pub start: usize,
    pub secret: Range<usize>,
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

    fn is_lookup(&self) -> bool {
        words(name_in(&self.line[self.start..self.secret.start]))
            .any(|word| LOOKUP_WORDS.iter().any(|lookup| word.eq_ignore_ascii_case(lookup.as_bytes())))
    }

    fn is_type_name(&self) -> bool {
        is_type_name(self.value(), &self.line[self.secret.end..])
    }
}

impl Evidence {
    pub fn is_met_by(self, candidate: &Candidate) -> bool {
        match self {
            Self::Format => true,
            Self::NotReference => !is_reference(candidate.value(), Quoting::Other),
            Self::Literal => candidate.is_literal(),
            Self::Assigned => candidate.is_literal() && !candidate.has_descriptive_name(),
            Self::Received => {
                candidate.is_literal() && !candidate.has_descriptive_name() && !candidate.is_lookup()
            }
            Self::AssignedBare => {
                candidate.is_literal() && !candidate.has_descriptive_name() && !candidate.is_type_name()
            }
            Self::Random => is_random(candidate.value()),
        }
    }
}

/// `text` starts with a name, possibly after the `<` of an XML element or the
/// bracket and quote of a function argument.
fn describes_secret(text: &[u8]) -> bool {
    let name = name_in(text).to_ascii_lowercase();
    DESCRIPTIVE_ENDINGS.iter().any(|ending| name.ends_with(ending.as_bytes()))
}

/// The first name in the text.
fn name_in(text: &[u8]) -> &[u8] {
    let is_part_of_name = |byte: &u8| is_name_byte(*byte) || *byte == b'-';
    let start = text.iter().position(is_part_of_name).unwrap_or(text.len());
    let text = &text[start..];
    let end = text.iter().position(|byte| !is_part_of_name(byte)).unwrap_or(text.len());
    &text[..end]
}

/// Splits `get_password`, `getPassword` and `HTTPGetPassword` into words.
fn words(name: &[u8]) -> impl Iterator<Item = &[u8]> {
    name.split(|&byte| byte == b'_' || byte == b'-').flat_map(|part| {
        let starts = (1..part.len()).filter(|&index| starts_word(part, index));
        let ends = starts.clone().chain([part.len()]);
        [0].into_iter().chain(starts).zip(ends).map(|(start, end)| &part[start..end])
    })
}

fn starts_word(part: &[u8], index: usize) -> bool {
    let next_is_lower = part.get(index + 1).is_some_and(u8::is_ascii_lowercase);
    part[index].is_ascii_uppercase() && (!part[index - 1].is_ascii_uppercase() || next_is_lower)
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
