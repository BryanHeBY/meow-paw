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

const SAMPLE_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Default)]
pub(super) struct Telemetry {
    reader: Option<Reader>,
    next: Option<Instant>,
}

impl Telemetry {
    /// The next read must observe a new owner or a controller mutation.
    /// Discard any older receipt, even if the socket cannot cancel mid-read.
    pub(super) fn invalidate(&mut self) {
        self.expedite();
        if let Some(pending) = self
            .reader
            .as_ref()
            .and_then(|reader| reader.pending.as_ref())
        {
            pending.invalidated.store(true, Ordering::Release);
        }
    }

    /// An ordinary probe leaves the current read usable. Request another
    /// sooner without starving telemetry during a serial group probe.
    pub(super) fn expedite(&mut self) {
        self.next = None;
    }

    pub(super) fn poll(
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
                        self.next = Some(sample.at + SAMPLE_INTERVAL);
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
        self.next = Some(Instant::now() + SAMPLE_INTERVAL);
    }
}

impl Drop for Telemetry {
    fn drop(&mut self) {
        // Closing the request channel retires the reader after its bounded
        // HTTP operation; joining it here would reintroduce Quit latency.
        self.invalidate();
    }
}

struct Reader {
    request: SyncSender<ReadJob>,
    completed: Receiver<Option<Sample>>,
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

impl Reader {
    fn start() -> io::Result<Self> {
        let (request, work) = mpsc::sync_channel::<ReadJob>(1);
        let (done, completed) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("paw-telemetry".into())
            .spawn(move || {
                for job in work {
                    let sample = Sample::read(&job.controller, &job.invalidated);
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
    memory: Option<MemoryUsage>,
}

impl Sample {
    fn read(controller: &Controller, invalidated: &AtomicBool) -> Option<Self> {
        Self::read_with(
            invalidated,
            || controller.inventory().ok().map(Arc::new),
            || controller.connections().ok().map(Arc::new),
            || controller.traffic().ok(),
            || controller.memory().ok(),
        )
    }

    fn read_with(
        invalidated: &AtomicBool,
        inventory: impl FnOnce() -> Option<Arc<Inventory>>,
        connections: impl FnOnce() -> Option<Arc<Vec<Connection>>>,
        traffic: impl FnOnce() -> Option<Traffic>,
        memory: impl FnOnce() -> Option<MemoryUsage>,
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
        if !valid() {
            return None;
        }
        let memory = memory();
        valid().then(|| Self {
            at: Instant::now(),
            connections_at,
            inventory,
            connections,
            traffic,
            memory,
        })
    }

    fn publish(self, snapshot: &mut Snapshot) {
        let Self {
            at,
            connections_at,
            inventory,
            connections,
            traffic,
            memory,
        } = self;
        snapshot.last_update =
            (inventory.is_some() || connections.is_some() || traffic.is_some() || memory.is_some())
                .then_some(at);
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
        snapshot.memory = memory;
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

        let (request, work) = mpsc::sync_channel(1);
        let (done, completed) = mpsc::sync_channel(1);
        let mut telemetry = Telemetry {
            reader: Some(Reader {
                request,
                completed,
                pending: None,
            }),
            next: None,
        };
        // This constructor opens no socket. The real dispatch and polling
        // logic is fed entirely by the in-process fake reader below.
        let endpoint = Controller::new("127.0.0.1:9".parse().unwrap(), "fixture".into()).unwrap();
        telemetry.poll(&endpoint, 8, &state, || false);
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
            || None,
        );
        assert_eq!(inventory_reads, 1);
        done.send(sample).unwrap();
        telemetry.poll(&endpoint, 8, &state, || false);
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
