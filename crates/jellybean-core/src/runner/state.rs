//! The run state of a VM and the transitions allowed between states.

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::{Error, Result};

/// Where a VM is in its life cycle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum VmState {
    Stopped,
    /// QEMU was spawned; QMP is not answering yet.
    Starting,
    Running,
    Paused,
    /// A shutdown was requested and the guest has not exited yet.
    Stopping,
    /// QEMU exited on its own with an error (or was killed by a signal).
    Crashed {
        /// Exit code; `None` when QEMU was killed by a signal.
        code: Option<i32>,
        /// The end of the QEMU log, to show why.
        last_log_lines: Vec<String>,
    },
}

impl VmState {
    /// A short name for messages: `stopped`, `crashed`, …
    pub fn name(&self) -> &'static str {
        match self {
            VmState::Stopped => "stopped",
            VmState::Starting => "starting",
            VmState::Running => "running",
            VmState::Paused => "paused",
            VmState::Stopping => "stopping",
            VmState::Crashed { .. } => "crashed",
        }
    }

    /// True while a QEMU process exists (everything but Stopped and Crashed).
    pub fn is_active(&self) -> bool {
        !matches!(self, VmState::Stopped | VmState::Crashed { .. })
    }

    /// Whether going from `self` to `next` is allowed.
    pub fn can_become(&self, next: &VmState) -> bool {
        use VmState::*;
        match (self, next) {
            // Starting again after a crash, or dismissing the crash.
            (Stopped | Crashed { .. }, Starting) => true,
            (Crashed { .. }, Stopped) => true,
            (Starting, Running | Paused) => true,
            (Running, Paused | Stopping) => true,
            (Paused, Running | Stopping) => true,
            // The guest ignored the shutdown request, or resumed/paused meanwhile.
            (Stopping, Running | Paused) => true,
            // A process can end at any moment.
            (Starting | Running | Paused | Stopping, Stopped | Crashed { .. }) => true,
            _ => false,
        }
    }

    /// Moves to `next`, or fails with [`Error::Busy`] when that is not allowed.
    pub fn transition(&mut self, next: VmState) -> Result<()> {
        if !self.can_become(&next) {
            return Err(Error::Busy(format!(
                "A VM that is {} can't become {}.",
                self.name(),
                next.name()
            )));
        }
        *self = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use VmState::*;

    fn crashed() -> VmState {
        Crashed {
            code: Some(1),
            last_log_lines: vec!["boom".into()],
        }
    }

    fn all() -> Vec<VmState> {
        vec![Stopped, Starting, Running, Paused, Stopping, crashed()]
    }

    #[test]
    fn legal_transitions() {
        let legal = [
            (Stopped, Starting),
            (crashed(), Starting),
            (crashed(), Stopped),
            (Starting, Running),
            (Starting, Paused),
            (Starting, crashed()),
            (Running, Paused),
            (Paused, Running),
            (Running, Stopping),
            (Paused, Stopping),
            (Stopping, Stopped),
            (Stopping, Running),
            (Running, Stopped),
            (Running, crashed()),
        ];
        for (from, to) in legal {
            let mut s = from.clone();
            s.transition(to.clone())
                .unwrap_or_else(|e| panic!("{from:?} → {to:?}: {e}"));
            assert_eq!(s, to);
        }
    }

    #[test]
    fn illegal_transitions_are_busy_and_keep_the_state() {
        let illegal = [
            (Stopped, Running),
            (Stopped, Paused),
            (Stopped, Stopping),
            (Stopped, Stopped),
            (Stopped, crashed()),
            (Running, Starting),
            (Running, Running),
            (Paused, Starting),
            (Starting, Starting),
            (Starting, Stopping),
            (Stopping, Starting),
            (crashed(), Running),
            (crashed(), crashed()),
        ];
        for (from, to) in illegal {
            let mut s = from.clone();
            let err = s.transition(to.clone()).unwrap_err();
            assert!(matches!(err, Error::Busy(_)), "{from:?} → {to:?}");
            assert_eq!(s, from);
        }
    }

    #[test]
    fn every_pair_is_decided_consistently() {
        // Nothing may go to Starting while a process exists.
        for from in all() {
            assert_eq!(from.can_become(&Starting), !from.is_active(), "{from:?}");
        }
    }

    #[test]
    fn serializes_with_a_state_tag() {
        assert_eq!(
            serde_json::to_value(&Running).unwrap(),
            serde_json::json!({ "state": "running" })
        );
        assert_eq!(
            serde_json::to_value(crashed()).unwrap(),
            serde_json::json!({ "state": "crashed", "code": 1, "last_log_lines": ["boom"] })
        );
    }
}
