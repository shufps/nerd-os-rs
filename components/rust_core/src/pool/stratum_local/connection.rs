//! Stratum Local connection loop (mirrors `stratum_v2/connection.rs`):
//! send `RegisterRequest`, wait for `RegisterResponse`, then read self-framed
//! Cap'n Proto messages into [`Session`] until exit or idle timeout.

use std::sync::Mutex;

use stratum_local::parse_frame_len;

use super::session::Session;
use super::MAX_RECV_SIZE;
use crate::log::log;
use crate::pool::stratum_v2::connection::Readiness;

const TAG: &core::ffi::CStr = c"stratum_local";

/// Poll step while waiting for inbound frames.
pub const POLL_MS: u32 = 1000;
/// Idle timeout (3 minutes, matching SV2).
pub const IDLE_LIMIT_MS: u32 = 3 * 60 * 1000;
/// Registration handshake timeout (10 seconds per spec).
pub const REGISTER_TIMEOUT_MS: u32 = 10_000;

pub trait FrameIo {
    fn wait_readable(&mut self, ms: u32) -> Readiness;
    fn send(&mut self, data: &[u8]) -> bool;
    /// Read exactly `buf.len()` bytes; returns `false` on EOF or error.
    fn recv_exact(&mut self, buf: &mut [u8]) -> bool;
}

pub trait Hooks {
    fn exit_requested(&mut self) -> bool;
    fn connected(&mut self);
    fn drain_events(&mut self);
    fn setup_failed(&mut self) -> bool;
    fn now_us(&mut self) -> u64;
}

pub struct Setup<'a> {
    pub user: &'a str,
    pub agent: &'a str,
    pub nominal_hash_rate: u64,
    pub payout_address: &'a str,
    pub graffiti: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    RegisterFailed,
    ExitRequested,
    ReceiveFailed,
    ConnectionUnusable,
}

fn recv_frame(io: &mut impl FrameIo, buf: &mut [u8]) -> Option<usize> {
    if buf.len() < 8 {
        return None;
    }
    if !io.recv_exact(&mut buf[..8]) {
        return None;
    }
    let header: [u8; 8] = buf[..8].try_into().ok()?;
    let frame_len = parse_frame_len(&header, MAX_RECV_SIZE.min(buf.len())).ok()?;
    if frame_len > 8 && !io.recv_exact(&mut buf[8..frame_len]) {
        return None;
    }
    Some(frame_len)
}

pub fn run(
    io: &mut impl FrameIo,
    hooks: &mut impl Hooks,
    setup: &Setup<'_>,
    session: &Mutex<Session>,
) -> Exit {
    let lock = || session.lock().unwrap_or_else(|e| e.into_inner());
    *lock() = Session::new(setup.payout_address.to_owned(), setup.graffiti.clone());

    log!(Info, TAG, "Stratum Local protocol loop starting");

    let Some(reg_frame) = Session::build_register(setup.user, setup.agent, setup.nominal_hash_rate)
    else {
        log!(Error, TAG, "Failed to encode RegisterRequest");
        return Exit::RegisterFailed;
    };
    if !io.send(&reg_frame) {
        log!(Error, TAG, "Failed to send RegisterRequest");
        return Exit::RegisterFailed;
    }

    let mut buf = vec![0u8; MAX_RECV_SIZE];

    // Wait for RegisterResponse within REGISTER_TIMEOUT_MS.
    let mut waited_ms = 0u32;
    loop {
        if hooks.exit_requested() {
            return Exit::ExitRequested;
        }
        match io.wait_readable(POLL_MS) {
            Readiness::Readable => break,
            Readiness::Timeout => {
                waited_ms = waited_ms.saturating_add(POLL_MS);
                if waited_ms >= REGISTER_TIMEOUT_MS {
                    log!(Error, TAG, "RegisterResponse timed out");
                    return Exit::RegisterFailed;
                }
            }
            Readiness::Error => return Exit::RegisterFailed,
        }
    }

    let Some(len) = recv_frame(io, &mut buf) else {
        log!(Error, TAG, "Failed to read RegisterResponse");
        return Exit::RegisterFailed;
    };
    let now = hooks.now_us();
    if let Err(e) = lock().handle_frame(&buf[..len], now) {
        log!(Error, TAG, "Invalid RegisterResponse frame: {:?}", e);
        return Exit::RegisterFailed;
    }
    hooks.drain_events();
    if hooks.setup_failed() || !lock().is_registered() {
        return Exit::RegisterFailed;
    }

    hooks.connected();

    let mut idle_ms = 0u32;
    loop {
        if hooks.exit_requested() {
            return Exit::ExitRequested;
        }
        match io.wait_readable(POLL_MS) {
            Readiness::Timeout => {
                idle_ms = idle_ms.saturating_add(POLL_MS);
                if idle_ms >= IDLE_LIMIT_MS {
                    log!(Warn, TAG, "Stratum Local connection idle timeout");
                    return Exit::ReceiveFailed;
                }
                continue;
            }
            Readiness::Error => return Exit::ReceiveFailed,
            Readiness::Readable => idle_ms = 0,
        }

        let Some(len) = recv_frame(io, &mut buf) else {
            log!(Warn, TAG, "Stratum Local receive failed / EOF");
            return Exit::ReceiveFailed;
        };
        let now = hooks.now_us();
        if let Err(e) = lock().handle_frame(&buf[..len], now) {
            log!(Warn, TAG, "Stratum Local decode error: {:?}", e);
            return Exit::ReceiveFailed;
        }
        hooks.drain_events();
        if hooks.setup_failed() {
            return Exit::ConnectionUnusable;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use stratum_local::{
        encode_frame, MiningJob, RegisterResponse, RegisterStatus, SetTarget, StratumMessage,
        DIFF1_TARGET_LE, MAINNET_MAGIC,
    };

    use super::*;
    use crate::pool::stratum_local::session::Event;

    fn encode_msg(msg: &StratumMessage<'_>) -> Vec<u8> {
        let mut buf = vec![0u8; 1024];
        let n = encode_frame(msg, &mut buf).expect("encode");
        buf.truncate(n);
        buf
    }

    struct MockIo {
        sent: Vec<u8>,
        inbound: VecDeque<u8>,
        timeouts_left: usize,
    }

    impl FrameIo for MockIo {
        fn wait_readable(&mut self, _ms: u32) -> Readiness {
            if self.timeouts_left > 0 {
                self.timeouts_left -= 1;
                return Readiness::Timeout;
            }
            if self.inbound.is_empty() {
                Readiness::Error
            } else {
                Readiness::Readable
            }
        }
        fn send(&mut self, data: &[u8]) -> bool {
            self.sent.extend_from_slice(data);
            true
        }
        fn recv_exact(&mut self, buf: &mut [u8]) -> bool {
            if self.inbound.len() < buf.len() {
                return false;
            }
            for b in buf.iter_mut() {
                *b = self.inbound.pop_front().unwrap();
            }
            true
        }
    }

    struct MockHooks<'a> {
        session: &'a Mutex<Session>,
        events: Vec<Event>,
        connected: bool,
        failed: bool,
        stop_after_job: bool,
    }

    impl Hooks for MockHooks<'_> {
        fn exit_requested(&mut self) -> bool {
            self.stop_after_job && self.events.iter().any(|e| matches!(e, Event::Job { .. }))
        }
        fn connected(&mut self) {
            self.connected = true;
        }
        fn drain_events(&mut self) {
            let mut s = self.session.lock().unwrap();
            while let Some(ev) = s.pop_event() {
                if matches!(ev, Event::SetupFailed(_)) {
                    self.failed = true;
                }
                self.events.push(ev);
            }
        }
        fn setup_failed(&mut self) -> bool {
            self.failed
        }
        fn now_us(&mut self) -> u64 {
            1_000_000
        }
    }

    #[test]
    fn register_and_receive_job_then_exit() {
        let mut inbound = Vec::new();
        inbound.extend_from_slice(&encode_msg(&StratumMessage::RegisterResponse(
            RegisterResponse {
                status: RegisterStatus::Accepted,
                network_magic: MAINNET_MAGIC,
                server_identity: "node",
                server_agent: "sld/0.4.0",
                session_extranonce: &[1, 2],
                reject_reason: "",
            },
        )));
        inbound.extend_from_slice(&encode_msg(&StratumMessage::SetTarget(SetTarget {
            target: &DIFF1_TARGET_LE,
            target_id: 1,
        })));
        let prev = [0x11u8; 32];
        inbound.extend_from_slice(&encode_msg(&StratumMessage::MiningJob(MiningJob {
            job_id: 7,
            version_rolling_mask: 0x1FFF_E000,
            coinbase_version: 2,
            coinbase_sequence: 0xFFFF_FFFF,
            coinbase_lock_time: 0,
            script_sig_head: &[0x03, 0x01, 0x02, 0x03],
            template_graffiti: b"/node/",
            script_sig_tail: &[],
            template_vout_count: 0,
            template_vouts: &[],
            merkle_path: &[],
            version: 0x2000_0000,
            prev_hash: &prev,
            ntime: 1_700_000_000,
            nbits: 0x1d00_ffff,
            height: 900_000,
            total_sats: 312_500_000,
            unallocated_sats: 312_500_000,
            tx_count: 1,
            coinbase_weight_budget: 8_000,
            graffiti_budget: 16,
            script_sig_len: 0,
        })));

        let mut io = MockIo {
            sent: Vec::new(),
            inbound: inbound.into(),
            timeouts_left: 0,
        };
        let session = Mutex::new(Session::new(String::new(), Vec::new()));
        let mut hooks = MockHooks {
            session: &session,
            events: Vec::new(),
            connected: false,
            failed: false,
            stop_after_job: true,
        };
        let setup = Setup {
            user: "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4",
            agent: "NerdAxe",
            nominal_hash_rate: 1_000_000_000_000,
            payout_address: "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4",
            graffiti: Vec::new(),
        };

        let exit = run(&mut io, &mut hooks, &setup, &session);
        assert_eq!(exit, Exit::ExitRequested);
        assert!(hooks.connected);
        assert!(!io.sent.is_empty());
        assert!(hooks.events.iter().any(|e| matches!(e, Event::Job { .. })));
    }

    #[test]
    fn register_timeout_fails() {
        let mut io = MockIo {
            sent: Vec::new(),
            inbound: VecDeque::new(),
            timeouts_left: 20,
        };
        let session = Mutex::new(Session::new(String::new(), Vec::new()));
        let mut hooks = MockHooks {
            session: &session,
            events: Vec::new(),
            connected: false,
            failed: false,
            stop_after_job: false,
        };
        let setup = Setup {
            user: "worker",
            agent: "NerdAxe",
            nominal_hash_rate: 0,
            payout_address: "",
            graffiti: Vec::new(),
        };
        assert_eq!(
            run(&mut io, &mut hooks, &setup, &session),
            Exit::RegisterFailed
        );
        assert!(!hooks.connected);
    }
}
