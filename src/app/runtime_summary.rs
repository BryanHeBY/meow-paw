//! A safe display projection. Never read or serialize the managed YAML to show settings.
use super::{EngineStatus, RoutingMode, Snapshot};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuntimeSummary {
    pub epoch: u64,
    pub mixed_port: u16,
    pub mode: Option<RoutingMode>,
}

impl Snapshot {
    /// Only confirmed active settings. An apply reservation makes the old receipt ambiguous.
    pub fn runtime_summary(&self) -> Option<RuntimeSummary> {
        let EngineStatus::Running { mixed_port } = self.engine else {
            return None;
        };
        if self.apply_pending() || self.profile.is_none() || mixed_port == 0 {
            return None;
        }
        Some(RuntimeSummary {
            epoch: self.probe_epoch,
            mixed_port,
            mode: self.mode,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_summary_requires_an_owned_running_profile_and_no_pending_apply() {
        let mut s = Snapshot::default();
        assert!(s.runtime_summary().is_none());
        s.engine = EngineStatus::Running { mixed_port: 17890 };
        assert!(s.runtime_summary().is_none());
        s.profile = Some("/fixture/private-profile-secret.yaml".into());
        s.probe_epoch = 8;
        let receipt = s.runtime_summary().unwrap();
        assert_eq!(receipt.epoch, 8);
        assert_eq!(receipt.mixed_port, 17890);
        assert_eq!(receipt.mode, None);
        assert!(!format!("{receipt:?}").contains("secret"));
        s.mode = Some(RoutingMode::Global);
        assert_eq!(s.runtime_summary().unwrap().mode, Some(RoutingMode::Global));
        s.applying_profile = Some("/fixture/new.yaml".into());
        assert!(s.runtime_summary().is_none());
        s.applying_profile = None;
        s.apply_reservation = Some(super::super::ApplyReservation {
            id: 10,
            generation: 8,
        });
        assert!(s.runtime_summary().is_none());
        s.apply_reservation = None;
        s.engine = EngineStatus::Stopped;
        assert!(s.runtime_summary().is_none());
    }
}
