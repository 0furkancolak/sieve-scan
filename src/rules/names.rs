//! Parts that several patterns share.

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

/// What stands between a name and a quoted value. Go puts the type before `=`, Rust
/// and TypeScript after a colon.
macro_rules! assignment_operator {
    () => {
        r#"(?:\s+string\s*=|\s*(?::\s*&?(?:'static\s+)?\w+\s*=|=>|:=|\|\|=|[!=]?={1,2}|:))\s*"#
    };
}
