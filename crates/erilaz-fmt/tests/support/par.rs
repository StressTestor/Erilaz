//! Run one check on many independent cases, on a few threads at once.

/// Run `one` on every index from 1 to `count`, on as many threads as there are cores,
/// eight at most. Each thread takes the next index. A panic in one of them is passed on
/// after the others are done.
pub fn in_parallel(count: usize, one: impl Fn(usize) + Send + Sync) {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let next = AtomicUsize::new(1);
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .clamp(1, 8);
    std::thread::scope(|scope| {
        let next = &next;
        let one = &one;
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(move || {
                    loop {
                        let case = next.fetch_add(1, Ordering::Relaxed);
                        if case > count {
                            break;
                        }
                        one(case);
                    }
                })
            })
            .collect();
        for worker in workers {
            if let Err(payload) = worker.join() {
                std::panic::resume_unwind(payload);
            }
        }
    });
}
