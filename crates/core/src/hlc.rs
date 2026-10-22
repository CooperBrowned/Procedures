//! Hybrid Logical Clock (SYNC-04, SYNC-05).
//!
//! An HLC timestamp is `(ms, counter)`: `ms` tracks the largest physical time seen, and
//! `counter` breaks ties within the same millisecond. Ties between devices that produce the
//! exact same `(ms, counter)` are broken by device ID and then event ID (see
//! [`crate::event::Event::order_key`]), giving a total order.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
pub struct Hlc {
    pub ms: u64,
    pub c: u32,
}

impl Hlc {
    pub const fn new(ms: u64, c: u32) -> Self {
        Self { ms, c }
    }

    /// Fixed-width, lexicographically sortable string form (`0000019a1b2c3d4e-00000000`).
    pub fn to_sortable(self) -> String {
        format!("{:016x}-{:08x}", self.ms, self.c)
    }

    pub fn parse_sortable(s: &str) -> Option<Self> {
        let (ms, c) = s.split_once('-')?;
        if ms.len() != 16 || c.len() != 8 {
            return None;
        }
        Some(Self { ms: u64::from_str_radix(ms, 16).ok()?, c: u32::from_str_radix(c, 16).ok()? })
    }
}

/// Per-device clock state. Persist `last` between app launches so the clock stays monotonic.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HlcClock {
    pub last: Hlc,
}

impl HlcClock {
    pub fn new(last: Hlc) -> Self {
        Self { last }
    }

    /// Timestamp for a local event at physical time `wall_ms`.
    pub fn tick(&mut self, wall_ms: u64) -> Hlc {
        self.last = if wall_ms > self.last.ms { Hlc::new(wall_ms, 0) } else { Hlc::new(self.last.ms, self.last.c.saturating_add(1)) };
        self.last
    }

    /// Advance on receiving a remote timestamp (SYNC-05: every message from the server).
    pub fn observe(&mut self, remote: Hlc, wall_ms: u64) -> Hlc {
        let ms = wall_ms.max(self.last.ms).max(remote.ms);
        let c = if ms == self.last.ms && ms == remote.ms {
            self.last.c.max(remote.c).saturating_add(1)
        } else if ms == self.last.ms {
            self.last.c.saturating_add(1)
        } else if ms == remote.ms {
            remote.c.saturating_add(1)
        } else {
            0
        };
        self.last = Hlc::new(ms, c);
        self.last
    }
}

/// SYNC-06: a device whose wall clock differs from the server by more than this when it
/// connects has its events from that offline window flagged "clock skew". [ASSUMED] 5 min.
pub const CLOCK_SKEW_THRESHOLD_MS: u64 = 5 * 60 * 1000;

pub fn is_clock_skewed(device_wall_ms: u64, server_ms: u64) -> bool {
    device_wall_ms.abs_diff(server_ms) > CLOCK_SKEW_THRESHOLD_MS
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn sync_05_tick_is_monotonic_when_wall_clock_goes_backwards() {
        let mut clk = HlcClock::default();
        let a = clk.tick(1_000);
        let b = clk.tick(900);
        let c = clk.tick(900);
        assert!(a < b && b < c);
        assert_eq!(b, Hlc::new(1_000, 1));
    }

    #[test]
    fn sync_05_observe_advances_past_remote() {
        let mut clk = HlcClock::default();
        clk.tick(1_000);
        let remote = Hlc::new(5_000, 7);
        let after = clk.observe(remote, 1_200);
        assert!(after > remote);
        assert_eq!(after, Hlc::new(5_000, 8));
        assert!(clk.tick(1_300) > after);
    }

    #[test]
    fn sortable_round_trip_preserves_order() {
        let a = Hlc::new(1, 2);
        let b = Hlc::new(1, 10);
        assert!(a.to_sortable() < b.to_sortable());
        assert_eq!(Hlc::parse_sortable(&b.to_sortable()), Some(b));
        assert_eq!(Hlc::parse_sortable("zz"), None);
    }

    #[test]
    fn sync_06_skew_threshold() {
        assert!(!is_clock_skewed(1_000_000, 1_000_000 + CLOCK_SKEW_THRESHOLD_MS));
        assert!(is_clock_skewed(1_000_000 + CLOCK_SKEW_THRESHOLD_MS + 1, 1_000_000));
    }

    proptest! {
        // SYNC-04..05: any interleaving of ticks and observations is strictly increasing.
        #[test]
        fn sync_05_clock_strictly_increases(ops in prop::collection::vec((any::<bool>(), 0u64..10_000, 0u64..10_000, 0u32..5), 1..200)) {
            let mut clk = HlcClock::default();
            let mut prev = clk.last;
            for (is_observe, wall, rms, rc) in ops {
                let next = if is_observe { clk.observe(Hlc::new(rms, rc), wall) } else { clk.tick(wall) };
                prop_assert!(next > prev);
                if is_observe { prop_assert!(next > Hlc::new(rms, rc)); }
                prev = next;
            }
        }
    }
}
