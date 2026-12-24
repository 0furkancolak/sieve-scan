use super::*;

fn read_repeated(byte: u8, length: u64) -> Content {
    read(&mut io::repeat(byte).take(length)).unwrap()
}

#[test]
fn accepts_text_up_to_the_limit() {
    assert!(matches!(read_repeated(b'a', MAX_FILE_BYTES), Content::Text(_)));
    assert_eq!(read_repeated(b'a', MAX_FILE_BYTES + 1), Content::TooLarge);
}

#[test]
fn endless_input_is_cut_off() {
    assert_eq!(read(&mut io::repeat(b'a')).unwrap(), Content::TooLarge);
}

#[test]
fn a_nul_byte_marks_content_as_binary_at_any_size() {
    assert_eq!(read(&mut b"ab\0cd".as_slice()).unwrap(), Content::Binary);
    assert_eq!(read_repeated(0, MAX_FILE_BYTES + 1), Content::Binary);
}

#[test]
fn text_does_not_have_to_be_utf8() {
    let text = b"\xff\xfe text".to_vec();
    assert_eq!(read(&mut text.as_slice()).unwrap(), Content::Text(text));
}
