use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs::File;
use std::io::Read;

use argon2::{Algorithm, Argon2, Block, Params, Version};

use crate::error::ScanError;
use crate::parallel;
use crate::progress::Progress;
use crate::secret::Secret;

#[cfg(test)]
mod tests;

const SALT_BYTES: usize = 16;
const FINGERPRINT_BYTES: usize = 32;
/// Recommended by OWASP for Argon2id. A change needs a new number in the file header.
const MEMORY_KIB: u32 = 19 * 1024;
const PASSES: u32 = 2;
const LANES: u32 = 1;

/// Different for every baseline, so that no table of hashes can be prepared.
#[derive(Clone, Debug, PartialEq)]
pub struct Salt([u8; SALT_BYTES]);

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Fingerprint([u8; FINGERPRINT_BYTES]);

impl Salt {
    pub fn random() -> Result<Self, ScanError> {
        let mut salt = [0; SALT_BYTES];
        File::open("/dev/urandom")
            .and_then(|mut source| source.read_exact(&mut salt))
            .map_err(|error| ScanError::io("read random numbers", error))?;
        Ok(Self(salt))
    }

    pub fn parse(text: &str) -> Option<Self> {
        parse_hex(text).map(Self)
    }
}

impl Fingerprint {
    pub fn parse(text: &str) -> Option<Self> {
        parse_hex(text).map(Self)
    }

    /// `memory` is only scratch space. Reusing it saves asking the system for it again.
    fn of(secret: &Secret, salt: &Salt, memory: &mut Vec<Block>) -> Result<Self, argon2::Error> {
        let params = Params::new(MEMORY_KIB, PASSES, LANES, Some(FINGERPRINT_BYTES))?;
        memory.resize(params.block_count(), Block::default());
        let mut fingerprint = [0; FINGERPRINT_BYTES];
        Argon2::new(Algorithm::Argon2id, Version::V0x13, params).hash_password_into_with_memory(
            &secret.identity(),
            &salt.0,
            &mut fingerprint,
            memory.as_mut_slice(),
        )?;
        Ok(Self(fingerprint))
    }
}

/// Hashes every distinct secret once, on several threads.
pub fn fingerprints<'a>(
    salt: &Salt,
    secrets: impl IntoIterator<Item = &'a Secret>,
) -> Result<HashMap<Secret, Fingerprint>, ScanError> {
    let distinct: Vec<&Secret> = secrets.into_iter().collect::<HashSet<_>>().into_iter().collect();
    let progress = Progress::new("fingerprints computed", Some(distinct.len()));
    let hashed = parallel::map_with(&distinct, Vec::new, |memory, &secret| {
        let fingerprint = Fingerprint::of(secret, salt, memory);
        progress.advance();
        Ok((secret.clone(), fingerprint?))
    });
    hashed.into_iter().collect::<Result<_, argon2::Error>>().map_err(hash_error)
}

fn hash_error(reason: impl fmt::Display) -> ScanError {
    ScanError::Baseline(format!("cannot compute fingerprints: {reason}"))
}

impl fmt::Display for Salt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_hex(&self.0, f)
    }
}

impl fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_hex(&self.0, f)
    }
}

fn write_hex(bytes: &[u8], f: &mut fmt::Formatter<'_>) -> fmt::Result {
    bytes.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
}

fn parse_hex<const LENGTH: usize>(text: &str) -> Option<[u8; LENGTH]> {
    let (pairs, []) = text.as_bytes().as_chunks::<2>() else {
        return None;
    };
    if pairs.len() != LENGTH {
        return None;
    }
    let mut bytes = [0; LENGTH];
    for (byte, [high, low]) in bytes.iter_mut().zip(pairs) {
        *byte = hex_digit(*high)? << 4 | hex_digit(*low)?;
    }
    Some(bytes)
}

/// Only lower case, because entries are compared as written.
fn hex_digit(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        _ => None,
    }
}
