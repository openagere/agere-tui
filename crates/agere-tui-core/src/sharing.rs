//! Pure client-side session sharing, write-ownership, and event sequence state.

use agere_protocol::{SharingMode, SharingRole};

/// Verdict after inspecting an incoming server event sequence number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeqDecision {
    Apply,
    Duplicate,
    Resync,
}

/// Tracks connection topology, write holder status, and ordered sequence watermarks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SharingState {
    pub mode: SharingMode,
    pub role: SharingRole,
    pub holder: Option<String>,
    pub parked: bool,
    pub last_seq: u64,
}

impl SharingState {
    /// True only when this client holds active write ownership and the session is not parked.
    pub fn can_write(&self) -> bool {
        self.role == SharingRole::Holder && !self.parked
    }

    /// True when connected in shared mode as a read-only observer or parked session.
    pub fn is_read_only(&self) -> bool {
        !self.can_write()
    }

    /// Validate monotonic event sequence numbers; gaps require a full `session/read` resync.
    pub fn apply_seq(&mut self, seq: u64) -> SeqDecision {
        if seq == 0 {
            return SeqDecision::Apply;
        }
        if seq <= self.last_seq {
            return SeqDecision::Duplicate;
        }
        if self.last_seq > 0 && seq > self.last_seq + 1 {
            self.last_seq = seq;
            return SeqDecision::Resync;
        }
        self.last_seq = seq;
        SeqDecision::Apply
    }

    /// Reset sequence tracking after a full `session/read` resync snapshot.
    pub fn reset_seq(&mut self, seq: u64) {
        self.last_seq = seq;
    }

    /// Transition to read-only observer when the server reports `forbidden: not_holder`.
    pub fn on_forbidden_not_holder(&mut self, holder: Option<String>) {
        self.role = SharingRole::Observer;
        self.holder = holder;
    }

    /// Mark the session parked after holder disconnect.
    pub fn on_parked(&mut self) {
        self.parked = true;
    }

    /// Restore active write ownership after `/takeover` succeeds.
    pub fn on_takeover_granted(&mut self) {
        self.role = SharingRole::Holder;
        self.holder = None;
        self.parked = false;
    }
}
