use super::*;

#[test]
fn special_characters_survive_a_round_trip() {
    for text in ["", "a\"b\\c", "\0\n\t\x1b\u{7f}\u{85}", "ş 密 😀 \u{2028}"] {
        let parsed: String = serde_json::from_str(&string(text)).unwrap();
        assert_eq!(parsed, text);
    }
}

#[test]
fn arrays_are_valid_when_empty_and_filled() {
    for values in [vec![], vec!["a".to_owned()], vec!["a".to_owned(), "b\"".to_owned()]] {
        let parsed: Vec<String> = serde_json::from_str(&strings(&values)).unwrap();
        assert_eq!(parsed, values);
    }
}
