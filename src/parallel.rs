use std::num::NonZero;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

#[cfg(test)]
mod tests;

/// Computing fingerprints needs 19 MiB for each thread.
const MAX_THREADS: usize = 16;

/// Applies `work` to every item on several threads and keeps the order.
pub fn map<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    map_with(items, || (), |(), item| work(item))
}

/// Like `map`, with a value that each thread creates once and reuses.
pub fn map_with<T: Sync, R: Send, S>(
    items: &[T],
    create: impl Fn() -> S + Sync,
    work: impl Fn(&mut S, &T) -> R + Sync,
) -> Vec<R> {
    let threads = thread::available_parallelism().map_or(1, NonZero::get).min(MAX_THREADS).min(items.len());
    let next = AtomicUsize::new(0);
    let finished = Mutex::new(Vec::with_capacity(items.len()));
    // Items are taken one by one, because a large one can take as long as many others.
    let run = || {
        let mut state = create();
        let mut results = Vec::new();
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(index) else { break };
            results.push((index, work(&mut state, item)));
        }
        // Poisoned only if another thread failed, and then the scope fails as well.
        finished.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).append(&mut results);
    };
    if threads <= 1 {
        run();
    } else {
        thread::scope(|scope| (0..threads).for_each(|_| drop(scope.spawn(run))));
    }
    let mut finished = finished.into_inner().unwrap_or_else(|poisoned| poisoned.into_inner());
    finished.sort_unstable_by_key(|(index, _)| *index);
    finished.into_iter().map(|(_, result)| result).collect()
}
