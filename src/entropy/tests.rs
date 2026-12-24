use super::*;

#[test]
fn repeated_or_empty_data_has_no_entropy() {
    assert_eq!(bits_per_byte(b""), 0.0);
    assert_eq!(bits_per_byte(b"aaaaaaaa"), 0.0);
}

#[test]
fn evenly_spread_bytes_reach_the_expected_value() {
    assert_eq!(bits_per_byte(b"abab"), 1.0);
    assert_eq!(bits_per_byte(b"0123456789abcdef"), 4.0);
}
