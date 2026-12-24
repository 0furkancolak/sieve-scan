use super::*;

#[test]
fn names_are_relative_to_the_current_directory() {
    let current = std::env::current_dir().unwrap();
    assert_eq!(project_name(&current.join("src/a.rs")), "src/a.rs");
    assert_eq!(project_name(Path::new("./src/./a.rs")), "src/a.rs");
    assert_eq!(project_name(Path::new("../a.rs")), "../a.rs");
    assert_eq!(project_name(Path::new("/elsewhere/a.rs")), "/elsewhere/a.rs");
}
