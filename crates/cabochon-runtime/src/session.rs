//! Distinct session identifiers prevent mixing subjects and transaction keys.

use std::num::NonZeroU64;

use newt_hype::base_newtype;

base_newtype!(Principal);
base_newtype!(Transaction);
/// Host-authenticated principal in one session.
pub type Subject = Principal<NonZeroU64>;
/// Coordinator-assigned transaction identifier.
pub type TransactionId = Transaction<NonZeroU64>;
