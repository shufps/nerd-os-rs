//! The virtual difficulty: a pool difficulty for where no pool sets one.
//!
//! It is chosen from the measured hashrate so that a nonce reaches it
//! about every 10 s, like a pool's vardiff (ckpool aims at 0.3 shares/s
//! from the shares it sees; we know the hashrate). It is reconsidered once
//! a minute, or earlier after as many nonces as a minute should bring (as
//! ckpool after 240 s or 72 shares, so a start with a low hashrate is soon
//! corrected), and changes only when the hashrate moved enough (ckpool's
//! hysteresis).
//!
//! Solo mining against a node counts the nonces at it as accepted shares
//! and shows it as the pool difficulty, so the dashboard looks as with a
//! Stratum pool. The Insights page shows the counts per chip. Nothing is
//! sent with it: what goes to the pool or the node is decided as before.

use core::ffi::c_int;
use std::sync::Mutex;

/// Seconds between two nonces at the virtual difficulty, on average.
pub const TARGET_SECS: f64 = 10.0;
/// How often the virtual difficulty is reconsidered.
const CHECK_MS: u64 = 60_000;
/// ... or after this many nonces at it (the number expected in that time).
const CHECK_SHARES: u32 = (CHECK_MS as f64 / 1000.0 / TARGET_SECS) as u32;
/// The virtual difficulty for `hashrate_ghs`, before the limits.
pub fn ideal_diff(hashrate_ghs: f64) -> u64 {
    (hashrate_ghs * 1e9 * TARGET_SECS / 4_294_967_296.0).round() as u64
}

/// The virtual difficulty and when it was last reconsidered.
#[derive(Clone, Copy, Debug, Default)]
pub struct VirtualDiff {
    diff: u64,
    checked_ms: Option<u64>,
    /// nonces at the difficulty since it was reconsidered
    shares: u32,
}

impl VirtualDiff {
    pub fn get(&self) -> u64 {
        self.diff
    }

    /// A nonce reached the difficulty.
    pub fn share(&mut self) {
        self.shares = self.shares.saturating_add(1);
    }

    /// Reconsiders the difficulty once a minute or after [`CHECK_SHARES`]
    /// nonces: the ideal one for
    /// the hashrate, at least `floor` (the chips report nothing below the
    /// ASIC difficulty) and at most `cap` (the network difficulty). Kept
    /// while the ideal one lies within 0.5–1.33 times the current one
    /// (ckpool's 0.15–0.4 around 0.3 shares/s).
    pub fn update(&mut self, hashrate_ghs: f64, now_ms: u64, floor: u64, cap: u64) -> u64 {
        let due = match self.checked_ms {
            Some(t) => {
                self.diff == 0
                    || now_ms.saturating_sub(t) >= CHECK_MS
                    || self.shares >= CHECK_SHARES
            }
            None => true,
        };
        if !due || hashrate_ghs <= 0.0 {
            return self.diff;
        }
        self.checked_ms = Some(now_ms);
        self.shares = 0;
        let ideal = ideal_diff(hashrate_ghs).max(floor).min(cap).max(1);
        if self.diff != 0 {
            let r = ideal as f64 / self.diff as f64;
            if r > 0.5 && r < 4.0 / 3.0 {
                return self.diff;
            }
        }
        self.diff = ideal;
        self.diff
    }
}

/// What a nonce brings along.
#[derive(Clone, Copy, Debug, Default)]
pub struct Nonce {
    pub diff: f64,
    pub chip: c_int,
    pub pool: c_int,
    pub network_diff: f64,
}

/// The virtual difficulty and the nonces that reached it.
#[derive(Debug, Default)]
pub struct Record {
    vdiff: VirtualDiff,
    /// nonces at the virtual difficulty, in total and per chip
    shares: u64,
    chip_shares: Vec<u64>,
}

impl Record {
    pub const fn new() -> Self {
        Self {
            vdiff: VirtualDiff {
                diff: 0,
                checked_ms: None,
                shares: 0,
            },
            shares: 0,
            chip_shares: Vec::new(),
        }
    }

    /// Takes a nonce; true if it reached the virtual difficulty.
    /// `hashrate_ghs` and `floor` (the ASIC difficulty) set the virtual
    /// difficulty.
    pub fn add(&mut self, n: &Nonce, now_ms: u64, hashrate_ghs: f64, floor: u64) -> bool {
        let cap = if n.network_diff >= 1.0 {
            n.network_diff as u64
        } else {
            u64::MAX
        };
        let vdiff = self.vdiff.update(hashrate_ghs, now_ms, floor, cap);
        if vdiff == 0 || n.diff < vdiff as f64 {
            return false;
        }
        self.vdiff.share();
        self.shares += 1;
        if let Ok(c) = usize::try_from(n.chip) {
            if c < 256 {
                if self.chip_shares.len() <= c {
                    self.chip_shares.resize(c + 1, 0);
                }
                self.chip_shares[c] += 1;
            }
        }
        true
    }

    pub fn virtual_diff(&self) -> u64 {
        self.vdiff.get()
    }

    pub fn shares(&self) -> u64 {
        self.shares
    }

    pub fn chip_shares(&self, chip: usize) -> u64 {
        self.chip_shares.get(chip).copied().unwrap_or(0)
    }
}

static RECORD: Mutex<Record> = Mutex::new(Record::new());

pub fn with<T>(f: impl FnOnce(&mut Record) -> T) -> T {
    f(&mut RECORD.lock().unwrap_or_else(|e| e.into_inner()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_virtual_diff_gives_a_nonce_every_10_s() {
        // 15.18 TH/s: 15180e9 * 10 / 2^32
        assert_eq!(ideal_diff(15_180.0), 35_344);
        let mut v = VirtualDiff::default();
        assert_eq!(v.update(15_180.0, 0, 1024, u64::MAX), 35_344);
        // no hashrate yet: nothing
        let mut w = VirtualDiff::default();
        assert_eq!(w.update(0.0, 0, 1024, u64::MAX), 0);
        // the limits: the ASIC difficulty and the network difficulty
        let mut w = VirtualDiff::default();
        assert_eq!(w.update(1.0, 0, 1024, u64::MAX), 1024);
        let mut w = VirtualDiff::default();
        assert_eq!(w.update(15_180.0, 0, 1024, 5000), 5000);
    }

    #[test]
    fn the_virtual_diff_changes_slowly_and_with_hysteresis() {
        let mut v = VirtualDiff::default();
        v.update(10_000.0, 0, 1, u64::MAX);
        let d = v.get();
        // within a minute: unchanged, whatever the hashrate
        assert_eq!(v.update(40_000.0, 59_999, 1, u64::MAX), d);
        // after a minute: a small change is ignored
        assert_eq!(v.update(12_000.0, 60_000, 1, u64::MAX), d);
        // a large one is taken
        assert_eq!(
            v.update(20_000.0, 120_000, 1, u64::MAX),
            ideal_diff(20_000.0)
        );
        // a drop to less than half too
        assert_eq!(v.update(9_000.0, 180_000, 1, u64::MAX), ideal_diff(9_000.0));
    }

    #[test]
    fn too_many_nonces_bring_the_check_forward() {
        // started while the chips were still ramping up
        let mut v = VirtualDiff::default();
        v.update(1_000.0, 0, 1, u64::MAX);
        for _ in 0..CHECK_SHARES - 1 {
            v.share();
        }
        assert_eq!(v.update(12_000.0, 10_000, 1, u64::MAX), ideal_diff(1_000.0));
        v.share();
        assert_eq!(
            v.update(12_000.0, 11_000, 1, u64::MAX),
            ideal_diff(12_000.0)
        );
    }

    fn nonce(diff: f64, chip: c_int) -> Nonce {
        Nonce {
            diff,
            chip,
            pool: 0,
            network_diff: 1e14,
        }
    }

    #[test]
    fn nonces_at_the_virtual_diff_are_counted() {
        let mut r = Record::new();
        let rate = 15_180.0;
        assert!(!r.add(&nonce(30_000.0, 0), 1000, rate, 1024));
        assert!(r.add(&nonce(40_000.0, 1), 2000, rate, 1024));
        assert!(r.add(&nonce(60_000.0, 1), 3000, rate, 1024));
        assert!(r.add(&nonce(2e14, 2), 4000, rate, 1024));
        assert_eq!(r.virtual_diff(), 35_344);
        assert_eq!(r.shares(), 3);
        assert_eq!(
            (
                r.chip_shares(0),
                r.chip_shares(1),
                r.chip_shares(2),
                r.chip_shares(9)
            ),
            (0, 2, 1, 0)
        );
    }
}
