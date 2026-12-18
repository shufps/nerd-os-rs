//! Stratum Local protocol session state: registration, `SetTarget` tracking,
//! `MiningJob` validation & coinbase splitting, mid-job retarget re-emission,
//! `SubmitShare` assembly, and `ShareResponse` accounting.

use std::collections::VecDeque;

use stratum_local::{
    build_txout, decode_frame, encode_frame, network_name, stream_coinbase_prefix,
    stream_coinbase_suffix, validate_job_additions, CoinbaseParts, DecodeError, InFlightShares,
    MiningJob, RegisterRequest, RegisterStatus, ShareStatus, StratumMessage, SubmitShare,
    TargetState, MAINNET_MAGIC, MAX_MINER_EXTRANONCE_LEN, MAX_TXOUT_LEN, MAX_USER_AGENT_LEN,
    MAX_USER_IDENTITY_LEN, REGTEST_MAGIC, SIGNET_MAGIC, TESTNET4_MAGIC, TESTNET5_MAGIC,
};

use crate::log::log;
use crate::pool::stratum_v2::protocol::target_to_pdiff;
use crate::pool::stratum_v2::session::ExtendedJob;

const TAG: &core::ffi::CStr = c"stratum_local";

/// Rolling extranonce2 width requested in Open Mode (4 bytes = 2^32 jobs).
const OPEN_MODE_DESIRED_EN2: usize = 4;
/// Maximum dispatched jobs kept for in-flight share lookup (covers retargets
/// and recent jobs across all ASIC slots).
const MAX_TRACKED_JOBS: usize = 32;
/// Maximum in-flight shares tracked for round-trip latency reporting.
const MAX_IN_FLIGHT: usize = 32;

/// Events emitted by [`Session`] for the pool manager to dispatch.
#[derive(Clone, Debug)]
pub enum Event {
    /// Network `nbits` of a new job (updates network difficulty stats).
    NetworkDifficulty(u32),
    /// Pool difficulty changed via `SetTarget`.
    PoolDifficulty(u32),
    /// A candidate job ready for `mining::jobs::sv2_extended`.
    Job {
        job: ExtendedJob,
        clean: bool,
        extranonce_size: u8,
        version_mask: u32,
        difficulty: u32,
    },
    /// Server response to a submitted share.
    ShareResult {
        accepted: bool,
        block_found: bool,
        latency_us: Option<u64>,
        reason: String,
    },
    /// Unrecoverable setup error (e.g. rejected registration).
    SetupFailed(String),
}

/// Owned copy of the latest valid `MiningJob` so a mid-job `SetTarget` can
/// re-emit it under a fresh local job ID paired with the new `target_id`.
#[derive(Clone)]
struct StoredJob {
    ext: ExtendedJob,
    meta: DispatchedJob,
    version_mask: u32,
}

/// Metadata retained per emitted `local_job_id` so `SubmitShare` always pairs
/// the exact `wire_job_id`, `target_id`, and coinbase additions hashed by the
/// ASIC.
#[derive(Clone)]
struct DispatchedJob {
    local_job_id: u32,
    wire_job_id: u32,
    target_id: u8,
    en2_len: usize,
    miner_vout_count: u16,
    miner_vouts: Vec<u8>,
    miner_graffiti: Vec<u8>,
    coinbase_weight_need: u32,
}

pub struct Session {
    registered: bool,
    session_extranonce: Vec<u8>,
    payout_address: String,
    payout_script: Option<Vec<u8>>,
    graffiti: Vec<u8>,
    warned_no_payout: bool,
    target: TargetState,
    last_prev_hash: Option<[u8; 32]>,
    last_job: Option<StoredJob>,
    dispatched: VecDeque<DispatchedJob>,
    next_local_job_id: u32,
    in_flight: InFlightShares<MAX_IN_FLIGHT, u64>,
    events: VecDeque<Event>,
}

impl Session {
    pub fn new(payout_address: String, graffiti: Vec<u8>) -> Self {
        Self {
            registered: false,
            session_extranonce: Vec::new(),
            payout_address,
            payout_script: None,
            graffiti,
            warned_no_payout: false,
            target: TargetState::new(),
            last_prev_hash: None,
            last_job: None,
            dispatched: VecDeque::with_capacity(MAX_TRACKED_JOBS),
            next_local_job_id: 1,
            in_flight: InFlightShares::new(),
            events: VecDeque::new(),
        }
    }

    pub fn is_registered(&self) -> bool {
        self.registered
    }

    pub fn pop_event(&mut self) -> Option<Event> {
        self.events.pop_front()
    }

    /// Encode a `RegisterRequest` frame.
    pub fn build_register(user: &str, agent: &str, nominal_hash_rate: u64) -> Option<Vec<u8>> {
        let user_clamped = &user[..user.floor_char_boundary(MAX_USER_IDENTITY_LEN)];
        let agent_clamped = &agent[..agent.floor_char_boundary(MAX_USER_AGENT_LEN)];
        encode_frame_vec(
            &StratumMessage::RegisterRequest(RegisterRequest {
                user_identity: user_clamped,
                user_agent: agent_clamped,
                nominal_hash_rate,
            }),
            512,
        )
    }

    /// Handle one complete inbound Cap'n Proto frame.
    pub fn handle_frame(&mut self, frame: &[u8], now_us: u64) -> Result<(), DecodeError> {
        let msg = decode_frame(frame)?;
        match msg {
            StratumMessage::RegisterResponse(resp) => {
                if resp.status != RegisterStatus::Accepted {
                    let reason = if resp.reject_reason.is_empty() {
                        format!("{:?}", resp.status)
                    } else {
                        resp.reject_reason.to_string()
                    };
                    self.events
                        .push_back(Event::SetupFailed(format!("register rejected: {reason}")));
                    return Ok(());
                }
                self.registered = true;
                self.session_extranonce = resp.session_extranonce.to_vec();
                self.payout_script = if self.payout_address.is_empty() {
                    None
                } else if !address_matches_magic(&self.payout_address, resp.network_magic) {
                    log!(
                        Warn,
                        TAG,
                        "Payout address '{}' does not match server network {} (0x{:08x}); ignoring payout script",
                        self.payout_address,
                        network_name(resp.network_magic),
                        resp.network_magic
                    );
                    None
                } else {
                    let spk = crate::pool::gbt::payout_script(&self.payout_address);
                    if spk.is_none() {
                        log!(
                            Warn,
                            TAG,
                            "Payout address '{}' is invalid; ignoring payout script",
                            self.payout_address
                        );
                    }
                    spk
                };
                log!(
                    Info,
                    TAG,
                    "Registered with {} ({}), network={} (0x{:08x}), session_en={}B",
                    resp.server_identity,
                    resp.server_agent,
                    network_name(resp.network_magic),
                    resp.network_magic,
                    self.session_extranonce.len()
                );
            }
            StratumMessage::SetTarget(st) => {
                let changed = !self.target.has_explicit_target()
                    || self.target.target_id() != st.target_id
                    || self.target.target() != st.target;
                self.target.apply(&st);
                let diff = target_to_pdiff(st.target);
                self.events.push_back(Event::PoolDifficulty(diff));
                if changed && self.registered {
                    // Re-emit active job under a fresh local_job_id paired with
                    // the new target_id so subsequent shares carry the new ID.
                    if let Some(job) = self.last_job.clone() {
                        self.emit_stored_job(job, false);
                    }
                }
            }
            StratumMessage::MiningJob(job) => {
                if !self.registered {
                    log!(Warn, TAG, "Ignoring MiningJob before RegisterResponse");
                    return Ok(());
                }
                self.handle_mining_job(&job);
            }
            StratumMessage::ShareResponse(resp) => {
                let latency_us = self
                    .in_flight
                    .take(resp.job_id, resp.share_id)
                    .map(|sent| now_us.saturating_sub(sent));
                let accepted = resp.status == ShareStatus::Accepted;
                self.events.push_back(Event::ShareResult {
                    accepted,
                    block_found: accepted && resp.block_found,
                    latency_us,
                    reason: resp.reason.to_string(),
                });
            }
            StratumMessage::RegisterRequest(_)
            | StratumMessage::SubmitShare(_)
            | StratumMessage::Unknown(_) => {}
        }
        Ok(())
    }

    fn handle_mining_job(&mut self, job: &MiningJob<'_>) {
        // Build optional miner payout TxOut when unallocated_sats > 0.
        let mut vout_buf = [0u8; MAX_TXOUT_LEN];
        let (miner_vouts, miner_vout_count): (&[u8], u16) = if job.unallocated_sats > 0 {
            if let Some(ref spk) = self.payout_script {
                match build_txout(job.unallocated_sats, spk, &mut vout_buf) {
                    Some(n) => (&vout_buf[..n], 1),
                    None => {
                        log!(Error, TAG, "Failed to serialize miner payout TxOut");
                        return;
                    }
                }
            } else {
                if !self.warned_no_payout {
                    self.warned_no_payout = true;
                    log!(
                        Warn,
                        TAG,
                        "Server offers {} unallocated sats (Open Mode) but user has no valid payout address",
                        job.unallocated_sats
                    );
                }
                (&[], 0)
            }
        } else {
            (&[], 0)
        };

        let validated = match validate_job_additions(
            job,
            &self.session_extranonce,
            OPEN_MODE_DESIRED_EN2,
            miner_vouts,
            miner_vout_count,
            &self.graffiti,
        ) {
            Ok(v) => v,
            Err(e) => {
                log!(
                    Warn,
                    TAG,
                    "Dropping invalid MiningJob {}: {:?}",
                    job.job_id,
                    e
                );
                return;
            }
        };

        let miner_graffiti = &self.graffiti[..validated.miner_graffiti_len];
        let parts =
            CoinbaseParts::from_job(job, &[], miner_graffiti, miner_vout_count, miner_vouts);
        let extranonce_len = self.session_extranonce.len() + validated.en2_len;

        let mut coinbase_prefix = Vec::new();
        stream_coinbase_prefix(&parts, extranonce_len, |b| {
            coinbase_prefix.extend_from_slice(b);
        });
        let mut coinbase_suffix = Vec::new();
        stream_coinbase_suffix(&parts, |b| {
            coinbase_suffix.extend_from_slice(b);
        });

        let merkle_path = job.merkle_path.as_chunks::<32>().0.to_vec();

        let prev_hash = *job.prev_hash;
        let clean = self.last_prev_hash != Some(prev_hash);
        self.last_prev_hash = Some(prev_hash);
        self.events.push_back(Event::NetworkDifficulty(job.nbits));

        let stored = StoredJob {
            ext: ExtendedJob {
                job_id: 0,
                version: job.version,
                prev_hash,
                ntime: job.ntime,
                nbits: job.nbits,
                merkle_path,
                coinbase_prefix,
                coinbase_suffix,
                extranonce_prefix: self.session_extranonce.clone(),
            },
            meta: DispatchedJob {
                local_job_id: 0,
                wire_job_id: job.job_id,
                target_id: 0,
                en2_len: validated.en2_len,
                miner_vout_count,
                miner_vouts: miner_vouts.to_vec(),
                miner_graffiti: miner_graffiti.to_vec(),
                coinbase_weight_need: validated.coinbase_weight_need,
            },
            version_mask: job.version_rolling_mask,
        };
        self.last_job = Some(stored.clone());
        if self.target.has_explicit_target() {
            self.emit_stored_job(stored, clean);
        }
    }

    fn emit_stored_job(&mut self, mut stored: StoredJob, clean: bool) {
        let local_job_id = self.next_local_job_id;
        self.next_local_job_id = self.next_local_job_id.wrapping_add(1).max(1);

        stored.ext.job_id = local_job_id;
        stored.meta.local_job_id = local_job_id;
        stored.meta.target_id = self.target.target_id();
        let extranonce_size = stored.meta.en2_len as u8;

        if self.dispatched.len() >= MAX_TRACKED_JOBS {
            self.dispatched.pop_front();
        }
        self.dispatched.push_back(stored.meta);

        let difficulty = target_to_pdiff(self.target.target());
        self.events.push_back(Event::Job {
            job: stored.ext,
            clean,
            extranonce_size,
            version_mask: stored.version_mask,
            difficulty,
        });
    }

    /// Encode a `SubmitShare` frame for a share found by the ASICs.
    pub fn build_submit(
        &mut self,
        job_id_bytes: &[u8],
        extranonce2_hex: &[u8],
        ntime: u32,
        nonce: u32,
        version: u32,
        now_us: u64,
    ) -> Option<Vec<u8>> {
        if !self.registered {
            return None;
        }
        let local_job_id: u32 = core::str::from_utf8(job_id_bytes).ok()?.parse().ok()?;
        let disp = self
            .dispatched
            .iter()
            .rev()
            .find(|d| d.local_job_id == local_job_id)?
            .clone();

        let se_len = self.session_extranonce.len();
        let en_total = se_len + disp.en2_len;
        if en_total > MAX_MINER_EXTRANONCE_LEN
            || extranonce2_hex.len() != disp.en2_len * 2
            || !extranonce2_hex.iter().all(u8::is_ascii_hexdigit)
        {
            return None;
        }
        let mut miner_extranonce = [0u8; MAX_MINER_EXTRANONCE_LEN];
        miner_extranonce[..se_len].copy_from_slice(&self.session_extranonce);
        crate::util::cutil::hex2bin(extranonce2_hex, &mut miner_extranonce[se_len..en_total]);

        let share_id = self
            .in_flight
            .allocate(disp.wire_job_id, now_us)
            .unwrap_or(0);

        encode_frame_vec(
            &StratumMessage::SubmitShare(SubmitShare {
                share_id,
                target_id: disp.target_id,
                job_id: disp.wire_job_id,
                nonce,
                ntime,
                version,
                miner_extranonce: &miner_extranonce[..en_total],
                miner_graffiti: &disp.miner_graffiti,
                miner_vout_count: disp.miner_vout_count,
                miner_vouts: &disp.miner_vouts,
                coinbase_weight_need: disp.coinbase_weight_need,
            }),
            256 + disp.miner_graffiti.len() + disp.miner_vouts.len(),
        )
    }
}

fn encode_frame_vec(msg: &StratumMessage<'_>, cap: usize) -> Option<Vec<u8>> {
    let mut buf = vec![0u8; cap];
    let len = encode_frame(msg, &mut buf).ok()?;
    buf.truncate(len);
    Some(buf)
}

fn address_matches_magic(addr: &str, magic: u32) -> bool {
    let b = addr.as_bytes();
    let is_mainnet = addr.len() >= 3 && addr[..3].eq_ignore_ascii_case("bc1")
        || matches!(b.first(), Some(b'1' | b'3'));
    let is_testnet = addr.len() >= 3 && addr[..3].eq_ignore_ascii_case("tb1")
        || matches!(b.first(), Some(b'm' | b'n' | b'2'));
    let is_regtest = addr.len() >= 5 && addr[..5].eq_ignore_ascii_case("bcrt1");
    match magic {
        MAINNET_MAGIC => is_mainnet,
        TESTNET4_MAGIC | TESTNET5_MAGIC | SIGNET_MAGIC => is_testnet,
        REGTEST_MAGIC => is_regtest || is_testnet,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stratum_local::{
        encode_frame, RegisterResponse, SetTarget, ShareResponse, DIFF1_TARGET_LE,
    };

    fn encode_msg(msg: &StratumMessage<'_>) -> Vec<u8> {
        let mut buf = vec![0u8; 1024];
        let n = encode_frame(msg, &mut buf).expect("encode");
        buf.truncate(n);
        buf
    }

    #[test]
    fn register_target_job_retarget_and_submit_roundtrip() {
        let mut s = Session::new(
            "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4".into(),
            b"/nerd-os/".to_vec(),
        );

        // 1. RegisterRequest encodes cleanly
        let reg = Session::build_register(
            "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4.rig1",
            "nerd-os-rs/2.0",
            5_000_000_000_000,
        )
        .expect("register frame");
        assert!(matches!(
            decode_frame(&reg),
            Ok(StratumMessage::RegisterRequest(_))
        ));

        // 2. RegisterResponse Accepted
        let resp = encode_msg(&StratumMessage::RegisterResponse(RegisterResponse {
            status: RegisterStatus::Accepted,
            network_magic: MAINNET_MAGIC,
            server_identity: "node",
            server_agent: "sl-server/0.4.0",
            session_extranonce: &[0x42, 0x11],
            reject_reason: "",
        }));
        s.handle_frame(&resp, 100).unwrap();
        assert!(s.is_registered());

        // 3. Initial SetTarget (target_id = 1)
        let st1 = encode_msg(&StratumMessage::SetTarget(SetTarget {
            target: &DIFF1_TARGET_LE,
            target_id: 1,
        }));
        s.handle_frame(&st1, 200).unwrap();
        assert!(matches!(s.pop_event(), Some(Event::PoolDifficulty(1))));

        // 4. MiningJob (Open Mode)
        let prev = [0xAAu8; 32];
        let vouts = [0, 0, 0, 0, 0, 0, 0, 0, 1, 0x6a];
        let job = encode_msg(&StratumMessage::MiningJob(MiningJob {
            job_id: 77,
            version_rolling_mask: 0x1FFF_E000,
            coinbase_version: 2,
            coinbase_sequence: 0xFFFF_FFFF,
            coinbase_lock_time: 0,
            script_sig_head: &[0x03, 0x01, 0x02, 0x03],
            template_graffiti: b"/node/",
            script_sig_tail: &[],
            template_vout_count: 1,
            template_vouts: &vouts,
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
        }));
        s.handle_frame(&job, 300).unwrap();
        assert!(matches!(
            s.pop_event(),
            Some(Event::NetworkDifficulty(0x1d00_ffff))
        ));
        let local_id_1 = match s.pop_event() {
            Some(Event::Job {
                job,
                clean,
                extranonce_size,
                ..
            }) => {
                assert!(clean);
                assert_eq!(extranonce_size, 4);
                job.job_id
            }
            other => panic!("expected Job, got {other:?}"),
        };

        // 5. Mid-job SetTarget (target_id = 2) re-emits under a new local_job_id
        let st2 = encode_msg(&StratumMessage::SetTarget(SetTarget {
            target: &DIFF1_TARGET_LE,
            target_id: 2,
        }));
        s.handle_frame(&st2, 400).unwrap();
        assert!(matches!(s.pop_event(), Some(Event::PoolDifficulty(1))));
        let local_id_2 = match s.pop_event() {
            Some(Event::Job { job, clean, .. }) => {
                assert!(!clean);
                assert_ne!(job.job_id, local_id_1);
                job.job_id
            }
            other => panic!("expected re-emitted Job, got {other:?}"),
        };

        // 6. Share submitted for old local_id_1 carries target_id == 1;
        //    share for new local_id_2 carries target_id == 2.
        let sub1 = s
            .build_submit(
                local_id_1.to_string().as_bytes(),
                b"00000001",
                1_700_000_000,
                123,
                0x2000_0000,
                500,
            )
            .expect("submit 1");
        let share1_id = match decode_frame(&sub1).unwrap() {
            StratumMessage::SubmitShare(sh) => {
                assert_eq!(sh.job_id, 77);
                assert_eq!(sh.target_id, 1);
                assert_eq!(sh.miner_extranonce, &[0x42, 0x11, 0, 0, 0, 1]);
                assert_eq!(sh.miner_vout_count, 1);
                assert_eq!(sh.miner_graffiti, b"/nerd-os/");
                sh.share_id
            }
            other => panic!("expected SubmitShare, got {other:?}"),
        };

        let sub2 = s
            .build_submit(
                local_id_2.to_string().as_bytes(),
                b"00000002",
                1_700_000_000,
                456,
                0x2000_0000,
                600,
            )
            .expect("submit 2");
        match decode_frame(&sub2).unwrap() {
            StratumMessage::SubmitShare(sh) => {
                assert_eq!(sh.job_id, 77);
                assert_eq!(sh.target_id, 2);
            }
            other => panic!("expected SubmitShare, got {other:?}"),
        }

        // 7. ShareResponse computes latency from in_flight map
        let sr = encode_msg(&StratumMessage::ShareResponse(ShareResponse {
            share_id: share1_id,
            job_id: 77,
            status: ShareStatus::Accepted,
            block_found: true,
            reason: "",
        }));
        s.handle_frame(&sr, 750).unwrap();
        match s.pop_event() {
            Some(Event::ShareResult {
                accepted,
                block_found,
                latency_us,
                ..
            }) => {
                assert!(accepted);
                assert!(block_found);
                assert_eq!(latency_us, Some(250));
            }
            other => panic!("expected ShareResult, got {other:?}"),
        }
    }
}
