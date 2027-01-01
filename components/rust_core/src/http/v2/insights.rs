//! `GET /api/v2/insights`: the numbers of the Insights page, the per-chip
//! counters, the regulator, the pools, and from the history the best nonce
//! of each 5 s sample.
//!
//! The history part works as the dashboard's: `ts` (start) and `cur` (the
//! client's current time) in client ms, `historySpan` (up to 24 h) and
//! `limit` (at most 1000 samples, `hasMore` asks for the next page from
//! the last timestamp). The timestamps are relative to `timestampBase`.

use crate::http::json::{float, int, Obj};
use crate::http::query::{query_value, strtoull};
use crate::http::reply::{send_doc, set_json};
use crate::http::sources::{board, now_ms, pool_manager_info};
use crate::idf::httpd::Request;
use crate::idf::EspErr;
use crate::power::mgmt;
use crate::util::ajson::Json;

pub const MAX_SPAN_MS: u64 = 24 * 3600 * 1000;
pub const DEFAULT_SPAN_MS: u64 = 3600 * 1000;
pub const MAX_LIMIT: u32 = 1000;

/// One chip.
#[derive(Clone, Debug, Default)]
pub struct Chip {
    /// GH/s
    pub hashrate: f32,
    pub error_rate: f32,
    /// °C, 0 if the board has no chip temperatures
    pub temp: f32,
    /// nonces at the virtual difficulty
    pub shares: u64,
    /// GH/s per hash domain
    pub domains: Vec<f32>,
}

/// One pool.
#[derive(Clone, Debug, Default)]
pub struct Pool {
    pub active: bool,
    pub protocol: i32,
    pub pool_diff: u32,
    pub network_diff: f64,
    pub best_session: u64,
    pub accepted: u64,
    pub ping_rtt: f64,
    pub ping_loss: f64,
}

/// The history range of the request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Range {
    /// client ms; 0: no history
    pub start: u64,
    pub current: u64,
    pub span_ms: u64,
    pub limit: u32,
}

/// One history sample: time relative to the start, best nonce, its chip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sample {
    pub t: i64,
    pub best: u64,
    pub chip: i32,
}

/// The values of the document.
#[derive(Clone, Debug, Default)]
pub struct Insights {
    pub shutdown: bool,
    pub hashrate: f32,
    pub virtual_diff: u64,
    pub virtual_shares: u64,
    pub target_secs: f64,
    pub chips: Vec<Chip>,
    /// W, V, A, °C
    pub watts: f32,
    pub vin: f32,
    pub vout: f32,
    pub current: f32,
    pub vr_temp: f32,
    pub asic_temp: f32,
    pub pools: Vec<Pool>,
    /// None: no history asked for
    pub history: Option<(Range, Vec<Sample>, bool)>,
}

/// The document.
pub fn insights(s: &Insights) -> Json {
    let mut d = Obj::new();
    d.bool("shutdown", s.shutdown)
        .float("hashRate", s.hashrate)
        .uint("virtualDiff", s.virtual_diff)
        .uint("virtualShares", s.virtual_shares)
        .double("targetSeconds", s.target_secs);

    let chips = s
        .chips
        .iter()
        .map(|c| {
            let mut o = Obj::new();
            o.float("hashRate", c.hashrate)
                .float("errorHashRate", c.error_rate)
                .float("temp", c.temp)
                .uint("shares", c.shares)
                .arr("domains", c.domains.iter().map(|&v| float(v)).collect());
            o.into()
        })
        .collect();
    d.arr("chips", chips);

    let mut p = Obj::new();
    p.float("watts", s.watts)
        .float("voltage", s.vin)
        .float("coreVoltage", s.vout)
        .float("currentA", s.current)
        .float("vrTemp", s.vr_temp)
        .float("asicTemp", s.asic_temp);
    d.obj("power", p);

    let pools = s
        .pools
        .iter()
        .map(|pl| {
            let mut o = Obj::new();
            o.bool("active", pl.active)
                .int("protocol", pl.protocol as i64)
                .uint("poolDifficulty", pl.pool_diff as u64)
                .double("networkDifficulty", pl.network_diff)
                .uint("bestSessionDiff", pl.best_session)
                .uint("accepted", pl.accepted)
                .double("pingRtt", pl.ping_rtt)
                .double("pingLoss", pl.ping_loss);
            o.into()
        })
        .collect();
    d.arr("pools", pools);

    if let Some((range, samples, more)) = &s.history {
        // columns: smaller than an object per sample
        let mut cols: [Vec<Json>; 3] = Default::default();
        for x in samples {
            cols[0].push(int(x.t));
            cols[1].push(int(x.best as i64));
            cols[2].push(int(x.chip as i64));
        }
        let [t, best, chip] = cols;
        let mut h = Obj::new();
        h.arr("timestamps", t)
            .arr("bestDiff", best)
            .arr("bestChip", chip)
            .uint("timestampBase", range.start)
            .bool("hasMore", *more);
        d.obj("history", h);
    }
    d.into()
}

/// The history range of the query.
pub fn query(q: Option<&[u8]>) -> Range {
    let num = |k: &[u8]| q.and_then(|q| query_value(q, k, 24)).map(strtoull);
    let start = num(b"ts").unwrap_or(0);
    Range {
        start,
        current: num(b"cur").unwrap_or(0),
        span_ms: match num(b"historySpan").unwrap_or(0).min(MAX_SPAN_MS) {
            0 => DEFAULT_SPAN_MS,
            span => span,
        },
        limit: num(b"limit").map_or(MAX_LIMIT, |l| (l as u32).clamp(1, MAX_LIMIT)),
    }
}

// the snapshot is filled field by field (as the dashboard's)
#[allow(clippy::field_reassign_with_default)]
pub(crate) fn get(req: &mut Request) -> EspErr {
    set_json(req);
    let q = req.query(160);
    let range = query(q.as_deref().map(core::ffi::CStr::to_bytes));
    let b = board();
    let m = pool_manager_info();
    use crate::mining::hashrate::api as hr;

    let mut s = Insights::default();
    s.shutdown = mgmt::is_shutdown();
    s.hashrate = crate::system::current_hashrate();
    s.target_secs = crate::mining::insights::TARGET_SECS;
    crate::mining::insights::with(|r| {
        s.virtual_diff = r.virtual_diff();
        s.virtual_shares = r.shares();
        s.chips = (0..b.asic_count.max(0))
            .map(|i| Chip {
                hashrate: hr::hashrate_monitor_chip(i),
                error_rate: hr::hashrate_monitor_chip_errors(i),
                temp: crate::board::board_core::CHIP_TEMPS.get(i),
                shares: r.chip_shares(i as usize),
                domains: hr::hashrate_monitor_chip_domains(i),
            })
            .collect();
    });

    s.watts = mgmt::get(0);
    s.vin = mgmt::get(1) / 1000.0;
    s.current = mgmt::get(2) / 1000.0;
    s.asic_temp = mgmt::get(3);
    s.vr_temp = mgmt::get(4);
    s.vout = crate::board::api::board_power_value(3);

    s.pools = m
        .pools
        .iter()
        .enumerate()
        .map(|(i, p)| Pool {
            active: m.dual || m.selected == i as i32,
            protocol: p.protocol,
            pool_diff: p.pool_difficulty,
            network_diff: p.network_difficulty,
            best_session: p.best_session,
            accepted: p.accepted,
            ping_rtt: p.ping_rtt,
            ping_loss: p.ping_loss,
        })
        .collect();

    if range.start != 0 && !s.shutdown {
        let mut samples = Vec::new();
        let more = crate::mining::history::export(
            range.start,
            range.start.wrapping_add(range.span_ms),
            range.current,
            range.limit,
            now_ms(),
            |r| {
                samples.push(Sample {
                    t: r.timestamp,
                    best: r.best_diff,
                    chip: r.best_chip,
                })
            },
        );
        s.history = Some((range, samples, more));
    }

    send_doc(req, insights(&s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_query_has_defaults_and_limits() {
        assert_eq!(
            query(None),
            Range {
                start: 0,
                current: 0,
                span_ms: DEFAULT_SPAN_MS,
                limit: MAX_LIMIT
            }
        );
        let r = query(Some(b"ts=1000&cur=5000&historySpan=999999999&limit=7"));
        assert_eq!(
            (r.start, r.current, r.span_ms, r.limit),
            (1000, 5000, MAX_SPAN_MS, 7)
        );
        assert_eq!(query(Some(b"ts=1&limit=0")).limit, 1);
        assert_eq!(query(Some(b"ts=1&limit=100000")).limit, MAX_LIMIT);
    }

    #[test]
    fn the_document_has_columns_of_samples() {
        let range = Range {
            start: 1_700_000_000_000,
            current: 0,
            span_ms: DEFAULT_SPAN_MS,
            limit: MAX_LIMIT,
        };
        let s = Insights {
            virtual_diff: 35_344,
            virtual_shares: 2,
            target_secs: 10.0,
            chips: vec![Chip {
                hashrate: 1200.0,
                error_rate: 1.5,
                temp: 55.0,
                shares: 2,
                domains: vec![300.0, 300.0, 300.0, 300.0],
            }],
            pools: vec![Pool {
                active: true,
                protocol: 2,
                accepted: 2,
                ..Default::default()
            }],
            history: Some((
                range,
                vec![
                    Sample {
                        t: 0,
                        best: 40_000,
                        chip: 0,
                    },
                    Sample {
                        t: 5000,
                        best: 0,
                        chip: -1,
                    },
                ],
                true,
            )),
            ..Default::default()
        };
        let out = String::from_utf8(insights(&s).serialize()).unwrap();
        assert!(out.contains(r#""virtualDiff":35344"#), "{out}");
        assert!(out.contains(r#""domains":[300,300,300,300]"#), "{out}");
        assert!(out.contains(r#""accepted":2"#), "{out}");
        assert!(out.contains(r#""timestamps":[0,5000]"#), "{out}");
        assert!(out.contains(r#""bestDiff":[40000,0]"#), "{out}");
        assert!(out.contains(r#""bestChip":[0,-1]"#), "{out}");
        assert!(out.contains(r#""timestampBase":1700000000000"#), "{out}");
        assert!(out.contains(r#""hasMore":true"#), "{out}");
        // without a history request: no history object
        let none = String::from_utf8(insights(&Insights::default()).serialize()).unwrap();
        assert!(!none.contains("history"), "{none}");
    }
}
