use super::*;

const LIMIT: u64 = 10_000;

fn read_repeated(byte: u8, length: u64) -> Content {
    read(&mut io::repeat(byte).take(length), LIMIT).unwrap()
}

fn read_bytes(mut bytes: &[u8]) -> Content {
    read(&mut bytes, LIMIT).unwrap()
}

#[test]
fn accepts_text_up_to_the_limit() {
    assert!(matches!(read_repeated(b'a', LIMIT), Content::Text(_)));
    assert_eq!(read_repeated(b'a', LIMIT + 1), Content::TooLarge);
}

#[test]
fn endless_input_is_cut_off() {
    assert_eq!(read(&mut io::repeat(b'a'), LIMIT).unwrap(), Content::TooLarge);
}

#[test]
fn a_nul_byte_marks_content_as_binary_at_any_size() {
    assert_eq!(read_bytes(b"ab\0cd"), Content::Binary);
    assert_eq!(read_repeated(0, LIMIT + 1), Content::Binary);
}

#[test]
fn text_does_not_have_to_be_utf8() {
    let text = b"\xe7\xf6z text";
    assert_eq!(read_bytes(text), Content::Text(text.to_vec()));
}

#[test]
fn utf16_becomes_utf8() {
    let expected = Content::Text("aş😀".as_bytes().to_vec());
    assert_eq!(read_bytes(b"\xff\xfea\0\x5f\x01\x3d\xd8\x00\xde"), expected);
    assert_eq!(read_bytes(b"\xfe\xff\0a\x01\x5f\xd8\x3d\xde\x00"), expected);
}

#[test]
fn broken_utf16_is_read_as_far_as_possible() {
    let expected = Content::Text("a\u{fffd}b".as_bytes().to_vec());
    // An unpaired surrogate, then half a character at the end.
    assert_eq!(read_bytes(b"\xff\xfea\0\x3d\xd8b\0c"), expected);
}

#[test]
fn binary_data_behind_a_byte_order_mark_stays_binary() {
    assert_eq!(read_bytes(b"\xff\xfe\0\0a\0\0\0"), Content::Binary);
}
