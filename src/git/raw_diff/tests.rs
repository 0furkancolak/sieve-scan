use super::*;

fn parse(mut output: &[u8]) -> io::Result<Vec<Record>> {
    let mut records = Vec::new();
    while let Some(record) = read_record(&mut output)? {
        records.push(record);
    }
    Ok(records)
}

fn file(path: &str, object: &str) -> Record {
    Record::File(ChangedFile { path: path.to_owned(), object: object.to_owned(), previous: None })
}

#[test]
fn reads_regular_files_and_skips_everything_else() {
    let output = b":000000 100644 0 aaa A\0a b\n.txt\0\
        :100644 100755 0 bbb M\0run\0\
        :000000 120000 0 ccc A\0link\0\
        :000000 160000 0 ddd A\0module\0\
        :100644 000000 eee 0 D\0deleted\0";
    let expected =
        [file("a b\n.txt", "aaa"), file("run", "bbb"), Record::Other, Record::Other, Record::Other];
    assert_eq!(parse(output).unwrap(), expected);
    assert_eq!(parse(b"").unwrap(), []);
}

#[test]
fn reads_commits_and_merges() {
    let output = b"c1\0:000000 100644 0 aaa A\0a\0\
        c2\0::100644 100644 100644 aaa bbb ccc MM\0a\0";
    let expected = [
        Record::Commit("c1".to_owned()),
        file("a", "aaa"),
        Record::Commit("c2".to_owned()),
        file("a", "ccc"),
    ];
    assert_eq!(parse(output).unwrap(), expected);
}

#[test]
fn a_renamed_file_has_its_new_path_and_its_old_content() {
    let output = b":100644 100644 aaa bbb R086\0old\0new\0:100644 100644 ccc ddd M\0b\0";
    let changed = |path: &str, previous: &str, object: &str| {
        let previous = Some(previous.to_owned());
        Record::File(ChangedFile { path: path.to_owned(), object: object.to_owned(), previous })
    };
    assert_eq!(parse(output).unwrap(), [changed("new", "aaa", "bbb"), changed("b", "ccc", "ddd")]);
    assert!(parse(b":100644 100644 aaa bbb R086\0old\0").is_err());
}

#[test]
fn rejects_broken_output() {
    let endless = vec![b'a'; MAX_FIELD_BYTES as usize + 1];
    let broken: [&[u8]; 8] = [
        b"garbage\0path\0",
        b"\0",
        b":000000 100644 0 aaa A\0",
        b":000000 100644 0 aaa A\0cut",
        b":000000 100644\0path\0",
        b"::000000 100644 0 aaa A\0path\0",
        b"\xff\0",
        &endless,
    ];
    for output in broken {
        assert!(parse(output).is_err());
    }
}
