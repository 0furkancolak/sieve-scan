use super::*;

fn secret(value: &str, continuation: &str) -> Secret {
    Secret::new(value.as_bytes(), continuation.as_bytes())
}

#[test]
fn hex_is_read_back() {
    let salt = Salt::random().unwrap();
    assert_eq!(Salt::parse(&salt.to_string()), Some(salt));
    for broken in ["", "00", &"0g".repeat(SALT_BYTES), &"AB".repeat(SALT_BYTES), &"ş".repeat(SALT_BYTES)] {
        assert_eq!(Salt::parse(broken), None);
    }
}

/// A changed cost would silently make every existing baseline useless.
#[test]
fn fingerprints_do_not_change_between_versions() {
    let salt = Salt([7; SALT_BYTES]);
    let fingerprint = Fingerprint::of(&secret("notreal123", ""), &salt, &mut Vec::new()).unwrap();
    let expected = "ddebd7d7b8634e846c3c85e766ca0c45fa3506d41da84015de7c8919f04c7d23";
    assert_eq!(fingerprint.to_string(), expected);
}

#[test]
fn salt_value_and_continuation_all_matter() {
    let secrets = [secret("ab", ""), secret("a", "b"), secret("ab", "c"), secret("ac", "")];
    let first = fingerprints(&Salt([1; SALT_BYTES]), secrets.iter()).unwrap();
    let second = fingerprints(&Salt([2; SALT_BYTES]), secrets.iter()).unwrap();
    let distinct: HashSet<_> = first.values().chain(second.values()).collect();
    assert_eq!(distinct.len(), 2 * secrets.len());
}

#[test]
fn repeated_secrets_share_a_fingerprint() {
    let repeated = [secret("a", ""), secret("a", "")];
    assert_eq!(fingerprints(&Salt([1; SALT_BYTES]), repeated.iter()).unwrap().len(), 1);
    assert!(fingerprints(&Salt([1; SALT_BYTES]), std::iter::empty()).unwrap().is_empty());
}
