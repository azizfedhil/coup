//! Tiny RNG abstraction so the engine has no hard dependency on `rand`.
//!
//! The server should implement [`Rng`] on top of a CSPRNG (e.g. `rand::rngs::OsRng`
//! / `ChaCha20Rng`). [`SplitMix64`] is provided for tests, bots and offline play.
//! Shuffling is an unbiased Fisher-Yates (the JS original used a biased
//! `sort(() => 0.5 - Math.random())`).

pub trait Rng {
    fn next_u64(&mut self) -> u64;
}

/// Uniform integer in `0..n` (rejection sampling, no modulo bias). `n` must be > 0.
pub fn below<R: Rng + ?Sized>(rng: &mut R, n: usize) -> usize {
    debug_assert!(n > 0);
    let n64 = n as u64;
    let zone = (u64::MAX / n64) * n64;
    loop {
        let x = rng.next_u64();
        if x < zone {
            return (x % n64) as usize;
        }
    }
}

/// In-place Fisher-Yates shuffle.
pub fn shuffle<T, R: Rng + ?Sized>(rng: &mut R, v: &mut [T]) {
    let mut i = v.len();
    while i > 1 {
        let j = below(rng, i);
        i -= 1;
        v.swap(i, j);
    }
}

/// Pick a uniformly random element.
pub fn pick<'a, T, R: Rng + ?Sized>(rng: &mut R, v: &'a [T]) -> Option<&'a T> {
    if v.is_empty() {
        None
    } else {
        Some(&v[below(rng, v.len())])
    }
}

/// `true` with probability `p` (0.0..=1.0).
pub fn chance<R: Rng + ?Sized>(rng: &mut R, p: f64) -> bool {
    let x = (rng.next_u64() >> 11) as f64 / ((1u64 << 53) as f64);
    x < p
}

/// SplitMix64: small, fast, good statistical quality. NOT cryptographically secure.
#[derive(Clone, Debug)]
pub struct SplitMix64(pub u64);

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        SplitMix64(seed)
    }
}

impl Rng for SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}
