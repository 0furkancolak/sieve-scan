use super::*;

#[test]
fn a_file_name_cannot_forge_a_command() {
    assert_eq!(property("a,b:c%\n::error::x"), "a%2Cb%3Ac%25%0A%3A%3Aerror%3A%3Ax");
    assert_eq!(data("100%\r\n: ok, fine"), "100%25%0D%0A: ok, fine");
}
