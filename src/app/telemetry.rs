//! Read-only polling must not delay the controller owner or its Stop path.

use super::{ConnectionRate, Snapshot, TrafficRate, retain_inventory};
use crate::engine::controller::{Connection, Controller, Inventory, MemoryUsage, Traffic};
use std::{
    io,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Default)]
pub(super) struct Telemetry {
    activity: Poller<Sample>,
    memory: Poller<MemorySample>,
}

impl Telemetry {
    pub(super) fn invalidate(&mut self) {
        self.activity.invalidate();
        self.memory.invalidate();
    }

    pub(super) fn expedite(&mut self) {
        self.activity.next = None;
    }

    pub(super) fn poll(
        &mut self,
        controller: &Controller,
        generation: u64,
        snapshot: &Mutex<Snapshot>,
        cancelled: impl Fn() -> bool,
    ) {
        self.activity
            .poll(controller, generation, snapshot, &cancelled);
        self.memory
            .poll(controller, generation, snapshot, &cancelled);
    }
}

impl Drop for Telemetry {
    fn drop(&mut self) {
        // Dropping the request channels retires both readers after their bounded
        // HTTP operations. Joining here would reintroduce Quit latency.
        self.invalidate();
    }
}

trait Reading: Sized + Send + 'static {
    const NAME: &'static str;
    const INTERVAL: Duration;
    fn read(controller: &Controller, invalidated: &AtomicBool) -> Option<Self>;
    fn publish(self, snapshot: &mut Snapshot);
}

struct Poller<T> {
    reader: Option<Reader<T>>,
    next: Option<Instant>,
}

impl<T> Default for Poller<T> {
    fn default() -> Self {
        Self {
            reader: None,
            next: None,
        }
    }
}

impl<T: Reading> Poller<T> {
    /// The next read must observe a new owner or a controller mutation.
    /// Discard any older receipt, even if the socket cannot cancel mid-read.
    fn invalidate(&mut self) {
        self.next = None;
        if let Some(pending) = self
            .reader
            .as_ref()
            .and_then(|reader| reader.pending.as_ref())
        {
            pending.invalidated.store(true, Ordering::Release);
        }
    }

    fn poll(
        &mut self,
        controller: &Controller,
        generation: u64,
        snapshot: &Mutex<Snapshot>,
        cancelled: impl Fn() -> bool,
    ) {
        if self.reader.is_none() && self.is_due() {
            self.reader = Reader::start().ok();
            if self.reader.is_none() {
                self.defer();
            }
        }
        let Some(reader) = self.reader.as_mut() else {
            return;
        };
        match reader.completed.try_recv() {
            Ok(sample) => {
                let pending = reader.pending.take().expect("one requested telemetry read");
                // Apply admission and cancellation share the owner snapshot
                // lock. Never publish a pre-apply or retired controller read.
                let mut state = snapshot.lock().expect("snapshot poisoned");
                if let Some(sample) = sample
                    && pending.generation == generation
                    && !pending.invalidated.load(Ordering::Acquire)
                    && !cancelled()
                    && !state.apply_pending()
                {
                    if self.next.is_some() {
                        self.next = Some(Instant::now() + T::INTERVAL);
                    }
                    sample.publish(&mut state);
                } else {
                    self.next = None;
                }
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.reader = None;
                self.defer();
                return;
            }
        }
        let due = self.next.is_none_or(|next| Instant::now() >= next);
        if reader.pending.is_none() && due && !cancelled() {
            if reader.dispatch(controller, generation) {
                // None is reserved for a new expedite during this read.
                self.next = Some(Instant::now());
            } else {
                self.reader = None;
                self.defer();
            }
        }
    }

    fn is_due(&self) -> bool {
        self.next.is_none_or(|next| Instant::now() >= next)
    }

    fn defer(&mut self) {
        self.next = Some(Instant::now() + T::INTERVAL);
    }
}

struct Reader<T> {
    request: SyncSender<ReadJob>,
    completed: Receiver<Option<T>>,
    pending: Option<Pending>,
}

struct ReadJob {
    controller: Controller,
    invalidated: Arc<AtomicBool>,
}

struct Pending {
    generation: u64,
    invalidated: Arc<AtomicBool>,
}

impl<T: Reading> Reader<T> {
    fn start() -> io::Result<Self> {
        let (request, work) = mpsc::sync_channel::<ReadJob>(1);
        let (done, completed) = mpsc::sync_channel(1);
        thread::Builder::new().name(T::NAME.into()).spawn(move || {
            for job in work {
                let sample = T::read(&job.controller, &job.invalidated);
                if done.send(sample).is_err() {
                    break;
                }
            }
        })?;
        Ok(Self {
            request,
            completed,
            pending: None,
        })
    }

    fn dispatch(&mut self, controller: &Controller, generation: u64) -> bool {
        let invalidated = Arc::new(AtomicBool::new(false));
        if self
            .request
            .try_send(ReadJob {
                controller: controller.clone(),
                invalidated: invalidated.clone(),
            })
            .is_err()
        {
            return false;
        }
        self.pending = Some(Pending {
            generation,
            invalidated,
        });
        true
    }
}

struct Sample {
    at: Instant,
    connections_at: Instant,
    inventory: Option<Arc<Inventory>>,
    connections: Option<Arc<Vec<Connection>>>,
    traffic: Option<Traffic>,
}

impl Reading for Sample {
    const NAME: &'static str = "paw-telemetry";
    const INTERVAL: Duration = Duration::from_millis(250);

    fn read(controller: &Controller, invalidated: &AtomicBool) -> Option<Self> {
        Self::read_with(
            invalidated,
            || controller.inventory().ok().map(Arc::new),
            || controller.connections().ok().map(Arc::new),
            || controller.traffic().ok(),
        )
    }

    fn publish(self, snapshot: &mut Snapshot) {
        let Self {
            at,
            connections_at,
            inventory,
            connections,
            traffic,
        } = self;
        if inventory.is_some() || connections.is_some() || traffic.is_some() {
            snapshot.last_update = snapshot.last_update.max(Some(at));
        } else if snapshot.memory.is_none() {
            snapshot.last_update = None;
        }
        snapshot.traffic_history.record(
            at,
            traffic.as_ref().map(|t| TrafficRate {
                up: t.up,
                down: t.down,
            }),
        );
        // Keep the last good inventory on a transient controller failure.
        retain_inventory(snapshot, inventory);
        snapshot.connection_history.record(connections.as_ref());
        let directional_rates = match (
            snapshot.connection_sample_at,
            snapshot.connections.as_deref(),
            connections.as_deref(),
        ) {
            (Some(previous_at), Some(previous), Some(current)) => connection_direction_rates(
                previous,
                current,
                connections_at.saturating_duration_since(previous_at),
            ),
            _ => Vec::new(),
        };
        snapshot.connection_rates = Arc::new(
            directional_rates
                .iter()
                .map(|rate| rate.map(ConnectionRate::total))
                .collect(),
        );
        snapshot.connection_direction_rates = Arc::new(directional_rates);
        snapshot.connection_sample_at = connections.as_ref().map(|_| connections_at);
        snapshot.connections = connections;
        snapshot.traffic = traffic;
        snapshot.revision = snapshot.revision.wrapping_add(1);
    }
}

impl Sample {
    fn read_with(
        invalidated: &AtomicBool,
        inventory: impl FnOnce() -> Option<Arc<Inventory>>,
        connections: impl FnOnce() -> Option<Arc<Vec<Connection>>>,
        traffic: impl FnOnce() -> Option<Traffic>,
    ) -> Option<Self> {
        let valid = || !invalidated.load(Ordering::Acquire);
        if !valid() {
            return None;
        }
        let inventory = inventory();
        if !valid() {
            return None;
        }
        let connections = connections();
        let connections_at = Instant::now();
        if !valid() {
            return None;
        }
        let traffic = traffic();
        valid().then(|| Self {
            at: Instant::now(),
            connections_at,
            inventory,
            connections,
            traffic,
        })
    }
}

struct MemorySample(Option<MemoryUsage>);

impl Reading for MemorySample {
    const NAME: &'static str = "paw-memory";
    const INTERVAL: Duration = Duration::from_secs(1);

    fn read(controller: &Controller, invalidated: &AtomicBool) -> Option<Self> {
        (!invalidated.load(Ordering::Acquire)).then(|| Self(controller.memory().ok()))
    }

    fn publish(self, snapshot: &mut Snapshot) {
        snapshot.memory = self.0;
        if snapshot.memory.is_some() {
            snapshot.last_update = Some(Instant::now());
        }
        snapshot.revision = snapshot.revision.wrapping_add(1);
    }
}

fn connection_direction_rates(
    previous: &[Connection],
    current: &[Connection],
    elapsed: Duration,
) -> Vec<Option<ConnectionRate>> {
    use std::collections::HashMap;

    let elapsed_nanos = elapsed.as_nanos();
    if elapsed_nanos == 0 {
        return Vec::new();
    }
    // IDs are UUIDs in Meow. A different or unknown start is not sufficient
    // continuity to turn the current cumulative counter into a live rate.
    let mut prior = HashMap::with_capacity(previous.len());
    for row in previous {
        if let Some(start) = row.start.as_deref() {
            prior
                .entry((row.id.as_str(), start))
                .and_modify(|entry| *entry = None)
                .or_insert(Some(row));
        }
    }
    current
        .iter()
        .map(|row| {
            let old = prior
                .get(&(row.id.as_str(), row.start.as_deref()?))
                .copied()
                .flatten()?;
            let upload_delta = u128::from(row.upload?.checked_sub(old.upload?)?);
            let download_delta = u128::from(row.download?.checked_sub(old.download?)?);
            let upload =
                u64::try_from(upload_delta * 1_000_000_000 / elapsed_nanos).unwrap_or(u64::MAX);
            let download =
                u64::try_from(download_delta * 1_000_000_000 / elapsed_nanos).unwrap_or(u64::MAX);
            Some(ConnectionRate { upload, download })
        })
        .collect()
}

#[cfg(test)]
fn connection_rates(
    previous: &[Connection],
    current: &[Connection],
    elapsed: Duration,
) -> Vec<Option<u64>> {
    connection_direction_rates(previous, current, elapsed)
        .into_iter()
        .map(|rate| rate.map(ConnectionRate::total))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{ApplyReservation, EngineStatus, finish_apply};
    use crate::engine::controller::{Proxy, RoutingMode};
    use std::path::PathBuf;

    fn fake_poller<T>() -> (Poller<T>, Receiver<ReadJob>, SyncSender<Option<T>>) {
        let (request, work) = mpsc::sync_channel(1);
        let (done, completed) = mpsc::sync_channel(1);
        let poller = Poller {
            reader: Some(Reader {
                request,
                completed,
                pending: None,
            }),
            next: None,
        };
        (poller, work, done)
    }

    #[test]
    fn blocked_memory_does_not_hold_activity_or_publish_into_a_new_generation() {
        let (activity, activity_jobs, activity_done) = fake_poller::<Sample>();
        let (memory, memory_jobs, memory_done) = fake_poller::<MemorySample>();
        let mut telemetry = Telemetry { activity, memory };
        let state = Mutex::new(Snapshot {
            probe_epoch: 1,
            ..Default::default()
        });
        let controller = Controller::new("127.0.0.1:9".parse().unwrap(), "fixture".into()).unwrap();

        telemetry.poll(&controller, 1, &state, || false);
        let held = memory_jobs.try_recv().unwrap();
        for speed in [10, 20] {
            let activity = activity_jobs.try_recv().unwrap();
            let sample = Sample::read_with(
                &activity.invalidated,
                || None,
                || {
                    Some(Arc::new(vec![Connection {
                        id: speed.to_string(),
                        ..Default::default()
                    }]))
                },
                || {
                    Some(Traffic {
                        down: speed,
                        ..Default::default()
                    })
                },
            );
            activity_done.send(sample).unwrap();
            telemetry.expedite();
            telemetry.poll(&controller, 1, &state, || false);
            let state = state.lock().unwrap();
            assert_eq!(state.traffic.as_ref().unwrap().down, speed);
            assert_eq!(state.connections.as_ref().unwrap()[0].id, speed.to_string());
            assert!(state.memory.is_none());
            assert!(matches!(memory_jobs.try_recv(), Err(TryRecvError::Empty)));
        }

        telemetry.invalidate();
        state.lock().unwrap().probe_epoch = 2;
        assert!(held.invalidated.load(Ordering::Acquire));
        let send_memory = |inuse| {
            memory_done
                .send(Some(MemorySample(Some(MemoryUsage { inuse, oslimit: 0 }))))
                .unwrap()
        };
        send_memory(12);
        telemetry.poll(&controller, 2, &state, || false);
        assert!(state.lock().unwrap().memory.is_none());
        memory_jobs
            .try_recv()
            .expect("one fresh memory read after the old request finishes");
        send_memory(34);
        telemetry.poll(&controller, 2, &state, || false);
        assert_eq!(state.lock().unwrap().memory.unwrap().inuse, 34);
        assert!(matches!(memory_jobs.try_recv(), Err(TryRecvError::Empty)));
    }

    #[test]
    fn live_connection_rates_ignore_new_unattributed_reset_and_duplicate_receipts() {
        let row = |id: &str, start: Option<&str>, upload, download| Connection {
            id: id.into(),
            start: start.map(str::to_owned),
            upload,
            download,
            ..Default::default()
        };
        let previous = [
            row("valid", Some("a"), Some(20), Some(40)),
            row("new-start", Some("a"), Some(20), Some(40)),
            row("reset", Some("a"), Some(20), Some(40)),
            row("missing", None, Some(20), Some(40)),
            row("duplicate", Some("a"), Some(20), Some(40)),
            row("duplicate", Some("a"), Some(20), Some(40)),
            row("still", Some("a"), Some(20), Some(40)),
        ];
        let current = [
            row("valid", Some("a"), Some(30), Some(50)),
            row("new-start", Some("b"), Some(43), Some(52)),
            row("reset", Some("a"), Some(10), Some(50)),
            row("missing", None, Some(40), Some(50)),
            row("duplicate", Some("a"), Some(40), Some(50)),
            row("still", Some("a"), Some(20), Some(40)),
        ];
        assert_eq!(
            connection_rates(&previous, &current, Duration::from_millis(250)),
            [Some(80), None, None, None, None, Some(0)],
        );
        assert!(connection_rates(&previous, &current, Duration::ZERO).is_empty());
    }

    #[test]
    fn confirmed_subscription_apply_automatically_reads_and_publishes_groups() {
        let path = PathBuf::from("fixture-subscription");
        let mut snapshot = Snapshot {
            engine: EngineStatus::Running { mixed_port: 7890 },
            applying_profile: Some(path.clone()),
            probe_epoch: 8,
            ..Default::default()
        };
        let receipt = ApplyReservation {
            id: 1,
            generation: 7,
        };
        snapshot.apply_reservation = Some(receipt);
        let mut prior_inventory = Inventory::default();
        prior_inventory
            .groups
            .insert("old group".into(), Proxy::default());
        snapshot.inventory = Some(Arc::new(prior_inventory));
        finish_apply(
            &mut snapshot,
            receipt,
            path.clone(),
            Some(RoutingMode::Rule),
            Ok(()),
        );
        assert_eq!(snapshot.profile.as_ref(), Some(&path));
        assert!(!snapshot.apply_pending());
        assert!(snapshot.inventory.is_none());
        assert!(!snapshot.inventory_stale);
        let state = Mutex::new(snapshot);

        let (mut activity, work, done) = fake_poller::<Sample>();
        // This constructor opens no socket. The real dispatch and polling
        // logic is fed entirely by the in-process fake reader below.
        let endpoint = Controller::new("127.0.0.1:9".parse().unwrap(), "fixture".into()).unwrap();
        activity.poll(&endpoint, 8, &state, || false);
        let job = work
            .try_recv()
            .expect("confirmed apply must schedule a new sample");
        let mut inventory_reads = 0;
        let sample = Sample::read_with(
            &job.invalidated,
            || {
                inventory_reads += 1;
                let mut inventory = Inventory::default();
                inventory
                    .groups
                    .insert("new group".into(), Proxy::default());
                Some(Arc::new(inventory))
            },
            || None,
            || None,
        );
        assert_eq!(inventory_reads, 1);
        done.send(sample).unwrap();
        activity.poll(&endpoint, 8, &state, || false);
        let latest = state.lock().unwrap();
        let groups = &latest
            .inventory
            .as_ref()
            .expect("fresh inventory was published")
            .groups;
        assert!(groups.contains_key("new group"));
        assert!(!groups.contains_key("old group"));
        assert!(!latest.inventory_stale);
        assert_eq!(latest.profile.as_ref(), Some(&path));
    }
}
