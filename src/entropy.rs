#[cfg(test)]
mod tests;

/// Shannon entropy in bits per byte: 0.0 for a repeated byte, 8.0 at most.
pub fn bits_per_byte(data: &[u8]) -> f64 {
    let mut counts = [0usize; 256];
    for &byte in data {
        counts[usize::from(byte)] += 1;
    }
    let total = data.len() as f64;
    counts
        .iter()
        .filter(|&&count| count > 0)
        .map(|&count| count as f64 / total)
        .map(|share| -share * share.log2())
        .sum()
}
