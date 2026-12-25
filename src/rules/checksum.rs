//! Some token formats end with a checksum, so a made up token can be recognized
//! without asking the service.

#[cfg(test)]
mod tests;

const GITHUB_TOKEN: &str = "github-token";
const GITHUB_PREFIX_LENGTH: usize = "ghp_".len();
const GITHUB_RANDOM_LENGTH: usize = 30;
const GITHUB_CHECKSUM_LENGTH: usize = 6;
const BASE62_DIGITS: &[u8; 62] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz"; // sieve-scan:allow
/// Reversed form of the polynomial that zip, PNG and Ethernet use.
const CRC32_POLYNOMIAL: u32 = 0xedb8_8320;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Checksum {
    /// The format has none, or not one that is documented.
    Unknown,
    Valid,
    Mismatch,
}

pub fn check(rule: &str, secret: &[u8]) -> Checksum {
    if rule != GITHUB_TOKEN {
        return Checksum::Unknown;
    }
    check_github(secret)
}

/// Classic tokens only, such as `ghp_`. Longer kinds have a different format.
fn check_github(token: &[u8]) -> Checksum {
    let body = token.get(GITHUB_PREFIX_LENGTH..).unwrap_or_default();
    if body.len() != GITHUB_RANDOM_LENGTH + GITHUB_CHECKSUM_LENGTH || token.starts_with(b"github_") {
        return Checksum::Unknown;
    }
    let (random, checksum) = body.split_at(GITHUB_RANDOM_LENGTH);
    if base62(crc32(random)) == checksum { Checksum::Valid } else { Checksum::Mismatch }
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..u8::BITS {
            let is_odd = crc & 1 == 1;
            crc >>= 1;
            if is_odd {
                crc ^= CRC32_POLYNOMIAL;
            }
        }
    }
    !crc
}

/// Padded with zeros on the left.
fn base62(mut number: u32) -> [u8; GITHUB_CHECKSUM_LENGTH] {
    let mut digits = [b'0'; GITHUB_CHECKSUM_LENGTH];
    for digit in digits.iter_mut().rev() {
        *digit = BASE62_DIGITS[(number % 62) as usize];
        number /= 62;
    }
    digits
}
