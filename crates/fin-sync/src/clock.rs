//! Hybrid logical clock: physical milliseconds plus a counter, tie-broken by device id.
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Hlc {
    /// Milliseconds since the Unix epoch, never behind any time this device has seen.
    pub ms: u64,
    /// Orders events within the same millisecond.
    pub n: u32,
    /// The device that made the event; breaks ties so two devices never compare equal.
    pub dev: String,
}

impl Ord for Hlc {
    fn cmp(&self, o: &Self) -> Ordering {
        (self.ms, self.n, &self.dev).cmp(&(o.ms, o.n, &o.dev))
    }
}

impl PartialOrd for Hlc {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl Hlc {
    pub fn zero(dev: &str) -> Hlc {
        Hlc {
            ms: 0,
            n: 0,
            dev: dev.to_string(),
        }
    }
}

/// One device's clock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clock {
    pub last: Hlc,
}

/// How far ahead of this device's wall clock a remote time may be before it is not trusted to
/// move this clock (a partner whose clock is a day fast shouldn't drag ours with it).
pub const MAX_DRIFT_MS: u64 = 24 * 3600 * 1000;

impl Clock {
    pub fn new(dev: &str) -> Clock {
        Clock {
            last: Hlc::zero(dev),
        }
    }

    /// A new time for a local event, after every time seen so far.
    pub fn tick(&mut self, wall_ms: u64) -> Hlc {
        if wall_ms > self.last.ms {
            self.last.ms = wall_ms;
            self.last.n = 0;
        } else {
            self.last.n = self.last.n.saturating_add(1);
        }
        self.last.clone()
    }

    /// Take a remote time into account, so the next local event comes after it.
    pub fn observe(&mut self, remote: &Hlc, wall_ms: u64) {
        if remote.ms > wall_ms.saturating_add(MAX_DRIFT_MS) {
            return;
        }
        if (remote.ms, remote.n) > (self.last.ms, self.last.n) {
            self.last.ms = remote.ms;
            self.last.n = remote.n;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_always_go_forward_even_if_the_wall_clock_goes_back() {
        let mut c = Clock::new("a");
        let t1 = c.tick(1_000);
        let t2 = c.tick(900);
        let t3 = c.tick(900);
        assert!(t1 < t2 && t2 < t3);
        assert_eq!(t3.ms, 1_000);
    }

    #[test]
    fn a_remote_time_moves_the_clock_past_it() {
        let mut a = Clock::new("a");
        let remote = Hlc {
            ms: 5_000,
            n: 3,
            dev: "b".into(),
        };
        a.observe(&remote, 1_000);
        assert!(a.tick(1_000) > remote);
    }

    #[test]
    fn a_wildly_fast_remote_clock_is_not_followed() {
        let mut a = Clock::new("a");
        a.observe(
            &Hlc {
                ms: 10 * MAX_DRIFT_MS,
                n: 0,
                dev: "b".into(),
            },
            1_000,
        );
        assert_eq!(a.tick(2_000).ms, 2_000);
    }

    #[test]
    fn equal_times_are_ordered_by_device() {
        let x = Hlc {
            ms: 1,
            n: 0,
            dev: "a".into(),
        };
        let y = Hlc {
            ms: 1,
            n: 0,
            dev: "b".into(),
        };
        assert!(x < y);
    }
}
