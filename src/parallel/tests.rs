use super::*;

#[test]
fn every_item_is_handled_once_and_in_order() {
    for length in [0, 1, 2, 1000] {
        let items: Vec<usize> = (0..length).collect();
        let expected: Vec<usize> = items.iter().map(|item| item * 2).collect();
        assert_eq!(map(&items, |item| item * 2), expected);
    }
}

#[test]
fn threads_reuse_the_value_they_create() {
    let created = AtomicUsize::new(0);
    let create = || created.fetch_add(1, Ordering::Relaxed);
    map_with(&[0; 1000], create, |_, _| ());
    assert!((1..=MAX_THREADS).contains(&created.into_inner()));
}
