#[cfg(test)]
mod tests;

const HIDDEN: &str = "****";
const VISIBLE_PREFIX: usize = 4;
/// Four visible characters would give away too much of anything shorter.
const MIN_LENGTH_FOR_PREFIX: usize = 20;

/// Never reveals the length, and reveals at most the first four bytes.
pub fn mask(secret: &[u8]) -> String {
    if secret.len() < MIN_LENGTH_FOR_PREFIX {
        return HIDDEN.to_owned();
    }
    format!("{}{HIDDEN}", secret[..VISIBLE_PREFIX].escape_ascii())
}
