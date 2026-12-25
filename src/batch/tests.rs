use super::*;
use crate::settings::Settings;

fn password(number: usize) -> String {
    ["password = '", "notreal", &number.to_string(), "'"].concat()
}

fn text(text: &str) -> Content {
    Content::Text(text.as_bytes().to_vec())
}

fn item(path: &str, content: &str, part: Part) -> Item {
    Item { commit: None, path: path.to_owned(), content: text(content), part }
}

fn scanner() -> BatchScanner {
    BatchScanner::new(Detector::new(Settings::default()).unwrap(), Report::new(1000))
}

fn added_lines(older: Content, newer: &str) -> Vec<usize> {
    let mut scanner = scanner();
    scanner.add(item("a", newer, Part::AddedTo(older)));
    scanner.finish().unwrap().findings.iter().map(|finding| finding.line).collect()
}

#[test]
fn the_order_is_kept_across_batches() {
    let mut scanner = scanner();
    let count = MAX_BATCH_ITEMS * 2 + 3;
    for number in 0..count {
        scanner.add(item(&number.to_string(), &password(100 + number), Part::Everything));
    }
    let report = scanner.finish().unwrap();
    let paths: Vec<String> = report.findings.into_iter().map(|finding| finding.path).collect();
    assert_eq!(paths, (0..count).map(|number| number.to_string()).collect::<Vec<_>>());
    assert_eq!(report.scanned, count);
}

#[test]
fn only_lines_that_the_older_content_lacks_are_reported() {
    let (first, second) = (password(100), password(200));
    assert_eq!(added_lines(text(&first), &format!("x\n{first}\n{second}")), [3]);
    assert_eq!(added_lines(text(&first), &format!("{first} # edited")), [1]);
    assert_eq!(added_lines(text(&first), &first), [0; 0]);
    for nothing in [text(""), Content::Binary, Content::TooLarge] {
        assert_eq!(added_lines(nothing, &first), [1]);
    }
}

#[test]
fn identifiers_in_links_of_a_message_are_not_keys() {
    let random = ["q7Zp2LxV9mKc", "4RtB8wNd1YhS", "6gJf3XaE5uQo"].concat();
    let lines_in = |part: Part| {
        let mut scanner = scanner();
        scanner.add(item("a", &format!("key {random}\nSee: https://x.example/s/{random}"), part));
        scanner.finish().unwrap().findings.iter().map(|finding| finding.line).collect::<Vec<_>>()
    };
    assert_eq!(lines_in(Part::Message), [1]);
    assert_eq!(lines_in(Part::Everything), [1, 2]);
}

#[test]
fn a_replaced_private_key_is_new_although_its_header_is_not() {
    let key = |body: &str| {
        let (begin, end) = (["-----BEGIN PRIVATE", " KEY-----"], ["-----END PRIVATE", " KEY-----"]);
        format!("{}\n{body}\n{}\n", begin.concat(), end.concat())
    };
    assert_eq!(added_lines(text(&key("fake-one")), &key("fake-two")), [1]);
    assert_eq!(added_lines(text(&key("fake-one")), &key("fake-one")), [0; 0]);
}
