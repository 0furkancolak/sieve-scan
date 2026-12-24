use super::*;

#[test]
fn reads_regular_files_and_skips_links_and_submodules() {
    let output = b":000000 100644 0 aaa A\0a b\n.txt\0\
        :100644 100755 0 bbb M\0run\0\
        :000000 120000 0 ccc A\0link\0\
        :000000 160000 0 ddd A\0module\0";
    let files = parse_raw_diff(output).unwrap();
    let names: Vec<_> = files.iter().map(|file| (file.path.as_str(), file.object.as_str())).collect();
    assert_eq!(names, [("a b\n.txt", "aaa"), ("run", "bbb")]);
}

#[test]
fn empty_output_means_no_staged_files() {
    assert_eq!(parse_raw_diff(b""), Some(Vec::new()));
}

#[test]
fn rejects_broken_output() {
    let broken: [&[u8]; 4] = [
        b"garbage\0path\0",
        b":000000 100644 0 aaa A\0",
        b":000000 100644 0 aaa A\0cut",
        b":000000 100644\0path\0",
    ];
    for output in broken {
        assert_eq!(parse_raw_diff(output), None);
    }
}
