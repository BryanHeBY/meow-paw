//! A confirmed close can act only on the lifetimes reviewed by the user.
use super::*;

pub const CLOSE_MATCHING_LIMIT: usize = 12;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Target {
    id: String,
    start: String,
}

impl Target {
    fn from_row(row: &Connection) -> Option<Self> {
        let start = row.start.as_ref().filter(|start| !start.is_empty())?;
        if !canonical_meow_id(&row.id) {
            return None;
        }
        Some(Self {
            id: row.id.clone(),
            start: start.clone(),
        })
    }

    fn is_same_live_row(&self, rows: &[Connection]) -> bool {
        // Even identical duplicate IDs in one response are ambiguous.
        let mut matches = rows.iter().filter(|row| row.id == self.id);
        matches
            .next()
            .is_some_and(|row| row.start.as_ref() == Some(&self.start))
            && matches.next().is_none()
    }
}

/// Packed as a single controller URL segment; accept only Meow's canonical
/// tracker identity, never an arbitrary label supplied in the active list.
fn canonical_meow_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    bytes.len() == 36
        && bytes[14] == b'4'
        && matches!(bytes[19], b'8' | b'9' | b'a' | b'b')
        && bytes.iter().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                *byte == b'-'
            } else {
                matches!(byte, b'0'..=b'9' | b'a'..=b'f')
            }
        })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloseMatching {
    epoch: u64,
    profile: PathBuf,
    review_serial: u64,
    targets: Vec<Target>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseMatchingProgress {
    Running,
    Finished(CloseMatchingReport),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CloseMatchingReport {
    pub accepted: usize,
    pub gone: usize,
    pub failed: usize,
    pub unattempted: usize,
}

impl Snapshot {
    pub fn review_matching_connections<'a>(
        &self,
        rows: impl Iterator<Item = &'a Connection>,
    ) -> Option<CloseMatching> {
        if !self.can_close_active_connection(self.probe_epoch)
            || self.close_matching == Some(CloseMatchingProgress::Running)
        {
            return None;
        }
        let sample = self.connections.as_ref()?;
        // Do not silently truncate or skip ambiguous rows in a confirmation.
        let targets = rows
            .take(CLOSE_MATCHING_LIMIT + 1)
            .map(Target::from_row)
            .collect::<Option<Vec<_>>>()?;
        if targets.is_empty() || targets.len() > CLOSE_MATCHING_LIMIT {
            return None;
        }
        let mut unique = BTreeSet::new();
        if !targets
            .iter()
            .all(|target| unique.insert(&target.id) && target.is_same_live_row(sample))
        {
            return None;
        }
        Some(CloseMatching {
            epoch: self.probe_epoch,
            profile: self.profile.clone()?,
            review_serial: self.close_matching_serial,
            targets,
        })
    }

    pub fn can_confirm_matching_connections(&self, review: &CloseMatching) -> bool {
        review.is_current(self)
            && self.close_matching_serial == review.review_serial
            && self.close_matching != Some(CloseMatchingProgress::Running)
    }
}

impl CloseMatching {
    fn is_current(&self, snapshot: &Snapshot) -> bool {
        snapshot.can_close_active_connection(self.epoch)
            && snapshot.profile.as_ref() == Some(&self.profile)
            && snapshot.connections.is_some()
    }

    fn running_serial(&self) -> Option<u64> {
        self.review_serial.checked_add(1)
    }
}

impl Desktop {
    pub fn close_matching_connections(&self, review: CloseMatching) -> io::Result<()> {
        let mut s = self.snapshot.lock().expect("snapshot poisoned");
        if self.stop.load(Ordering::Acquire)
            || self.quit.load(Ordering::Acquire)
            || !s.can_confirm_matching_connections(&review)
        {
            return Err(Error::new(ErrorKind::WouldBlock, STALE_CONNECTION_CLOSE));
        }
        let serial = review
            .running_serial()
            .expect("close matching serial exhausted");
        // The worker validates under this same lock. A failed enqueue cannot
        // consume a consent or leave a pending batch.
        self.send(Command::CloseMatching(review))?;
        s.close_matching_serial = serial;
        s.close_matching = Some(CloseMatchingProgress::Running);
        s.revision = s.revision.wrapping_add(1);
        Ok(())
    }
}

pub(super) fn expire(snapshot: &mut Snapshot) {
    snapshot.close_matching_serial = snapshot
        .close_matching_serial
        .checked_add(1)
        .expect("close matching serial exhausted");
    snapshot.close_matching = None;
}

pub(super) fn execute(
    snapshot: &Mutex<Snapshot>,
    generation: u64,
    review: &CloseMatching,
    cancelled: impl Fn() -> bool,
    mut fresh: impl FnMut() -> Result<Vec<Connection>, ControllerError>,
    mut close: impl FnMut(&str) -> Result<(), ControllerError>,
) {
    let serial = review
        .running_serial()
        .expect("close matching serial exhausted");
    let running = |s: &Snapshot| {
        s.close_matching_serial == serial
            && s.close_matching == Some(CloseMatchingProgress::Running)
    };
    let admitted = || {
        let s = snapshot.lock().expect("snapshot poisoned");
        !cancelled() && generation == review.epoch && running(&s) && review.is_current(&s)
    };
    let mut report = CloseMatchingReport {
        unattempted: review.targets.len(),
        ..Default::default()
    };
    for target in &review.targets {
        if !admitted() {
            break;
        }
        // The UI sample can be old while this worker waits for the local API.
        // Meow's per-ID GET can include closed history; the existing list GET
        // is its authoritative active set. It can shrink but never enlarge this batch.
        let rows = fresh();
        if !admitted() {
            break;
        }
        let rows = match rows {
            Ok(rows) => rows,
            Err(_) => break, // Can't establish active ownership: fail closed.
        };
        if !target.is_same_live_row(&rows) {
            report.gone += 1;
            report.unattempted -= 1;
            continue;
        }
        // The existing DELETE is per UUID. A 204 acknowledges the request,
        // not that the connection was still running when Core acted on it.
        let response = close(&target.id);
        report.unattempted -= 1;
        match response {
            Ok(()) => report.accepted += 1,
            Err(_) => report.failed += 1,
        }
        // Recheck the reservation after the write, before admitting any
        // further reads or writes. Stop/apply can reserve while HTTP waits.
        if !admitted() || matches!(response, Err(ControllerError::Unreachable)) {
            break;
        }
    }
    let mut s = snapshot.lock().expect("snapshot poisoned");
    if running(&s) {
        s.close_matching = Some(CloseMatchingProgress::Finished(report));
        s.revision = s.revision.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tracking_id(alias: &str) -> String {
        let suffix = alias.bytes().fold(0_u64, |n, byte| {
            n.wrapping_mul(31).wrapping_add(u64::from(byte))
        }) & 0xffff_ffff_ffff;
        format!("00000000-0000-4000-8000-{suffix:012x}")
    }

    fn row(id: &str, start: &str) -> Connection {
        Connection {
            id: tracking_id(id),
            start: Some(start.into()),
            ..Default::default()
        }
    }

    fn setup(rows: &[Connection], capacity: usize) -> (Desktop, Receiver<Command>) {
        let (command, rx) = mpsc::sync_channel(capacity);
        (
            Desktop {
                command,
                snapshot: Arc::new(Mutex::new(Snapshot {
                    engine: EngineStatus::Running { mixed_port: 7890 },
                    profile: Some("synthetic.yaml".into()),
                    probe_epoch: 3,
                    connections: Some(Arc::new(rows.to_vec())),
                    ..Snapshot::default()
                })),
                stop: Arc::new(AtomicBool::new(false)),
                quit: Arc::new(AtomicBool::new(false)),
                next_mixed_port: Arc::new(AtomicU16::new(7890)),
                probe_timeout_ms: Arc::new(AtomicU32::new(2_000)),
                enhance: Arc::default(),
                worker: None,
            },
            rx,
        )
    }

    fn take_queued(rx: &Receiver<Command>) -> CloseMatching {
        match rx.try_recv().unwrap() {
            Command::CloseMatching(batch) => batch,
            _ => panic!("expected only explicit reviewed batch"),
        }
    }

    fn receipt(desktop: &Desktop, rows: &[Connection]) -> CloseMatching {
        desktop
            .snapshot()
            .review_matching_connections(rows.iter())
            .unwrap()
    }

    #[test]
    fn noncanonical_controller_identity_cannot_enter_the_batch() {
        let valid = row("valid", "synthetic-start");
        assert!(canonical_meow_id(&valid.id));
        for invalid_id in [
            "",
            "not-a-connection-id",
            "00000000-0000-5000-8000-000000000001",
        ] {
            let malformed = Connection {
                id: invalid_id.to_owned(),
                ..valid.clone()
            };
            let (desktop, rx) = setup(std::slice::from_ref(&malformed), 1);
            assert!(
                desktop
                    .snapshot()
                    .review_matching_connections([&malformed].into_iter())
                    .is_none()
            );
            assert!(rx.try_recv().is_err());
        }
        let before: Connection = serde_json::from_str(r#"{"id":"older"}"#).unwrap();
        let malformed: Connection = serde_json::from_str(r#"{"id":"older","start":8}"#).unwrap();
        assert!(before.start.is_none() && malformed.start.is_none());
    }

    #[test]
    fn bounded_review_requires_unique_live_lifetime_and_never_truncates() {
        let rows: Vec<_> = (0..=CLOSE_MATCHING_LIMIT)
            .map(|i| row(&i.to_string(), "start"))
            .collect();
        let (desktop, _) = setup(&rows, 1);
        let snap = desktop.snapshot();
        assert!(snap.review_matching_connections(rows.iter()).is_none());
        assert!(
            snap.review_matching_connections(rows.iter().skip(1))
                .is_some()
        );
        assert!(
            snap.review_matching_connections([&rows[0], &rows[0]].into_iter())
                .is_none()
        );
        assert!(
            snap.review_matching_connections([&row("0", "different")].into_iter())
                .is_none()
        );
        for start in [None, Some(String::new())] {
            let mut missing = rows[0].clone();
            missing.start = start;
            assert!(
                snap.review_matching_connections([&missing].into_iter())
                    .is_none()
            );
        }
        let (desktop, _) = setup(&[row("same", "a"), row("same", "a")], 1);
        assert!(
            desktop
                .snapshot()
                .review_matching_connections([&row("same", "a")].into_iter())
                .is_none()
        );
    }

    #[test]
    fn close_matching_is_exactly_the_review_and_reports_partial_work() {
        let rows = [
            row("closed", "a"),
            row("reused", "b"),
            row("failure", "c"),
            row("hidden", "h"),
        ];
        let (desktop, rx) = setup(&rows, 2);
        let approved = receipt(&desktop, &rows[..3]);
        desktop
            .close_matching_connections(approved.clone())
            .unwrap();
        assert!(
            desktop
                .close_matching_connections(approved.clone())
                .is_err()
        );
        let candidate = take_queued(&rx);
        assert_eq!(candidate, approved);

        let mut writes = Vec::new();
        execute(
            &desktop.snapshot,
            3,
            &candidate,
            || false,
            || {
                Ok(vec![
                    rows[0].clone(),
                    row("reused", "other"),
                    rows[2].clone(),
                    rows[3].clone(),
                    row("late", "new"),
                ])
            },
            |id| {
                writes.push(id.to_owned());
                if id == tracking_id("failure") {
                    Err(ControllerError::Status(500))
                } else {
                    Ok(())
                }
            },
        );
        assert_eq!(writes, [tracking_id("closed"), tracking_id("failure")]);
        assert_eq!(
            desktop.snapshot().close_matching,
            Some(CloseMatchingProgress::Finished(CloseMatchingReport {
                accepted: 1,
                gone: 1,
                failed: 1,
                unattempted: 0,
            })),
        );
        assert!(desktop.close_matching_connections(approved).is_err());
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn confirmation_refuses_old_profile_pending_apply_replayed_stop_and_epoch() {
        let rows = [row("a", "b")];
        let transitions: [fn(&mut Snapshot); 5] = [
            |s: &mut Snapshot| s.engine = EngineStatus::Stopping,
            |s: &mut Snapshot| s.probe_epoch += 1,
            |s: &mut Snapshot| s.profile = Some("changed.yaml".into()),
            |s: &mut Snapshot| {
                s.apply_reservation = Some(ApplyReservation {
                    id: 5,
                    generation: 3,
                })
            },
            |s: &mut Snapshot| s.connections = None,
        ];
        for change_state in transitions {
            let (desktop, rx) = setup(&rows, 1);
            let approved = receipt(&desktop, &rows);
            change(&desktop.snapshot, change_state);
            assert!(desktop.close_matching_connections(approved).is_err());
            assert!(rx.try_recv().is_err());
        }

        let (desktop, rx) = setup(&rows, 1);
        let approved = receipt(&desktop, &rows);
        desktop.stop();
        // A service restore failure could return to Running on the same
        // generation; consent captured before Stop must still be retired.
        desktop.stop.store(false, Ordering::Release);
        assert!(desktop.close_matching_connections(approved).is_err());
        assert!(rx.try_recv().is_err());

        let (desktop, _rx) = setup(&rows, 0);
        let approved = receipt(&desktop, &rows);
        assert!(
            desktop
                .close_matching_connections(approved.clone())
                .is_err()
        );
        assert!(
            desktop
                .snapshot()
                .can_confirm_matching_connections(&approved)
        );
        assert_eq!(desktop.snapshot().close_matching, None);
    }

    #[test]
    fn rechecks_fences_after_both_active_read_and_delete_awaits() {
        let rows = [row("one", "a"), row("two", "b")];
        let (desktop, rx) = setup(&rows, 1);
        desktop
            .close_matching_connections(receipt(&desktop, &rows))
            .unwrap();
        execute(
            &desktop.snapshot,
            3,
            &take_queued(&rx),
            || false,
            || {
                change(&desktop.snapshot, |s| {
                    s.apply_reservation = Some(ApplyReservation {
                        id: 5,
                        generation: 3,
                    });
                });
                Ok(rows.to_vec())
            },
            |_| panic!("apply reserved while GET waits"),
        );
        assert_eq!(
            desktop.snapshot().close_matching,
            Some(CloseMatchingProgress::Finished(CloseMatchingReport {
                unattempted: 2,
                ..Default::default()
            }))
        );

        let (desktop, rx) = setup(&rows, 1);
        desktop
            .close_matching_connections(receipt(&desktop, &rows))
            .unwrap();
        let mut writes = Vec::new();
        execute(
            &desktop.snapshot,
            3,
            &take_queued(&rx),
            || desktop.quit.load(Ordering::Acquire),
            || Ok(rows.to_vec()),
            |id| {
                writes.push(id.to_owned());
                desktop.quit.store(true, Ordering::Release);
                Ok(())
            },
        );
        assert_eq!(writes, [tracking_id("one")]);
        assert_eq!(
            desktop.snapshot().close_matching,
            Some(CloseMatchingProgress::Finished(CloseMatchingReport {
                accepted: 1,
                unattempted: 1,
                ..Default::default()
            }))
        );

        let (desktop, rx) = setup(&rows, 1);
        desktop
            .close_matching_connections(receipt(&desktop, &rows))
            .unwrap();
        execute(
            &desktop.snapshot,
            4,
            &take_queued(&rx),
            || false,
            || panic!("old session must not read its successor"),
            |_| panic!("old session must not close its successor"),
        );
        assert_eq!(
            desktop.snapshot().close_matching,
            Some(CloseMatchingProgress::Finished(CloseMatchingReport {
                unattempted: 2,
                ..Default::default()
            }))
        );
    }
}
