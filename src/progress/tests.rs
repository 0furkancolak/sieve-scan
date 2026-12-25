use super::*;

#[test]
fn shows_the_total_only_if_it_is_known() {
    assert_eq!(Progress::new("files", Some(9)).text(3), "3 of 9 files");
    assert_eq!(Progress::new("files", None).text(3), "3 files");
}
