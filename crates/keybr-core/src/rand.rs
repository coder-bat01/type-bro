/// Deterministic linear congruential PRNG (portable across native and wasm32).
#[derive(Debug, Clone)]
pub struct LcgRng {
    state: u64,
}

impl LcgRng {
    /// Creates a new PRNG seeded with the given 64-bit integer.
    pub fn new(seed: u64) -> Self {
        let s = seed ^ 0x5DEECE66D;
        Self {
            state: if s == 0 { 1 } else { s },
        }
    }

    /// Returns a floating-point value in `[0.0, 1.0)`.
    pub fn next_f64(&mut self) -> f64 {
        // SplitMix64 step for high-quality uniform bits in [0, 1).
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        ((z >> 11) as f64) / ((1u64 << 53) as f64)
    }

    /// Returns an integer in `0..upper` (`upper > 0`).
    pub fn next_usize(&mut self, upper: usize) -> usize {
        if upper <= 1 {
            return 0;
        }
        ((self.next_f64() * upper as f64) as usize).min(upper - 1)
    }

    /// Picks a uniform random element from a non-empty slice.
    pub fn sample<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        if items.is_empty() {
            None
        } else {
            let idx = self.next_usize(items.len());
            items.get(idx)
        }
    }

    /// Picks a weighted random element from a non-empty slice.
    pub fn weighted_sample<'a, T, F>(&mut self, items: &'a [T], weight_fn: F) -> Option<&'a T>
    where
        F: Fn(&T) -> f64,
    {
        if items.is_empty() {
            return None;
        }
        let total: f64 = items.iter().map(&weight_fn).filter(|w| *w > 0.0).sum();
        if total <= 0.0 {
            return self.sample(items);
        }
        let mut target = self.next_f64() * total;
        for item in items {
            let w = weight_fn(item).max(0.0);
            if target < w {
                return Some(item);
            }
            target -= w;
        }
        items.last()
    }
}
