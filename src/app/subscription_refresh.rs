//! Manual profile refreshes may reload only the same confirmed running profile.

use super::{
    ApplyReservation, Command, Desktop, EngineStatus, Snapshot, clear_connection_history,
    clear_rule_provider_state, finish_apply, release_apply, set_confirmed_mode,
};
use crate::{
    engine::{controller::RoutingMode, session::ApplyError},
    profile::Profile,
    subscription_store::RefreshedSubscription,
};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, Weak,
        atomic::Ordering,
        mpsc::{self, Receiver, Sender, TryRecvError},
    },
};

/// A confirmed running source observed before downloading a manual refresh.
pub struct SubscriptionRefreshTarget {
    owner: Weak<Mutex<Snapshot>>,
    path: PathBuf,
    epoch: u64,
    last_apply_id: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SubscriptionRefreshOutcome {
    Applied,
    /// No reload was issued, or Meow definitively rejected it.
    NotApplied,
    /// Meow did not confirm the disposition of an issued reload.
    Unconfirmed,
}

pub struct PendingSubscriptionRefresh(Receiver<SubscriptionRefreshOutcome>);

impl PendingSubscriptionRefresh {
    pub fn try_outcome(&self) -> Option<SubscriptionRefreshOutcome> {
        match self.0.try_recv() {
            Ok(outcome) => Some(outcome),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(SubscriptionRefreshOutcome::Unconfirmed),
        }
    }
}

pub(super) struct Request {
    target: SubscriptionRefreshTarget,
    saved: RefreshedSubscription,
    reservation: ApplyReservation,
    reply: Sender<SubscriptionRefreshOutcome>,
}

impl Request {
    pub(super) fn skip(self) {
        let _ = self.reply.send(SubscriptionRefreshOutcome::NotApplied);
    }
}

impl Desktop {
    pub fn subscription_refresh_target(&self, path: &Path) -> Option<SubscriptionRefreshTarget> {
        let s = self.snapshot.lock().expect("snapshot poisoned");
        let target = SubscriptionRefreshTarget {
            owner: Arc::downgrade(&self.snapshot),
            path: path.to_path_buf(),
            epoch: s.probe_epoch,
            last_apply_id: s.next_apply_id,
        };
        // Record its running identity even if a transition is busy. In that
        // case the caller must still be told the update was saved but not applied.
        (owns_profile(&s, &target) && !self.refresh_cancelled()).then_some(target)
    }

    pub fn apply_refreshed_subscription(
        &self,
        target: SubscriptionRefreshTarget,
        saved: RefreshedSubscription,
    ) -> Option<PendingSubscriptionRefresh> {
        if !target.owner.ptr_eq(&Arc::downgrade(&self.snapshot)) || target.path != saved.path() {
            return None;
        }
        let mut s = self.snapshot.lock().expect("snapshot poisoned");
        if !owns_profile(&s, &target)
            || s.next_apply_id != target.last_apply_id
            || s.apply_pending()
            || blocked(&s)
            || self.refresh_cancelled()
        {
            return None;
        }
        let reservation = ApplyReservation {
            id: s.next_apply_id.wrapping_add(1),
            generation: target.epoch,
        };
        let (reply, result) = mpsc::channel();
        self.send(Command::ApplyRefreshedSubscription(Request {
            target,
            saved,
            reservation,
            reply,
        }))
        .ok()?;
        // The worker must take this same lock to admit the queued request.
        s.next_apply_id = reservation.id;
        s.apply_reservation = Some(reservation);
        s.revision = s.revision.wrapping_add(1);
        Some(PendingSubscriptionRefresh(result))
    }

    fn refresh_cancelled(&self) -> bool {
        self.stop.load(Ordering::Acquire) || self.quit.load(Ordering::Acquire)
    }
}

fn owns_profile(s: &Snapshot, target: &SubscriptionRefreshTarget) -> bool {
    s.probe_epoch == target.epoch
        && s.profile.as_deref() == Some(target.path.as_path())
        && matches!(s.engine, EngineStatus::Running { .. })
}

fn blocked(s: &Snapshot) -> bool {
    s.provider_refresh_uncertain || s.rule_provider_refresh.blocks_apply()
}

pub(super) fn execute(
    request: Request,
    snapshot: &Mutex<Snapshot>,
    generation: &mut u64,
    session_ready: bool,
    cancelled: impl Fn() -> bool,
    reload: impl FnOnce(&Profile) -> Result<Option<RoutingMode>, ApplyError>,
) -> bool {
    let admit = |s: &Snapshot| {
        session_ready
            && !cancelled()
            && *generation == request.target.epoch
            && owns_profile(s, &request.target)
            && s.apply_reservation == Some(request.reservation)
            && !blocked(s)
    };
    let skip = |s: &mut Snapshot| {
        if s.apply_reservation == Some(request.reservation) {
            release_apply(s, request.reservation);
            s.revision = s.revision.wrapping_add(1);
        }
        let _ = request.reply.send(SubscriptionRefreshOutcome::NotApplied);
    };

    {
        let mut s = snapshot.lock().expect("snapshot poisoned");
        if !admit(&s) {
            skip(&mut s);
            return false;
        }
    }
    // Read the exact committed revision on the owner thread. Do not hold the
    // snapshot or store lock while parsing or calling the controller.
    let profile = request.saved.load_current();
    {
        let mut s = snapshot.lock().expect("snapshot poisoned");
        if !admit(&s) || profile.is_err() {
            skip(&mut s);
            return false;
        }
        s.applying_profile = Some(request.target.path.clone());
        s.revision = s.revision.wrapping_add(1);
    }
    let profile = profile.expect("admitted refresh has a valid saved profile");
    let result = reload(&profile);
    let mut s = snapshot.lock().expect("snapshot poisoned");
    let outcome = match result {
        Ok(mode) => {
            s.diagnostics = profile.diagnostics();
            finish_apply(
                &mut s,
                request.reservation,
                request.target.path,
                mode,
                Ok(()),
            );
            SubscriptionRefreshOutcome::Applied
        }
        Err(error) => {
            s.applying_profile = None;
            release_apply(&mut s, request.reservation);
            if error.rejected() {
                SubscriptionRefreshOutcome::NotApplied
            } else {
                s.profile = None;
                set_confirmed_mode(&mut s, None);
                s.rules = None;
                s.inventory_stale = true;
                SubscriptionRefreshOutcome::Unconfirmed
            }
        }
    };
    // A save or definitive rejection cannot retire other work. A successful
    // reload (or one with unconfirmed disposition) does change its authority.
    let generation_changed = outcome != SubscriptionRefreshOutcome::NotApplied;
    if generation_changed {
        *generation = generation.wrapping_add(1);
        s.probe_epoch = *generation;
        s.probes = Default::default();
        s.group_probe = None;
        s.unlock.reset();
        s.refreshing_provider = None;
        s.provider_error = None;
        s.provider_batch = None;
        clear_rule_provider_state(&mut s);
        s.connections = None;
        clear_connection_history(&mut s);
    }
    s.revision = s.revision.wrapping_add(1);
    let _ = request.reply.send(outcome);
    generation_changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        engine::controller::ControllerError,
        subscription::Download,
        subscription_store::{SubscriptionId, SubscriptionStore},
    };
    use std::sync::atomic::{AtomicBool, AtomicU16};

    fn desktop(path: PathBuf) -> (Desktop, Receiver<Command>) {
        let (command, receiver) = mpsc::sync_channel(8);
        let desktop = Desktop {
            command,
            snapshot: Arc::new(Mutex::new(Snapshot {
                profile: Some(path),
                engine: EngineStatus::Running { mixed_port: 17890 },
                action_error: Some("unrelated notice".into()),
                mode: Some(RoutingMode::Direct),
                probe_epoch: 7,
                ..Default::default()
            })),
            stop: Arc::new(AtomicBool::new(false)),
            quit: Arc::new(AtomicBool::new(false)),
            next_mixed_port: Arc::new(AtomicU16::new(0)),
            probe_timeout_ms: Arc::new(std::sync::atomic::AtomicU32::new(2_000)),
            enhance: Arc::default(),
            worker: None,
        };
        (desktop, receiver)
    }

    fn download(name: &str) -> Download {
        Download {
            yaml: format!(
                "mode: direct\nproxies: [{{name: {name}, type: direct}}]\nrules: ['MATCH,DIRECT']\n"
            ),
            suggested_interval_minutes: None,
            user_info: None,
            suggested_name: None,
            web_page_url: None,
        }
    }

    fn record(path: &Path) -> (SubscriptionStore, SubscriptionId) {
        let mut store = SubscriptionStore::new(path.to_owned());
        let id = store
            .import(
                "https://example.test/sub",
                download("Old"),
                Default::default(),
            )
            .unwrap();
        (store, id)
    }

    fn save(store: &mut SubscriptionStore, id: SubscriptionId) -> RefreshedSubscription {
        let prior = store.read(id).unwrap();
        store.commit_refresh(id, &prior, download("New")).unwrap()
    }

    fn queued(receiver: &Receiver<Command>) -> Request {
        let Command::ApplyRefreshedSubscription(request) = receiver.try_recv().unwrap() else {
            panic!("expected manual refresh command");
        };
        request
    }

    #[test]
    fn inactive_at_click_stays_disk_only_even_if_activated_before_download_ends() {
        let dir = tempfile::tempdir().unwrap();
        let (mut store, id) = record(dir.path());
        let path = store.record_path(id);
        let (desktop, receiver) = desktop("some-other-profile.yaml".into());
        let target = desktop.subscription_refresh_target(&path);
        assert!(target.is_none());
        desktop.snapshot.lock().unwrap().profile = Some(path);
        let saved = save(&mut store, id);
        assert!(
            target
                .and_then(|target| desktop.apply_refreshed_subscription(target, saved))
                .is_none()
        );
        assert!(matches!(receiver.try_recv(), Err(TryRecvError::Empty)));
        assert!(store.read(id).unwrap().yaml().contains("New"));
        assert_eq!(desktop.snapshot().probe_epoch, 7);
    }

    #[test]
    fn a_refresh_cannot_override_an_explicit_apply_or_a_replaced_owner() {
        let dir = tempfile::tempdir().unwrap();
        let (mut store, id) = record(dir.path());
        let path = store.record_path(id);
        let (owner, receiver) = desktop(path.clone());
        let (replacement, other_queue) = desktop(path.clone());
        let ticket = owner.subscription_refresh_target(&path).unwrap();
        assert!(
            replacement
                .apply_refreshed_subscription(ticket, save(&mut store, id))
                .is_none()
        );
        assert!(matches!(other_queue.try_recv(), Err(TryRecvError::Empty)));

        let ticket = owner.subscription_refresh_target(&path).unwrap();
        owner.apply_profile("next.yaml".into()).unwrap();
        let reservation = owner.snapshot().apply_reservation;
        assert!(
            owner
                .apply_refreshed_subscription(ticket, save(&mut store, id))
                .is_none()
        );
        assert!(matches!(receiver.try_recv(), Ok(Command::ApplyProfile(..))));
        assert!(matches!(receiver.try_recv(), Err(TryRecvError::Empty)));
        assert_eq!(owner.snapshot().apply_reservation, reservation);
        assert_eq!(
            owner.snapshot().action_error.as_deref(),
            Some("unrelated notice")
        );
    }

    #[test]
    fn queued_refresh_cannot_cross_generation_or_apply_another_saved_revision() {
        for changed_runtime in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            let (mut store, id) = record(dir.path());
            let path = store.record_path(id);
            let (desktop, receiver) = desktop(path.clone());
            let target = desktop.subscription_refresh_target(&path).unwrap();
            let pending = desktop
                .apply_refreshed_subscription(target, save(&mut store, id))
                .unwrap();
            let mut generation = 7;
            if changed_runtime {
                generation += 1;
                desktop.snapshot.lock().unwrap().probe_epoch = generation;
            } else {
                store.refresh(id, download("Different")).unwrap();
            }
            assert!(!execute(
                queued(&receiver),
                &desktop.snapshot,
                &mut generation,
                true,
                || false,
                |_| panic!("stale refresh reached the reload"),
            ));
            assert_eq!(
                pending.try_outcome(),
                Some(SubscriptionRefreshOutcome::NotApplied)
            );
            assert!(!desktop.snapshot().apply_pending());
            assert_eq!(desktop.snapshot().profile, Some(path));
            assert_eq!(
                desktop.snapshot().action_error.as_deref(),
                Some("unrelated notice")
            );
        }
    }

    #[test]
    fn definite_rejection_keeps_old_state_but_an_unknown_reply_does_not_confirm_it() {
        for (fault, expected, new_epoch) in [
            (
                ControllerError::Status(400),
                SubscriptionRefreshOutcome::NotApplied,
                7,
            ),
            (
                ControllerError::Unreachable,
                SubscriptionRefreshOutcome::Unconfirmed,
                8,
            ),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let (mut store, id) = record(dir.path());
            let path = store.record_path(id);
            let (desktop, receiver) = desktop(path.clone());
            let target = desktop.subscription_refresh_target(&path).unwrap();
            let pending = desktop
                .apply_refreshed_subscription(target, save(&mut store, id))
                .unwrap();
            let mut generation = 7;
            execute(
                queued(&receiver),
                &desktop.snapshot,
                &mut generation,
                true,
                || false,
                |_| Err(ApplyError::Reload(fault)),
            );
            let snapshot = desktop.snapshot();
            assert_eq!(pending.try_outcome(), Some(expected));
            assert_eq!(generation, new_epoch);
            assert_eq!(snapshot.probe_epoch, new_epoch);
            assert!(!snapshot.apply_pending());
            assert_eq!(snapshot.action_error.as_deref(), Some("unrelated notice"));
            assert!(store.read(id).unwrap().yaml().contains("New"));
            if expected == SubscriptionRefreshOutcome::NotApplied {
                assert_eq!(snapshot.mode, Some(RoutingMode::Direct));
                assert_eq!(snapshot.profile, Some(path));
            } else {
                assert_eq!(snapshot.mode, None);
                assert!(snapshot.profile.is_none());
            }
        }
    }
}
