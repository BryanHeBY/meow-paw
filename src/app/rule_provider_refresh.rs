//! One explicit mutation of one rule provider in the owned controller.
use super::{ControllerError, EngineStatus, Session, Snapshot};
use crate::engine::controller::is_rule_provider_segment;
use std::{
    sync::{Mutex, mpsc},
    thread,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleProviderRefreshRequest {
    epoch: u64,
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleProviderRefreshOutcome {
    Updated,
    Missing,
    Rejected,
    Uncertain,
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum RuleProviderRefresh {
    #[default]
    Idle,
    Queued(RuleProviderRefreshRequest),
    Running(RuleProviderRefreshRequest),
    Finished(RuleProviderRefreshRequest, RuleProviderRefreshOutcome),
}

impl RuleProviderRefresh {
    pub fn blocks_apply(&self) -> bool {
        matches!(
            self,
            Self::Queued(_)
                | Self::Running(_)
                | Self::Finished(_, RuleProviderRefreshOutcome::Uncertain)
        )
    }

    pub(super) fn cancel_queued(&mut self) {
        if matches!(self, Self::Queued(_)) {
            *self = Self::Idle;
        }
    }

    fn active(&self) -> bool {
        matches!(self, Self::Queued(_) | Self::Running(_))
    }
}

impl Snapshot {
    pub fn can_refresh_rule_provider(&self, epoch: u64, name: &str) -> bool {
        self.rule_provider_target(epoch, name) && !self.rule_provider_refresh.blocks_apply()
    }

    fn rule_provider_target(&self, epoch: u64, name: &str) -> bool {
        self.probe_epoch == epoch
            && matches!(self.engine, EngineStatus::Running { .. })
            && !self.apply_pending()
            && !self.rule_provider_pending
            && self.rule_provider_error.is_none()
            && is_rule_provider_segment(name)
            && self
                .rule_providers
                .as_ref()
                .and_then(|providers| providers.get(name))
                .is_some_and(|status| {
                    status.vehicle_type == "HTTP" || status.vehicle_type == "File"
                })
    }
}

pub(super) fn reserve(snapshot: &mut Snapshot, epoch: u64, name: &str) -> bool {
    if !snapshot.can_refresh_rule_provider(epoch, name) {
        return false;
    }
    snapshot.rule_provider_refresh = RuleProviderRefresh::Queued(RuleProviderRefreshRequest {
        epoch,
        name: name.to_owned(),
    });
    true
}

pub(super) fn begin(snapshot: &mut Snapshot, epoch: u64) -> Option<RuleProviderRefreshRequest> {
    let RuleProviderRefresh::Queued(request) = &snapshot.rule_provider_refresh else {
        return None;
    };
    if request.epoch != epoch || !snapshot.rule_provider_target(epoch, &request.name) {
        snapshot.rule_provider_refresh = RuleProviderRefresh::Idle;
        return None;
    }
    let request = request.clone();
    snapshot.rule_provider_refresh = RuleProviderRefresh::Running(request.clone());
    Some(request)
}

pub(super) fn is_active(snapshot: &Snapshot) -> bool {
    snapshot.rule_provider_refresh.active()
}

pub(super) fn finish(
    snapshot: &mut Snapshot,
    request: RuleProviderRefreshRequest,
    result: Option<Result<(), ControllerError>>,
) -> bool {
    if request.epoch != snapshot.probe_epoch
        || !matches!(snapshot.engine, EngineStatus::Running { .. })
        || !matches!(&snapshot.rule_provider_refresh, RuleProviderRefresh::Running(current) if current == &request)
    {
        return false;
    }
    use RuleProviderRefreshOutcome::{Failed, Missing, Rejected, Uncertain, Updated};
    let outcome = match result {
        Some(Ok(())) => Updated,
        Some(Err(ControllerError::Status(404))) => Missing,
        Some(Err(ControllerError::Status(503))) => Rejected,
        // A missing or undocumented reply cannot prove that the remotely
        // accepted PUT stopped. Keep the old data and fence later mutations.
        Some(Err(_)) => Uncertain,
        None => Failed,
    };
    let request_epoch = request.epoch;
    snapshot.rule_provider_refresh = RuleProviderRefresh::Finished(request, outcome);
    if matches!(outcome, Updated | Missing) {
        super::begin_rule_provider_read(snapshot, request_epoch);
    }
    true
}

type Completion = (RuleProviderRefreshRequest, Result<(), ControllerError>);

pub(super) struct Worker {
    tx: mpsc::Sender<Completion>,
    rx: mpsc::Receiver<Completion>,
    inflight: bool,
}

impl Worker {
    pub(super) fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            inflight: false,
        }
    }

    pub(super) fn poll(
        &mut self,
        snapshot: &Mutex<Snapshot>,
        active: Option<&Session>,
        generation: u64,
        cancelled: impl Fn() -> bool,
    ) {
        if let Ok((request, result)) = self.rx.try_recv() {
            self.inflight = false;
            let mut snapshot = snapshot.lock().expect("snapshot poisoned");
            if finish(&mut snapshot, request, Some(result)) {
                snapshot.revision = snapshot.revision.wrapping_add(1);
            }
        }
        let Some(active) = active.filter(|_| !self.inflight) else {
            return;
        };
        let mut snapshot = snapshot.lock().expect("snapshot poisoned");
        if cancelled()
            || !matches!(
                snapshot.rule_provider_refresh,
                RuleProviderRefresh::Queued(_)
            )
        {
            return;
        }
        // Generation/target/Stop are revalidated under the same admission
        // lock used by live Apply and retirement. The already-issued PUT
        // may finish against this exact retired controller, never its replacement.
        if let Some(request) = begin(&mut snapshot, generation) {
            let owned = request.clone();
            let tx = self.tx.clone();
            let controller = active.controller.clone();
            if thread::Builder::new()
                .name("paw-rule-refresh".into())
                .spawn(move || {
                    let result = controller.refresh_rule_provider(&owned.name);
                    let _ = tx.send((owned, result));
                })
                .is_ok()
            {
                self.inflight = true;
            } else {
                finish(&mut snapshot, request, None);
            }
        }
        snapshot.revision = snapshot.revision.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::controller::RuleProviderStatus;
    use std::{collections::BTreeMap, sync::Arc};

    fn seeded(epoch: u64) -> Snapshot {
        let statuses = [
            ("http/list", "HTTP"),
            ("local", "File"),
            ("inline", "Inline"),
            ("old-core", ""),
            (".", "HTTP"),
            ("..", "HTTP"),
        ]
        .into_iter()
        .map(|(name, vehicle)| {
            let status: RuleProviderStatus = serde_json::from_value(serde_json::json!({
                "vehicleType": vehicle, "ruleCount": 17
            }))
            .unwrap();
            (name.to_owned(), status)
        })
        .collect::<BTreeMap<_, _>>();
        Snapshot {
            engine: EngineStatus::Running { mixed_port: 7890 },
            probe_epoch: epoch,
            rule_providers: Some(Arc::new(statuses)),
            ..Default::default()
        }
    }

    #[test]
    fn scopes_single_rule_refresh_to_observed_http_or_file_and_preserves_last_good() {
        use RuleProviderRefreshOutcome::{Rejected, Updated};
        let mut state = seeded(7);
        for denied in ["missing", "inline", "old-core", ".", "..", ""] {
            assert!(!reserve(&mut state, 7, denied));
        }
        assert!(!reserve(&mut state, 6, "http/list"));
        state.applying_profile = Some("owned-replacement.yaml".into());
        assert!(!reserve(&mut state, 7, "http/list"));
        state.applying_profile = None;
        assert!(reserve(&mut state, 7, "http/list"));
        assert!(!reserve(&mut state, 7, "local"));
        assert!(!super::super::begin_rule_provider_read(&mut state, 7));
        let request = begin(&mut state, 7).unwrap();
        assert_eq!(request.name, "http/list");
        let recorded = state.rule_providers.clone().unwrap();
        assert!(finish(
            &mut state,
            request,
            Some(Err(ControllerError::Status(503)))
        ));
        assert!(matches!(
            state.rule_provider_refresh,
            RuleProviderRefresh::Finished(_, Rejected)
        ));
        assert!(Arc::ptr_eq(
            state.rule_providers.as_ref().unwrap(),
            &recorded
        ));
        assert!(!state.rule_provider_pending);

        assert!(reserve(&mut state, 7, "local"));
        let request = begin(&mut state, 7).unwrap();
        assert!(finish(&mut state, request, Some(Ok(()))));
        assert!(matches!(
            state.rule_provider_refresh,
            RuleProviderRefresh::Finished(_, Updated)
        ));
        assert!(state.rule_provider_pending);
        assert!(!reserve(&mut state, 7, "http/list"));
    }

    #[test]
    fn stale_and_uncertain_rule_mutations_never_authorize_reload_or_retarget() {
        let mut old = seeded(7);
        assert!(reserve(&mut old, 7, "local"));
        let previous = begin(&mut old, 7).unwrap();
        let mut state = seeded(8);
        assert!(reserve(&mut state, 8, "local"));
        let current = begin(&mut state, 8).unwrap();
        assert!(!finish(&mut state, previous, Some(Ok(()))));
        assert_eq!(
            state.rule_provider_refresh,
            RuleProviderRefresh::Running(current.clone())
        );
        state.rule_provider_refresh.cancel_queued();
        assert!(state.rule_provider_refresh.blocks_apply());
        assert!(finish(
            &mut state,
            current,
            Some(Err(ControllerError::Unreachable))
        ));
        assert!(state.rule_provider_refresh.blocks_apply());
        assert!(!reserve(&mut state, 8, "local"));
        assert!(super::super::begin_rule_provider_read(&mut state, 8));
        super::super::clear_rule_provider_state(&mut state);
        assert!(!state.rule_provider_refresh.blocks_apply());
    }
}
