use super::*;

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
