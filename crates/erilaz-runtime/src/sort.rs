//! A stable merge sort whose comparison can fail. The comparison is Erilaz code: it can
//! stop the program, and it can answer nonsense, and neither may do harm here.

/// Sort `items`. `before(a, b)` says whether `b`, which stands after `a`, must go before
/// it.
pub fn merge_sort<T: Clone, E>(
    items: Vec<T>,
    before: &mut dyn FnMut(&T, &T) -> Result<bool, E>,
) -> Result<Vec<T>, E> {
    let mut runs: Vec<Vec<T>> = items.into_iter().map(|x| vec![x]).collect();
    while runs.len() > 1 {
        let mut next = Vec::with_capacity(runs.len().div_ceil(2));
        let mut pairs = runs.into_iter();
        while let Some(left) = pairs.next() {
            next.push(match pairs.next() {
                Some(right) => merge(left, right, before)?,
                None => left,
            });
        }
        runs = next;
    }
    Ok(runs.pop().unwrap_or_default())
}

fn merge<T, E>(
    left: Vec<T>,
    right: Vec<T>,
    before: &mut dyn FnMut(&T, &T) -> Result<bool, E>,
) -> Result<Vec<T>, E> {
    let mut out = Vec::with_capacity(left.len().saturating_add(right.len()));
    let mut left = left.into_iter().peekable();
    let mut right = right.into_iter().peekable();
    while let (Some(l), Some(r)) = (left.peek(), right.peek()) {
        let next = if before(l, r)? {
            right.next()
        } else {
            left.next()
        };
        out.extend(next);
    }
    out.extend(left);
    out.extend(right);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use erilaz_core::Rng;

    #[test]
    fn it_sorts_as_the_standard_library_does_and_is_stable() {
        let mut rng = Rng::new(7);
        for n in 0..200 {
            let items: Vec<(u64, usize)> = (0..n).map(|i| (rng.below(10), i)).collect();
            let mut want = items.clone();
            want.sort_by_key(|(k, _)| *k);
            let got = merge_sort(items, &mut |a, b| Ok::<bool, ()>(b.0 < a.0)).unwrap();
            assert_eq!(got, want);
        }
    }

    #[test]
    fn a_comparison_that_answers_nonsense_loses_nothing() {
        let mut flip = false;
        let mut got = merge_sort((0..100).collect(), &mut |_, _| {
            flip = !flip;
            Ok::<bool, ()>(flip)
        })
        .unwrap();
        got.sort_unstable();
        assert_eq!(got, (0..100).collect::<Vec<i32>>());
        assert_eq!(merge_sort(vec![2, 1], &mut |_, _| Err("stop")), Err("stop"));
    }
}
