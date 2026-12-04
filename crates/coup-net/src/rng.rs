//! Host-side random number generation and entropy helpers.

use std::{
    collections::hash_map::RandomState,
    hash::{BuildHasher, Hash, Hasher},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use coup_core::{Rng, SplitMix64};

static ENTROPY_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Returns a process-local, OS-seeded 64-bit value without a fallible API.
pub fn entropy_u64() -> u64 {
    let counter = ENTROPY_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0);
    let mut hasher = RandomState::new().build_hasher();
    counter.hash(&mut hasher);
    nanos.hash(&mut hasher);
    hasher.finish()
}

/// Host RNG backed by the engine's small `SplitMix64` implementation.
#[derive(Clone, Debug)]
pub struct HostRng {
    inner: SplitMix64,
}

impl HostRng {
    /// Creates a new host RNG with two independently seeded entropy words.
    pub fn new() -> Self {
        Self { inner: SplitMix64::new(seed()) }
    }

    /// Replaces the generator state with fresh process-local entropy.
    pub fn reseed(&mut self) {
        self.inner = SplitMix64::new(seed());
    }
}

impl Default for HostRng {
    fn default() -> Self {
        Self::new()
    }
}

impl Rng for HostRng {
    fn next_u64(&mut self) -> u64 {
        self.inner.next_u64()
    }
}

fn seed() -> u64 {
    entropy_u64() ^ entropy_u64().rotate_left(32)
}
