use super::*;

/// The standard check value of CRC-32.
#[test]
fn crc32_gives_the_published_value() {
    assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    assert_eq!(&base62(0), b"000000");
    assert_eq!(&base62(61), b"00000z");
}

#[test]
fn a_changed_token_has_a_wrong_checksum() {
    // A made up body. The checksum is computed, so no token appears in the source.
    let random = "FAKE0".repeat(6);
    let checksum = String::from_utf8(base62(crc32(random.as_bytes())).to_vec()).unwrap();
    let valid = ["gh", "p_", &random, &checksum].concat();
    assert_eq!(check(GITHUB_TOKEN, valid.as_bytes()), Checksum::Valid);
    let changed = ["gh", "p_", "0", &random[1..], &checksum].concat();
    assert_eq!(check(GITHUB_TOKEN, changed.as_bytes()), Checksum::Mismatch);
}

#[test]
fn other_formats_are_not_judged() {
    let longer = ["gh", "p_", &"FAKE0".repeat(8)].concat();
    let fine_grained = ["github", "_pat_", &"FAKE0".repeat(13)].concat();
    for token in [longer, fine_grained, String::new()] {
        assert_eq!(check(GITHUB_TOKEN, token.as_bytes()), Checksum::Unknown);
    }
    assert_eq!(check("npm-token", &[b'a'; 40]), Checksum::Unknown);
}
