//! The generator of every random test.
//!
//! One deterministic generator, written here, with no dependency. It is xorshift64*:
//! a few lines, fast, and good enough to scatter test cases. It is not a cryptographic
//! generator and must never be used for anything where predictability matters.
//!
//! Every test names its own seed, so that a failure can be replayed, and prints the
//! seed and the case number when it fails.

use core::num::NonZeroU64;

/// The state of the generator. Any value other than 0 is a valid seed.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    /// A generator from a seed. A seed of 0 is replaced, since 0 is a fixed point.
    pub const fn new(seed: u64) -> Rng {
        Rng(if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        })
    }

    /// The next value.
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A value from 0 to `n - 1`, each as likely as the others. 0 when `n` is 0.
    pub fn below(&mut self, n: u64) -> u64 {
        // from here on the type says that the divisor is not 0, so no remainder can fail
        let Some(n) = NonZeroU64::new(n) else {
            return 0;
        };
        // rejection sampling: the values below `zone`, a multiple of `n`, are taken,
        // the few above them are drawn again, so that no value is more likely than
        // another
        let zone = u64::MAX.saturating_sub(u64::MAX % n);
        loop {
            let x = self.next_u64();
            if x < zone {
                return x % n;
            }
        }
    }

    /// True of `percent` calls out of a hundred.
    pub fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent.min(100)
    }

    /// One item of a slice, or `None` when it is empty.
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        let i = usize::try_from(self.below(items.len() as u64)).unwrap_or(0);
        items.get(i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_sequence() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..1_000 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        assert_ne!(Rng::new(1).next_u64(), Rng::new(2).next_u64());
        assert_ne!(Rng::new(0).next_u64(), 0);
    }

    #[test]
    fn below_covers_every_value_and_stays_inside() {
        let mut rng = Rng::new(7);
        let mut seen = [0u32; 5];
        for _ in 0..10_000 {
            let v = rng.below(5);
            assert!(v < 5);
            seen[usize::try_from(v).unwrap()] += 1;
        }
        assert!(seen.iter().all(|n| *n > 1_500), "{seen:?}");
        assert_eq!(rng.below(0), 0);
        assert_eq!(rng.below(1), 0);
    }

    #[test]
    fn chance_and_pick_stay_inside_their_bounds() {
        let mut rng = Rng::new(9);
        assert!(!rng.chance(0));
        assert!(rng.chance(100));
        assert!(rng.pick::<u8>(&[]).is_none());
        assert_eq!(rng.pick(&[7u8]).copied(), Some(7));
        for _ in 0..1_000 {
            let picked = rng.pick(&[1u8, 2, 3]).copied();
            assert!(matches!(picked, Some(1..=3)));
        }
    }
}
