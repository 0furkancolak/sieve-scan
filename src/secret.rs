use std::fmt;

#[cfg(test)]
mod tests;

const HIDDEN: &str = "****";
const VISIBLE_PREFIX: usize = 4;
/// Four visible characters would give away too much of anything shorter.
const MIN_LENGTH_FOR_PREFIX: usize = 20;

/// A value found by a rule. It can only be printed masked.
#[derive(Clone, Eq, Hash, PartialEq)]
pub struct Secret {
    value: Vec<u8>,
    /// Text that belongs to the value but was not matched, such as the lines below
    /// the header of a private key.
    continuation: Vec<u8>,
}

impl Secret {
    pub fn new(value: &[u8], continuation: &[u8]) -> Self {
        Self { value: value.to_vec(), continuation: continuation.to_vec() }
    }

    /// Everything that tells this secret from another. The length keeps the two parts
    /// apart. For hashing only.
    pub fn identity(&self) -> Vec<u8> {
        let length = (self.value.len() as u64).to_le_bytes();
        [length.as_slice(), &self.value, &self.continuation].concat()
    }

    pub fn has_continuation(&self) -> bool {
        !self.continuation.is_empty()
    }

    /// Never reveals the length, and reveals at most the first four bytes.
    pub fn masked(&self) -> String {
        if self.value.len() < MIN_LENGTH_FOR_PREFIX {
            return HIDDEN.to_owned();
        }
        format!("{}{HIDDEN}", self.value[..VISIBLE_PREFIX].escape_ascii())
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.masked())
    }
}
