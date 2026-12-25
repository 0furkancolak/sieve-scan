use super::*;

#[test]
fn paths_become_valid_uris() {
    assert_eq!(to_uri("src/a-b_c.rs"), "src/a-b_c.rs");
    assert_eq!(to_uri("a b/#1?ş%.txt"), "a%20b/%231%3F%C5%9F%25.txt");
}
