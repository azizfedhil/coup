//! Monotonic time source for a driver that needs session-relative milliseconds.

use std::time::Instant;

/// Measures elapsed time from one locally chosen monotonic start instant.
#[derive(Debug)]
pub struct MonoClock {
    start: Instant,
}

impl MonoClock {
    /// Starts a new zero-based monotonic clock.
    pub fn new() -> Self {
        Self { start: Instant::now() }
    }

    /// Returns elapsed milliseconds since this clock was created.
    pub fn now_ms(&self) -> u64 {
        self.start.elapsed().as_millis().min(u128::from(u64::MAX)) as u64
    }
}

impl Default for MonoClock {
    fn default() -> Self {
        Self::new()
    }
}
