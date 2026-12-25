use super::*;

const LIMIT: u64 = 10_000;

#[test]
fn reads_consecutive_answers() {
    let mut output = b"id1 blob 3\na\nb\nid2 blob 0\n\n:x missing\n".as_slice();
    let first = read_answer(&mut output, LIMIT).unwrap();
    assert_eq!(first, Some(Content::Text(b"a\nb".to_vec())));
    let second = read_answer(&mut output, LIMIT).unwrap();
    assert_eq!(second, Some(Content::Text(Vec::new())));
    assert_eq!(read_answer(&mut output, LIMIT).unwrap(), None);
}

#[test]
fn skips_large_content_and_stays_in_sync() {
    let size = LIMIT + 1;
    let header = format!("id1 blob {size}\n");
    let body = io::repeat(b'a').take(size);
    let rest = b"\nid2 blob 1\nx\n".as_slice();
    let mut output = BufReader::new(header.as_bytes().chain(body).chain(rest));
    assert_eq!(read_answer(&mut output, LIMIT).unwrap(), Some(Content::TooLarge));
    let next = read_answer(&mut output, LIMIT).unwrap();
    assert_eq!(next, Some(Content::Text(b"x".to_vec())));
}

#[test]
fn rejects_broken_answers() {
    let broken: [&[u8]; 7] = [
        b"",
        b"id1 blob 3",
        b"id1 blob 3\nab",
        b"id1 blob 3\nabcX",
        b"id1 blob many\n",
        b"id1 tree 3\nabc\n",
        b"\xff\xfe\n",
    ];
    for mut output in broken {
        assert!(read_answer(&mut output, LIMIT).is_err());
    }
}
