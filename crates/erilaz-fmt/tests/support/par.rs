//! Run one check on many independent cases, on a few threads at once.

/// When this many cases have failed, no thread takes another: enough to see what is
/// wrong, and a suite that is broken everywhere ends soon.
const MAX_FAILURES: usize = 64;

/// Run `one` on every index from 1 to `count`, on as many threads as there are cores,
/// eight at most. Each thread takes the next index.
///
/// A case that panics does not end its thread. Its index is kept, its message is printed
/// as it happens, and the run goes on, so that one run names every case that fails. A
/// thread that ended at its first failure hid every failure behind it: a search of a
/// million cases on four threads ended at its fourth, a third of the way through. When
/// any case failed, the run panics at its end with the list.
pub fn in_parallel(count: usize, one: impl Fn(usize) + Send + Sync) {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Mutex, PoisonError};

    let next = AtomicUsize::new(1);
    let failed: Mutex<Vec<usize>> = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .clamp(1, 8);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let case = next.fetch_add(1, Ordering::Relaxed);
                    if case > count {
                        break;
                    }
                    if catch_unwind(AssertUnwindSafe(|| one(case))).is_err() {
                        let mut failed = failed.lock().unwrap_or_else(PoisonError::into_inner);
                        failed.push(case);
                        if failed.len() >= MAX_FAILURES {
                            next.store(count.saturating_add(1), Ordering::Relaxed);
                        }
                    }
                }
            });
        }
    });
    let mut failed = failed.into_inner().unwrap_or_else(PoisonError::into_inner);
    failed.sort_unstable();
    assert!(
        failed.is_empty(),
        "{} of {count} cases failed: {failed:?}",
        failed.len()
    );
}
