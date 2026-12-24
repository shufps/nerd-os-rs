//! Stratum Local client (BIP: Stratum Local, spec v0.4.0 / `stratum-local` 0.5).
//!
//! Uses the `no_std` `stratum-local` crate for single-segment Cap'n Proto wire
//! framing, job budget validation, target tracking, and in-flight share IDs.
//! Emits [`crate::pool::stratum_v2::session::ExtendedJob`] into the shared
//! `mining::jobs::sv2_extended` pipeline so hardware-accelerated SHA-256 and
//! ASIC/CAN job distribution work without duplicating job table logic.

pub mod connection;
pub mod session;

/// Maximum inbound Stratum Local frame accepted (matches `stratum-local`'s
/// 64 KiB `MAX_FRAME_SIZE`, allocated once per connection in PSRAM).
pub const MAX_RECV_SIZE: usize = stratum_local::MAX_FRAME_SIZE;
