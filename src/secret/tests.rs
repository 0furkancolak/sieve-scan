use super::*;

fn mask(value: &[u8]) -> String {
    Secret::new(value, b"").masked()
}

#[test]
fn short_secrets_are_hidden_completely() {
    assert_eq!(mask(b""), "****");
    assert_eq!(mask(&[b'a'; 19]), "****");
}

#[test]
fn long_secrets_show_only_a_prefix() {
    assert_eq!(mask(b"abcdefghijklmnopqrstuvwxyz"), "abcd****");
}

#[test]
fn terminal_control_bytes_are_escaped() {
    let secret = [b"\x1b[2J".as_slice(), &[0xff; 20]].concat();
    assert_eq!(mask(&secret), "\\x1b[2J****");
}

#[test]
fn debug_output_is_masked() {
    let secret = Secret::new(concat!("notreal", "123").as_bytes(), b"more");
    assert_eq!(format!("{secret:?}"), "****");
}
