//! Window-independent application state for the first managed desktop workflow.

mod close_matching;
mod rule_provider_refresh;
mod runtime_summary;
mod subscription_refresh;
mod system_proxy;
mod telemetry;
pub use close_matching::{CLOSE_MATCHING_LIMIT, CloseMatching, CloseMatchingProgress};
pub use rule_provider_refresh::{RuleProviderRefresh, RuleProviderRefreshOutcome};
pub use subscription_refresh::{
    PendingSubscriptionRefresh, SubscriptionRefreshOutcome, SubscriptionRefreshTarget,
};
pub use system_proxy::ProxyState;
use system_proxy::{ProxyAction, ProxyControl};
use telemetry::Telemetry;

use crate::subscription_store::{SubscriptionId, SubscriptionStore};
use crate::{
    engine::{
        controller::{
            Connection, ControllerError, Inventory, LogEntry, Origin, RoutingMode, Rule,
            RuleProviderStatus, Traffic,
        },
        session::{ApplyError, MixedPortConflict, Session},
    },
    profile::{Diagnostic, MAX_PROFILE_BYTES, Profile},
    unlock,
};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs::File,
    io::{self, Error, ErrorKind, Read},
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

#[derive(Clone, Debug, Default)]
pub enum EngineStatus {
    #[default]
    Stopped,
    Starting,
    Running {
        mixed_port: u16,
    },
    Stopping,
    MixedPortInUse {
        port: u16,
    },
    Error(String),
}

fn start_failure(error: &io::Error) -> EngineStatus {
    match error
        .get_ref()
        .and_then(|e| e.downcast_ref::<MixedPortConflict>())
    {
        Some(conflict) => EngineStatus::MixedPortInUse { port: conflict.0 },
        None => EngineStatus::Error(error.to_string()),
    }
}

pub const TRAFFIC_WINDOW_SECS: usize = 600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrafficRate {
    pub up: u64,
    pub down: u64,
}

#[derive(Clone, Debug, Default)]
pub struct TrafficHistory {
    // One bucket per elapsed second. Missing samples stay unknown, not zero.
    entries: VecDeque<Option<TrafficRate>>,
    origin: Option<Instant>,
    last_second: u64,
}

impl TrafficHistory {
    pub fn recent(&self) -> impl ExactSizeIterator<Item = Option<TrafficRate>> + '_ {
        self.entries.iter().copied()
    }

    pub fn recent_window(&self, seconds: usize) -> Vec<Option<TrafficRate>> {
        let len = self.entries.len();
        let start = len.saturating_sub(seconds);
        self.entries.iter().skip(start).copied().collect()
    }

    fn record(&mut self, now: Instant, traffic: Option<TrafficRate>) {
        let origin = *self.origin.get_or_insert(now);
        let second = now.saturating_duration_since(origin).as_secs();
        if second == self.last_second
            && let Some(current) = self.entries.back_mut()
        {
            if traffic.is_some() {
                *current = traffic;
            }
            return;
        }
        for _ in 0..second
            .saturating_sub(self.last_second + 1)
            .min(TRAFFIC_WINDOW_SECS as u64)
        {
            self.entries.push_back(None);
        }
        self.entries.push_back(traffic);
        while self.entries.len() > TRAFFIC_WINDOW_SECS {
            self.entries.pop_front();
        }
        self.last_second = second;
    }
}

pub const CLOSED_CONNECTION_LIMIT: usize = 500;

/// Per-direction live transfer rate (bytes/sec) for one active connection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConnectionRate {
    pub upload: u64,
    pub download: u64,
}

impl ConnectionRate {
    pub fn total(self) -> u64 {
        self.upload.saturating_add(self.download)
    }
}

/// An opaque, in-memory identity for one observed closed connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClosedConnectionKey {
    generation: u64,
    sequence: u128,
}

/// Closed connections observed in the current profile generation, in memory only.
#[derive(Clone, Debug, Default)]
pub struct ConnectionHistory {
    previous: Option<Arc<Vec<Connection>>>,
    closed: Arc<VecDeque<(ClosedConnectionKey, Connection)>>,
    generation: u64,
    next_sequence: u128,
}

impl ConnectionHistory {
    /// Returns the last observed metadata for closed connections, newest first.
    /// Closures detected in the same sample are ordered by descending ID.
    pub fn recent(&self) -> impl ExactSizeIterator<Item = &Connection> + '_ {
        self.closed.iter().rev().map(|(_, connection)| connection)
    }

    /// Returns the same rows and order as `recent`, with stable per-closure keys.
    /// Keys are valid only while the entry remains in this generation's history.
    pub fn recent_keyed(
        &self,
    ) -> impl ExactSizeIterator<Item = (ClosedConnectionKey, &Connection)> + '_ {
        self.closed.iter().rev().map(|(key, row)| (*key, row))
    }

    pub fn clear_closed(&mut self) {
        Arc::make_mut(&mut self.closed).clear();
    }

    fn record(&mut self, sample: Option<&Arc<Vec<Connection>>>) {
        let Some(sample) = sample else { return };
        if let Some(previous) = &self.previous {
            let live: BTreeSet<_> = sample.iter().map(|c| c.id.as_str()).collect();
            // A duplicate ID represents one connection; its last row wins.
            let mut disappeared = BTreeMap::new();
            for connection in previous.iter() {
                if !connection.id.is_empty() && !live.contains(connection.id.as_str()) {
                    disappeared.insert(connection.id.as_str(), connection);
                }
            }
            if !disappeared.is_empty() {
                let closed = Arc::make_mut(&mut self.closed);
                for connection in disappeared.into_values() {
                    if closed.len() == CLOSED_CONNECTION_LIMIT {
                        closed.pop_front();
                    }
                    let key = ClosedConnectionKey {
                        generation: self.generation,
                        sequence: self.next_sequence,
                    };
                    self.next_sequence = self
                        .next_sequence
                        .checked_add(1)
                        .expect("closed connection sequence exhausted");
                    closed.push_back((key, connection.clone()));
                }
            }
        }
        self.previous = Some(Arc::clone(sample));
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProxyProbeTarget {
    pub name: String,
    pub origin: Origin,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProxyProbeStatus {
    Running,
    Measured(u32),
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProxyProbeSource {
    Single,
    Comparison,
}

const PROBE_RESULT_LIMIT: usize = 128;

#[derive(Clone, Debug, Default)]
pub struct ProxyProbeResults {
    url: Option<url::Url>,
    running: Option<ProxyProbeTarget>,
    settled: Arc<VecDeque<(ProxyProbeTarget, ProxyProbeStatus, u64)>>,
}

impl ProxyProbeResults {
    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }

    pub fn status(&self, url: &url::Url, target: &ProxyProbeTarget) -> Option<ProxyProbeStatus> {
        if self.url.as_ref() != Some(url) {
            return None;
        }
        if self.running.as_ref() == Some(target) {
            return Some(ProxyProbeStatus::Running);
        }
        self.settled
            .iter()
            .find(|(key, _, _)| key == target)
            .map(|(_, status, _)| status.clone())
    }

    /// Prefer the current comparison unless this exact target has a newer single result.
    pub fn display_status(
        &self,
        url: &url::Url,
        target: &ProxyProbeTarget,
        comparison: Option<&GroupProbeResults>,
    ) -> Option<(ProxyProbeSource, ProxyProbeStatus)> {
        if self.url.as_ref() == Some(url) && self.running.as_ref() == Some(target) {
            return Some((ProxyProbeSource::Single, ProxyProbeStatus::Running));
        }
        let single = self
            .url
            .as_ref()
            .filter(|current| *current == url)
            .and_then(|_| self.settled.iter().find(|(key, _, _)| key == target));
        if let Some(comparison) = comparison.filter(|comparison| comparison.url() == url)
            && !single.is_some_and(|(_, _, run)| *run == comparison.run_id)
            && let Some(status) = comparison.status(target)
        {
            return Some((ProxyProbeSource::Comparison, status.clone()));
        }
        single.map(|(_, status, _)| (ProxyProbeSource::Single, status.clone()))
    }

    fn begin(&mut self, url: url::Url, target: ProxyProbeTarget) {
        if self.url.as_ref() != Some(&url) {
            self.url = Some(url);
            self.settled = Arc::default();
        }
        self.running = Some(target);
    }

    fn finish(&mut self, target: ProxyProbeTarget, status: ProxyProbeStatus, group_run: u64) {
        if self.running.as_ref() != Some(&target) {
            return;
        }
        self.running = None;
        let rows = Arc::make_mut(&mut self.settled);
        rows.retain(|(key, _, _)| key != &target);
        if rows.len() >= PROBE_RESULT_LIMIT {
            rows.pop_front();
        }
        rows.push_back((target, status, group_run));
    }
}

pub fn parse_probe_url(value: &str) -> Option<url::Url> {
    let value = value.trim();
    let (scheme, remainder) = value.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("https")
        || remainder.starts_with(['/', '\\'])
        || remainder.split(['/', '?', '#']).next()?.contains('@')
    {
        return None;
    }
    let url = url::Url::parse(value).ok()?;
    (url.scheme() == "https"
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && url.fragment().is_none())
    .then_some(url)
}

pub fn unique_proxy(inventory: &Inventory, name: &str) -> Option<Origin> {
    if inventory.provider_error.is_some() || inventory.groups.contains_key(name) {
        return None;
    }
    let mut candidates = inventory.nodes.iter().filter(|node| node.name == name);
    let first = candidates.next()?;
    candidates.next().is_none().then(|| first.origin.clone())
}

pub const GROUP_PROBE_CONCURRENCY: usize = 10;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GroupProbePreparationError {
    ProviderUnavailable,
    MissingGroup,
}

#[derive(Clone, Copy)]
pub struct GroupMember<'a> {
    pub name: &'a str,
    pub origin: Option<&'a Origin>,
    pub proxy: Option<&'a crate::engine::controller::Proxy>,
    pub ambiguous: bool,
}

/// The controller's selector write takes only a name. Health checks also have
/// provider-qualified endpoints, so confirmed sources can be tested independently.
pub struct MemberIndex<'a> {
    by_name: BTreeMap<&'a str, Vec<(&'a Origin, &'a crate::engine::controller::Proxy)>>,
}

impl<'a> MemberIndex<'a> {
    pub fn new(inventory: &'a Inventory) -> Self {
        let mut by_name = BTreeMap::<_, Vec<_>>::new();
        for (name, proxy) in &inventory.groups {
            by_name
                .entry(name.as_str())
                .or_default()
                .push((&Origin::Local, proxy));
        }
        for node in &inventory.nodes {
            by_name
                .entry(node.name.as_str())
                .or_default()
                .push((&node.origin, &node.proxy));
        }
        Self { by_name }
    }

    pub fn members(&self, group: &'a crate::engine::controller::Proxy) -> Vec<GroupMember<'a>> {
        let mut members = Vec::new();
        let mut seen = BTreeSet::new();
        for name in group.all.iter().flatten().filter(|name| seen.insert(*name)) {
            let candidates = self
                .by_name
                .get(name.as_str())
                .map(Vec::as_slice)
                .unwrap_or_default();
            let mut sources: Vec<_> = candidates
                .iter()
                .copied()
                .filter(|(origin, _)| {
                    candidates.len() == 1
                        || group
                            .declared_sources
                            .as_ref()
                            .is_some_and(|declared| declared.includes(name, origin))
                })
                .collect();
            if candidates.len() > 1 {
                sources.retain(|(origin, _)| {
                    candidates
                        .iter()
                        .filter(|(other, _)| other == origin)
                        .count()
                        == 1
                });
                if let Some(declared) = &group.declared_sources {
                    sources.sort_by_key(|(origin, _)| match origin {
                        Origin::Local => 0,
                        Origin::Provider(provider) => declared
                            .providers
                            .iter()
                            .position(|p| p == provider)
                            .map_or(usize::MAX, |i| i + 1),
                    });
                }
            }
            if sources.is_empty() {
                members.push(GroupMember {
                    name,
                    origin: None,
                    proxy: None,
                    ambiguous: candidates.len() > 1,
                });
            } else {
                let ambiguous = sources.len() > 1;
                members.extend(sources.into_iter().map(|(origin, proxy)| GroupMember {
                    name,
                    origin: Some(origin),
                    proxy: Some(proxy),
                    ambiguous,
                }));
            }
        }
        members
    }
}

/// A nested group is a direct controller route and gets one request.
pub fn group_probe_targets(
    inventory: &Inventory,
    group: &str,
) -> Result<Vec<ProxyProbeTarget>, GroupProbePreparationError> {
    if inventory.provider_error.is_some() {
        return Err(GroupProbePreparationError::ProviderUnavailable);
    }
    let group = inventory
        .groups
        .get(group)
        .ok_or(GroupProbePreparationError::MissingGroup)?;
    Ok(MemberIndex::new(inventory)
        .members(group)
        .into_iter()
        .filter_map(|member| {
            Some(ProxyProbeTarget {
                name: member.name.into(),
                origin: member.origin?.clone(),
            })
        })
        .collect())
}

fn qualified_target_exists(inventory: &Inventory, target: &ProxyProbeTarget) -> bool {
    inventory.provider_error.is_none()
        && (inventory
            .nodes
            .iter()
            .filter(|n| n.name == target.name && n.origin == target.origin)
            .count()
            + usize::from(
                target.origin == Origin::Local && inventory.groups.contains_key(&target.name),
            )
            == 1)
}

/// Group routes use the local controller endpoint. A name collision with a
/// provider never grants authority to guess which member the group references.
pub fn unique_probe_origin(inventory: &Inventory, name: &str) -> Option<Origin> {
    if inventory.groups.contains_key(name) {
        return (inventory.provider_error.is_none()
            && inventory.nodes.iter().all(|node| node.name != name))
        .then_some(Origin::Local);
    }
    unique_proxy(inventory, name)
}

/// Local comparison state only. The caller owns scheduling and must use a new
/// run_id for each run, even when the engine generation and URL are unchanged.
/// Per-node delay checks update engine history and may affect automatic routes.
#[derive(Clone, Debug)]
pub struct GroupProbeResults {
    epoch: u64,
    run_id: u64,
    url: url::Url,
    rows: Arc<Vec<(ProxyProbeTarget, Option<ProxyProbeStatus>)>>,
    indices: Arc<BTreeMap<ProxyProbeTarget, usize>>,
    next: usize,
    settled: usize,
}

impl GroupProbeResults {
    pub fn new(
        epoch: u64,
        run_id: u64,
        url: url::Url,
        targets: Vec<ProxyProbeTarget>,
    ) -> Option<Self> {
        if parse_probe_url(url.as_str()).as_ref() != Some(&url) {
            return None;
        }
        let indices: BTreeMap<_, _> = targets
            .iter()
            .cloned()
            .enumerate()
            .map(|(index, target)| (target, index))
            .collect();
        if indices.len() != targets.len() {
            return None;
        }
        Some(Self {
            epoch,
            run_id,
            url,
            indices: Arc::new(indices),
            rows: Arc::new(targets.into_iter().map(|target| (target, None)).collect()),
            next: 0,
            settled: 0,
        })
    }

    pub fn status(&self, target: &ProxyProbeTarget) -> Option<&ProxyProbeStatus> {
        self.rows[*self.indices.get(target)?].1.as_ref()
    }

    pub fn waiting(&self, target: &ProxyProbeTarget) -> bool {
        self.indices
            .get(target)
            .is_some_and(|index| self.rows[*index].1.is_none())
    }

    pub fn rows(&self) -> &[(ProxyProbeTarget, Option<ProxyProbeStatus>)] {
        &self.rows
    }

    pub fn url(&self) -> &url::Url {
        &self.url
    }

    pub fn begin(&mut self, index: usize) -> bool {
        if index != self.next || self.next - self.settled >= GROUP_PROBE_CONCURRENCY {
            return false;
        }
        let Some((_, status @ None)) = Arc::make_mut(&mut self.rows).get_mut(index) else {
            return false;
        };
        *status = Some(ProxyProbeStatus::Running);
        self.next += 1;
        true
    }

    pub fn finish(
        &mut self,
        epoch: u64,
        run_id: u64,
        index: usize,
        target: &ProxyProbeTarget,
        status: ProxyProbeStatus,
    ) -> bool {
        if epoch != self.epoch || run_id != self.run_id || status == ProxyProbeStatus::Running {
            return false;
        }
        let Some((expected, current)) = Arc::make_mut(&mut self.rows).get_mut(index) else {
            return false;
        };
        if expected != target || *current != Some(ProxyProbeStatus::Running) {
            return false;
        }
        *current = Some(status);
        self.settled += 1;
        true
    }
}

pub const MAX_PROVIDER_REFRESH_BATCH: usize = 32;
const PROVIDER_REFRESH_UNCERTAIN: &str = "The last provider refresh may still be running; its result is unknown. Stop Meow and start it again before refreshing or applying a profile.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderRefreshOutcome {
    Refreshed,
    Failed,
    Unknown,
    NotAttempted,
    Unavailable,
}

#[derive(Clone, Debug)]
pub struct ProviderBatchStatus {
    pub total: usize,
    pub results: BTreeMap<String, ProviderRefreshOutcome>,
}

impl ProviderBatchStatus {
    pub fn active(&self) -> bool {
        self.results.len() < self.total
    }
}

struct ProviderRefreshJob {
    epoch: u64,
    pending: VecDeque<String>,
}

fn provider_session_ready(snapshot: &Snapshot, epoch: u64) -> bool {
    snapshot.probe_epoch == epoch
        && matches!(snapshot.engine, EngineStatus::Running { .. })
        && !snapshot.provider_refresh_uncertain
        && snapshot.apply_reservation.is_none()
        && snapshot.applying_profile.is_none()
}

fn fresh_http_providers(snapshot: &Snapshot) -> impl Iterator<Item = &String> {
    snapshot
        .inventory
        .as_deref()
        .filter(|inventory| !snapshot.inventory_stale && inventory.provider_error.is_none())
        .into_iter()
        .flat_map(|inventory| &inventory.providers)
        .filter(|(_, p)| p.vehicle_type.eq_ignore_ascii_case("http"))
        .map(|(name, _)| name)
}

fn provider_refresh_targets(snapshot: &Snapshot, name: Option<String>) -> Option<VecDeque<String>> {
    if let Some(name) = name {
        return fresh_http_providers(snapshot)
            .any(|p| p == &name)
            .then(|| VecDeque::from([name]));
    }
    let names: VecDeque<_> = fresh_http_providers(snapshot)
        .take(MAX_PROVIDER_REFRESH_BATCH + 1)
        .cloned()
        .collect();
    (!names.is_empty() && names.len() <= MAX_PROVIDER_REFRESH_BATCH).then_some(names)
}

fn provider_refresh_outcome(result: &Result<(), ControllerError>) -> ProviderRefreshOutcome {
    match result {
        Ok(()) => ProviderRefreshOutcome::Refreshed,
        Err(ControllerError::Unreachable) => ProviderRefreshOutcome::Unknown,
        Err(_) => ProviderRefreshOutcome::Failed,
    }
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub revision: u64,
    pub engine: EngineStatus,
    pub system_proxy: ProxyState,
    pub system_proxy_error: Option<String>,
    pub stop_result: Option<bool>,
    pub profile: Option<PathBuf>,
    pub applying_profile: Option<PathBuf>,
    // Submission is reserved before the worker confirms that an apply has begun.
    apply_reservation: Option<ApplyReservation>,
    next_apply_id: u64,
    pub diagnostics: Vec<Diagnostic>,
    pub inventory: Option<Arc<Inventory>>,
    pub inventory_stale: bool,
    pub mode: Option<RoutingMode>,
    /// Changes whenever the confirmed routing mode changes.
    pub selector_revision: u64,
    pub rules: Option<Arc<Vec<Rule>>>,
    pub rule_providers: Option<Arc<BTreeMap<String, RuleProviderStatus>>>,
    pub rule_provider_error: Option<String>,
    /// A requested read is running or waiting for an older session's read to finish.
    pub rule_provider_pending: bool,
    pub rule_provider_refresh: RuleProviderRefresh,
    pub logs: Option<LogHistory>,
    pub traffic: Option<Traffic>,
    pub memory: Option<crate::engine::controller::MemoryUsage>,
    pub core_version: Option<String>,
    pub started_at: Option<Instant>,
    pub enhanced_active: bool,
    pub runtime_config: Option<crate::engine::controller::RuntimeConfig>,
    pub traffic_history: TrafficHistory,
    pub connections: Option<Arc<Vec<Connection>>>,
    connection_sample_at: Option<Instant>,
    /// Rates correspond by row index to the current connections receipt.
    pub connection_rates: Arc<Vec<Option<u64>>>,
    /// Per-direction live speeds corresponding by row index to `connections`.
    pub connection_direction_rates: Arc<Vec<Option<ConnectionRate>>>,
    pub close_matching: Option<CloseMatchingProgress>,
    close_matching_serial: u64,
    pub connection_history: ConnectionHistory,
    pub last_update: Option<Instant>,
    pub action_error: Option<String>,
    pub refreshing_provider: Option<String>,
    pub provider_error: Option<String>,
    pub provider_batch: Option<ProviderBatchStatus>,
    /// The old controller may still be processing a PUT without a response.
    /// Only retiring that controller clears this fence.
    pub provider_refresh_uncertain: bool,
    pub probe_epoch: u64,
    pub probes: ProxyProbeResults,
    pub probe_busy: bool,
    pub group_probe: Option<GroupComparison>,
    group_run_id: u64,
    pub unlock: unlock::State,
}

impl Snapshot {
    /// True from apply submission until its reservation is released.
    pub fn apply_pending(&self) -> bool {
        self.apply_reservation.is_some() || self.applying_profile.is_some()
    }
}

pub use runtime_summary::RuntimeSummary;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ApplyReservation {
    id: u64,
    generation: u64,
}

const STALE_CONNECTION_CLOSE: &str = "Connection is no longer available or the session changed";

impl Snapshot {
    /// Check session readiness for a row already taken from the active sample.
    pub fn can_close_active_connection(&self, epoch: u64) -> bool {
        self.probe_epoch == epoch
            && matches!(self.engine, EngineStatus::Running { .. })
            && self.apply_reservation.is_none()
            && self.applying_profile.is_none()
    }

    pub fn can_close_connection(&self, epoch: u64, id: &str) -> bool {
        validate_connection_close(self, epoch, false, false, id).is_ok()
    }
}

fn validate_connection_close(
    snapshot: &Snapshot,
    epoch: u64,
    stop: bool,
    quit: bool,
    id: &str,
) -> io::Result<()> {
    if stop
        || quit
        || !snapshot.can_close_active_connection(epoch)
        || !snapshot
            .connections
            .as_ref()
            .is_some_and(|rows| rows.iter().any(|row| row.id == id))
    {
        return Err(Error::new(ErrorKind::WouldBlock, STALE_CONNECTION_CLOSE));
    }
    Ok(())
}

fn execute_connection_close(
    snapshot: &Mutex<Snapshot>,
    epoch: u64,
    generation: u64,
    has_session: bool,
    (stop, quit): (&AtomicBool, &AtomicBool),
    id: &str,
    close: impl FnOnce() -> Result<(), String>,
) {
    // Admission is serialized with apply, stop, and quit reservations. Once
    // admitted, this worker owns the fixed session until the request finishes;
    // later reservations take effect before the worker processes another command.
    let valid = {
        let s = snapshot.lock().expect("snapshot poisoned");
        has_session
            && epoch == generation
            && validate_connection_close(
                &s,
                epoch,
                stop.load(Ordering::Acquire),
                quit.load(Ordering::Acquire),
                id,
            )
            .is_ok()
    };
    let error = if valid {
        close().err()
    } else {
        Some(STALE_CONNECTION_CLOSE.into())
    };
    change(snapshot, |s| s.action_error = error);
}

#[derive(Clone, Debug)]
pub struct GroupComparison {
    pub group: String,
    pub results: GroupProbeResults,
    pub active: bool,
    pub interrupted: bool,
    mode: Option<RoutingMode>,
}

/// Opaque identity of the exact comparison rendered by the UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroupProbeReceipt {
    epoch: u64,
    run_id: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupProbeAction {
    Cancel,
    Clear,
}

impl GroupComparison {
    pub fn receipt(&self) -> GroupProbeReceipt {
        GroupProbeReceipt {
            epoch: self.results.epoch,
            run_id: self.results.run_id,
        }
    }

    pub fn is_current(&self, snapshot: &Snapshot, group: &str, url: Option<&url::Url>) -> bool {
        self.group == group
            && url == Some(self.results.url())
            && self.results.epoch == snapshot.probe_epoch
            && self.results.run_id == snapshot.group_run_id
            && self.mode == snapshot.mode
    }

    fn interrupt(&mut self) {
        self.active = false;
        self.interrupted = true;
        for (_, status) in Arc::make_mut(&mut self.results.rows) {
            if *status == Some(ProxyProbeStatus::Running) {
                *status = None;
            }
        }
    }

    /// Whether this completed comparison still belongs to the current snapshot.
    pub fn is_current_completed(
        &self,
        snapshot: &Snapshot,
        group: &str,
        url: Option<&url::Url>,
    ) -> bool {
        self.group == group
            && url == Some(self.results.url())
            && !self.active
            && !self.interrupted
            && self.results.epoch == snapshot.probe_epoch
            && self.results.run_id == snapshot.group_run_id
            && self.mode == snapshot.mode
            && self.results.rows.iter().all(|(_, status)| {
                matches!(
                    status,
                    Some(ProxyProbeStatus::Measured(_) | ProxyProbeStatus::Unavailable)
                )
            })
    }

    fn valid_target(&self, snapshot: &Snapshot, index: usize, target: &ProxyProbeTarget) -> bool {
        self.active
            && !snapshot.inventory_stale
            && self.results.epoch == snapshot.probe_epoch
            && self.results.run_id == snapshot.group_run_id
            && parse_probe_url(self.results.url.as_str()).as_ref() == Some(&self.results.url)
            && self.mode == snapshot.mode
            && self
                .results
                .rows
                .get(index)
                .is_some_and(|(t, _)| t == target)
            && snapshot.inventory.as_ref().is_some_and(|i| {
                qualified_target_exists(i, target)
                    && i.groups.get(&self.group).is_some_and(|group| {
                        group
                            .all
                            .as_ref()
                            .is_some_and(|members| members.contains(&target.name))
                            && (unique_probe_origin(i, &target.name).as_ref()
                                == Some(&target.origin)
                                || group.declared_sources.as_ref().is_some_and(|sources| {
                                    sources.includes(&target.name, &target.origin)
                                }))
                    })
            })
    }
}

const LOG_CAPACITY: usize = 1000;
const LOG_RETRY_LIMIT: usize = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LogStreamState {
    #[default]
    Connecting,
    Connected,
    Reconnecting,
    Unsupported,
    Unavailable,
}

#[derive(Debug, Default)]
struct LogData {
    entries: VecDeque<LogEntry>,
    state: LogStreamState,
    total_pushed: u64,
    clear_generation: u64,
}

#[derive(Clone, Debug, Default)]
pub struct LogHistory(Arc<Mutex<LogData>>);

/// Newest-first entries and the acquisition counters from the same read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogSnapshot {
    pub entries: Vec<LogEntry>,
    pub total_pushed: u64,
    pub clear_generation: u64,
}

impl LogHistory {
    pub fn snapshot(&self) -> LogSnapshot {
        let guard = self.0.lock().expect("log history poisoned");
        LogSnapshot {
            entries: guard.entries.iter().rev().cloned().collect(),
            total_pushed: guard.total_pushed,
            clear_generation: guard.clear_generation,
        }
    }

    pub fn recent(&self) -> Vec<LogEntry> {
        self.snapshot().entries
    }

    pub fn stats(&self) -> (u64, u64) {
        let guard = self.0.lock().expect("log history poisoned");
        (guard.total_pushed, guard.clear_generation)
    }

    pub fn clear(&self) {
        let mut guard = self.0.lock().expect("log history poisoned");
        guard.entries.clear();
        guard.clear_generation = guard.clear_generation.wrapping_add(1);
    }

    pub fn state(&self) -> LogStreamState {
        self.0.lock().expect("log history poisoned").state
    }

    fn set_state(&self, state: LogStreamState) {
        self.0.lock().expect("log history poisoned").state = state;
    }

    fn push(&self, entry: LogEntry) {
        let mut history = self.0.lock().expect("log history poisoned");
        if history.entries.len() == LOG_CAPACITY {
            history.entries.pop_front();
        }
        history.entries.push_back(entry);
        history.total_pushed = history.total_pushed.wrapping_add(1);
    }
}

struct LogWorker {
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl LogWorker {
    fn start(controller: crate::engine::controller::Controller, history: LogHistory) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let worker = thread::Builder::new()
            .name("paw-meow-logs".into())
            .spawn({
                let stop = stop.clone();
                let history = history.clone();
                move || {
                    run_log_worker(&history, &stop, |history, cancelled| {
                        let opened = std::cell::Cell::new(None);
                        let received = std::cell::Cell::new(false);
                        let result = controller.read_log_stream_with_connected(
                            |entry| {
                                received.set(true);
                                history.push(entry);
                            },
                            cancelled,
                            || {
                                opened.set(Some(Instant::now()));
                                history.set_state(LogStreamState::Connected);
                            },
                        );
                        // A long-lived stream or a received entry resets consecutive failures;
                        // immediate EOFs and failed connections still exhaust the retry budget.
                        let healthy = received.get()
                            || opened
                                .get()
                                .is_some_and(|t| t.elapsed() >= Duration::from_secs(3));
                        (result, healthy)
                    });
                }
            })
            .ok();
        if worker.is_none() {
            history.set_state(LogStreamState::Unavailable);
        }
        Self { stop, worker }
    }
}

fn run_log_worker(
    history: &LogHistory,
    stop: &AtomicBool,
    mut read: impl FnMut(&LogHistory, &dyn Fn() -> bool) -> (Result<(), ControllerError>, bool),
) {
    let cancelled = || stop.load(Ordering::Acquire);
    let mut failures = 0;
    while !cancelled() {
        let (result, healthy) = read(history, &cancelled);
        if cancelled() {
            break;
        }
        if matches!(result, Err(ControllerError::Status(404))) {
            history.set_state(LogStreamState::Unsupported);
            break;
        }
        if healthy {
            failures = 0;
        }
        failures += 1;
        if failures >= LOG_RETRY_LIMIT {
            history.set_state(LogStreamState::Unavailable);
            break;
        }
        history.set_state(LogStreamState::Reconnecting);
        thread::park_timeout(log_retry_delay(failures));
    }
}

fn log_retry_delay(failures: usize) -> Duration {
    Duration::from_millis(250 * (1 << (failures - 1)))
}

impl Drop for LogWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            worker.thread().unpark();
            let _ = worker.join();
        }
    }
}

fn log_retry_eligible(
    snapshot: &Snapshot,
    generation: u64,
    epoch: u64,
    history: &LogHistory,
) -> bool {
    epoch == generation
        && epoch == snapshot.probe_epoch
        && snapshot.applying_profile.is_none()
        && matches!(snapshot.engine, EngineStatus::Running { .. })
        && snapshot.logs.as_ref().is_some_and(|current| {
            Arc::ptr_eq(&current.0, &history.0) && current.state() == LogStreamState::Unavailable
        })
}

fn retry_log_worker(
    snapshot: &Snapshot,
    generation: u64,
    epoch: u64,
    history: LogHistory,
    controller: &crate::engine::controller::Controller,
    worker: &mut Option<LogWorker>,
) {
    if log_retry_eligible(snapshot, generation, epoch, &history) {
        worker.take();
        history.set_state(LogStreamState::Connecting);
        *worker = Some(LogWorker::start(controller.clone(), history));
    }
}

enum ProfileInput {
    Local(PathBuf),
    Subscription {
        store: SubscriptionStore,
        id: SubscriptionId,
    },
}

impl ProfileInput {
    fn key(&self) -> PathBuf {
        match self {
            Self::Local(path) => path.clone(),
            Self::Subscription { store, id } => store.record_path(*id),
        }
    }

    fn load_with_enhance(
        &self,
        enhance: &crate::profile::enhance::EnhanceConfig,
    ) -> io::Result<(Profile, bool)> {
        let profile = match self {
            Self::Local(path) => load_profile(path),
            Self::Subscription { store, id } => {
                let record = store.read(*id)?;
                Profile::parse(record.yaml()).map_err(Error::other)
            }
        }?;
        let key = self.key();
        let profile = profile.with_cache_scope(&key);
        let key_str = key.to_string_lossy();
        if enhance.has_enhancements_for(Some(&key_str)) {
            let (enhanced, _report) = crate::profile::enhance::apply_enhancements(
                &profile,
                Some(&key_str),
                enhance,
                true,
            )
            .map_err(|failure| Error::other(format!("[{}] {}", failure.stage, failure.message)))?;
            Ok((enhanced, true))
        } else {
            Ok((profile, false))
        }
    }
}

enum Command {
    SystemProxy(ProxyAction),
    Start(ProfileInput),
    Restart(ProfileInput),
    ApplyProfile(ProfileInput, ApplyReservation),
    ApplyRefreshedSubscription(subscription_refresh::Request),
    Select {
        epoch: u64,
        selector_revision: u64,
        mode: RoutingMode,
        group: String,
        member: String,
    },
    UnfixProxy {
        epoch: u64,
        selector_revision: u64,
        mode: RoutingMode,
        group: String,
    },
    SetMode(RoutingMode),
    SetOwnedMode {
        epoch: u64,
        selector_revision: u64,
        requested: RoutingMode,
    },
    ReadRules,
    ReadRuleProviders,
    RefreshProviders {
        epoch: u64,
        name: Option<String>,
    },
    ProbeProxy {
        epoch: u64,
        target: ProxyProbeTarget,
        url: url::Url,
    },
    RunUnlock(u64, unlock::Job),
    CloseConnection {
        epoch: u64,
        id: String,
    },
    CloseAllConnections {
        epoch: u64,
    },
    CloseMatching(CloseMatching),
    RetryLogs(u64, LogHistory),
    PatchRuntimeConfig {
        epoch: u64,
        patch: crate::engine::controller::RuntimeConfigPatch,
    },
}

pub struct Desktop {
    command: SyncSender<Command>,
    snapshot: Arc<Mutex<Snapshot>>,
    stop: Arc<AtomicBool>,
    quit: Arc<AtomicBool>,
    next_mixed_port: Arc<AtomicU16>,
    probe_timeout_ms: Arc<AtomicU32>,
    enhance: Arc<Mutex<crate::profile::enhance::EnhanceConfig>>,
    worker: Option<JoinHandle<()>>,
}

struct WorkerControl {
    next_mixed_port: Arc<AtomicU16>,
    probe_timeout_ms: Arc<AtomicU32>,
    enhance: Arc<Mutex<crate::profile::enhance::EnhanceConfig>>,
    stop: Arc<AtomicBool>,
    quit: Arc<AtomicBool>,
}

impl Desktop {
    pub fn new(meow: PathBuf) -> io::Result<Self> {
        Self::with_mixed_port(meow, crate::engine::session::DEFAULT_MIXED_PORT)
    }

    pub fn with_mixed_port(meow: PathBuf, mixed_port: u16) -> io::Result<Self> {
        Self::with_desktop_proxy(Some(meow), mixed_port, None)
    }

    pub fn with_desktop_proxy(
        meow: Option<PathBuf>,
        mixed_port: u16,
        proxy_dir: Option<PathBuf>,
    ) -> io::Result<Self> {
        let (command, receiver) = mpsc::sync_channel(8);
        let snapshot = Arc::new(Mutex::new(Snapshot::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let quit = Arc::new(AtomicBool::new(false));
        let next_mixed_port = Arc::new(AtomicU16::new(mixed_port));
        let probe_timeout_ms = Arc::new(AtomicU32::new(2_000));
        let enhance = Arc::new(Mutex::new(crate::profile::enhance::EnhanceConfig::default()));
        let worker = {
            let snapshot = snapshot.clone();
            let control = WorkerControl {
                next_mixed_port: Arc::clone(&next_mixed_port),
                probe_timeout_ms: Arc::clone(&probe_timeout_ms),
                enhance: Arc::clone(&enhance),
                stop: Arc::clone(&stop),
                quit: Arc::clone(&quit),
            };
            thread::Builder::new()
                .name("paw-meow-owner".into())
                .spawn(move || {
                    let proxy = ProxyControl::discover(proxy_dir.as_deref());
                    run(meow, proxy, receiver, &snapshot, &control);
                })?
        };
        Ok(Self {
            command,
            snapshot,
            stop,
            quit,
            next_mixed_port,
            probe_timeout_ms,
            enhance,
            worker: Some(worker),
        })
    }

    pub fn set_enhance_config(&self, config: crate::profile::enhance::EnhanceConfig) {
        if let Ok(mut guard) = self.enhance.lock() {
            *guard = config;
        }
    }

    pub fn set_probe_timeout_ms(&self, timeout_ms: u32) {
        self.probe_timeout_ms
            .store(timeout_ms.clamp(500, 15_000), Ordering::Release);
    }

    /// Change the port for future starts without touching the running session.
    pub fn set_next_mixed_port(&self, port: std::num::NonZeroU16) {
        self.next_mixed_port.store(port.get(), Ordering::Release);
    }

    pub fn snapshot(&self) -> Snapshot {
        self.snapshot.lock().expect("snapshot poisoned").clone()
    }

    pub fn retry_logs(&self, epoch: u64, history: LogHistory) -> io::Result<()> {
        self.send(Command::RetryLogs(epoch, history))
    }

    pub fn patch_runtime_config(
        &self,
        epoch: u64,
        patch: crate::engine::controller::RuntimeConfigPatch,
    ) -> io::Result<()> {
        self.send(Command::PatchRuntimeConfig { epoch, patch })
    }

    pub fn start(&self, path: PathBuf) -> io::Result<()> {
        self.send(Command::Start(ProfileInput::Local(path)))
    }

    pub fn apply_profile(&self, path: PathBuf) -> io::Result<()> {
        self.submit_apply(ProfileInput::Local(path))
    }

    pub fn start_subscription(
        &self,
        store: SubscriptionStore,
        id: SubscriptionId,
    ) -> io::Result<()> {
        self.send(Command::Start(ProfileInput::Subscription { store, id }))
    }

    pub fn apply_subscription(
        &self,
        store: SubscriptionStore,
        id: SubscriptionId,
    ) -> io::Result<()> {
        self.submit_apply(ProfileInput::Subscription { store, id })
    }

    pub fn restart_profile(&self, path: PathBuf) -> io::Result<()> {
        self.send(Command::Restart(ProfileInput::Local(path)))
    }

    pub fn restart_subscription(
        &self,
        store: SubscriptionStore,
        id: SubscriptionId,
    ) -> io::Result<()> {
        self.send(Command::Restart(ProfileInput::Subscription { store, id }))
    }

    pub fn select(
        &self,
        epoch: u64,
        selector_revision: u64,
        mode: RoutingMode,
        group: String,
        member: String,
    ) -> io::Result<()> {
        self.send(Command::Select {
            epoch,
            selector_revision,
            mode,
            group,
            member,
        })
    }

    pub fn unfix_proxy(
        &self,
        epoch: u64,
        selector_revision: u64,
        mode: RoutingMode,
        group: String,
    ) -> io::Result<()> {
        self.send(Command::UnfixProxy {
            epoch,
            selector_revision,
            mode,
            group,
        })
    }

    pub fn set_mode(&self, mode: RoutingMode) -> io::Result<()> {
        self.invalidate_group_probe();
        self.send(Command::SetMode(mode))
    }

    /// Mode controls name the exact observed session and selector version.
    pub fn set_owned_mode(
        &self,
        epoch: u64,
        selector_revision: u64,
        requested: RoutingMode,
    ) -> io::Result<()> {
        self.send(Command::SetOwnedMode {
            epoch,
            selector_revision,
            requested,
        })
    }

    pub fn probe_proxy(&self, epoch: u64, target: ProxyProbeTarget, value: &str) -> io::Result<()> {
        let url = parse_probe_url(value).ok_or_else(|| {
            Error::new(
                ErrorKind::InvalidInput,
                "Enter a valid HTTPS test URL without credentials or a fragment",
            )
        })?;
        self.send(Command::ProbeProxy { epoch, target, url })
    }

    /// Starts an explicit bounded comparison of the current group members.
    pub fn compare_group(&self, epoch: u64, group: &str, value: &str) -> io::Result<()> {
        let url = parse_probe_url(value)
            .ok_or_else(|| Error::new(ErrorKind::InvalidInput, "Enter a valid HTTPS test URL"))?;
        let mut s = self.snapshot.lock().expect("snapshot poisoned");
        if self.stop.load(Ordering::Acquire)
            || self.quit.load(Ordering::Acquire)
            || s.probe_epoch != epoch
            || !matches!(s.engine, EngineStatus::Running { .. })
            || s.probes.is_running()
            || s.apply_pending()
            || !matches!(s.mode, Some(RoutingMode::Global | RoutingMode::Rule))
            || s.inventory_stale
            || s.group_probe.as_ref().is_some_and(|g| g.active)
        {
            return Err(Error::new(
                ErrorKind::WouldBlock,
                "Probe is busy or the session changed",
            ));
        }
        let targets = group_probe_targets(
            s.inventory
                .as_deref()
                .ok_or_else(|| Error::other("No proxy inventory"))?,
            group,
        )
        .map_err(|e| Error::other(format!("Cannot prepare comparison: {e:?}")))?;
        if targets.is_empty() {
            return Err(Error::other("No unambiguous nodes to compare"));
        }
        s.group_run_id = s.group_run_id.wrapping_add(1);
        let results = GroupProbeResults::new(epoch, s.group_run_id, url, targets)
            .ok_or_else(|| Error::other("Cannot prepare comparison"))?;
        s.group_probe = Some(GroupComparison {
            group: group.to_owned(),
            results,
            active: true,
            interrupted: false,
            mode: s.mode,
        });
        s.revision = s.revision.wrapping_add(1);
        Ok(())
    }

    /// Cancels or discards only the rendered comparison. An already dispatched
    /// controller request cannot be recalled; its late result will not be applied.
    pub fn edit_group_probe(&self, receipt: GroupProbeReceipt, action: GroupProbeAction) {
        let mut s = self.snapshot.lock().expect("snapshot poisoned");
        if !self.stop.load(Ordering::Acquire)
            && !self.quit.load(Ordering::Acquire)
            && apply_group_probe_action(&mut s, receipt, action)
        {
            s.revision = s.revision.wrapping_add(1);
        }
    }

    pub fn invalidate_group_probe(&self) {
        change(&self.snapshot, |s| s.group_probe = None);
    }

    pub fn run_unlock(&self, epoch: u64, group: &str) -> io::Result<()> {
        let mut s = self.snapshot.lock().expect("snapshot poisoned");
        if self.stop.load(Ordering::Acquire)
            || self.quit.load(Ordering::Acquire)
            || s.probe_epoch != epoch
            || !matches!(s.engine, EngineStatus::Running { .. })
            || s.apply_reservation.is_some()
            || s.inventory_stale
        {
            return Err(Error::new(ErrorKind::WouldBlock, "Unlock session changed"));
        }
        let inventory = s
            .inventory
            .as_deref()
            .filter(|inventory| inventory.groups.contains_key(group))
            .ok_or_else(|| {
                Error::new(ErrorKind::NotFound, "Unlock group is no longer available")
            })?;
        let routes = unlock::routes(inventory, group);
        let job = s
            .unlock
            .begin(routes)
            .ok_or_else(|| Error::new(ErrorKind::WouldBlock, "Unlock is already checking"))?;
        let failure = job.without_checks(unlock::Phase::Unavailable);
        let result = self.send(Command::RunUnlock(epoch, job));
        if result.is_err() {
            s.unlock.finish(failure);
        }
        s.revision = s.revision.wrapping_add(1);
        result
    }

    pub fn cancel_unlock(&self) {
        change(&self.snapshot, |s| s.unlock.cancel());
    }

    pub fn refresh_provider(&self, epoch: u64, name: String) -> io::Result<()> {
        self.submit_provider_refresh(epoch, Some(name))
    }

    pub fn refresh_all_http_providers(&self, epoch: u64) -> io::Result<()> {
        self.submit_provider_refresh(epoch, None)
    }

    fn submit_provider_refresh(&self, epoch: u64, name: Option<String>) -> io::Result<()> {
        let s = self.snapshot.lock().expect("snapshot poisoned");
        if s.probe_epoch == epoch && s.provider_refresh_uncertain {
            return Err(Error::new(
                ErrorKind::WouldBlock,
                PROVIDER_REFRESH_UNCERTAIN,
            ));
        }
        if self.stop.load(Ordering::Acquire)
            || self.quit.load(Ordering::Acquire)
            || !provider_session_ready(&s, epoch)
            || s.refreshing_provider.is_some()
            || s.provider_batch
                .as_ref()
                .is_some_and(ProviderBatchStatus::active)
        {
            return Err(Error::new(
                ErrorKind::WouldBlock,
                "Provider refresh is busy or the session changed",
            ));
        }
        if provider_refresh_targets(&s, name.clone()).is_none() {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "No eligible HTTP provider refresh is available",
            ));
        }
        self.send(Command::RefreshProviders { epoch, name })
    }

    pub fn read_rules(&self) -> io::Result<()> {
        self.send(Command::ReadRules)
    }

    pub fn read_rule_providers(&self) -> io::Result<()> {
        self.send(Command::ReadRuleProviders)
    }

    pub fn refresh_rule_provider(&self, epoch: u64, name: &str) -> io::Result<()> {
        let mut snapshot = self.snapshot.lock().expect("snapshot poisoned");
        if self.stop.load(Ordering::Acquire)
            || self.quit.load(Ordering::Acquire)
            || !rule_provider_refresh::reserve(&mut snapshot, epoch, name)
        {
            return Err(Error::new(
                ErrorKind::WouldBlock,
                "Rule set is no longer refreshable or the session is busy",
            ));
        }
        snapshot.revision = snapshot.revision.wrapping_add(1);
        Ok(())
    }

    pub fn close_connection(&self, epoch: u64, id: String) -> io::Result<()> {
        let s = self.snapshot.lock().expect("snapshot poisoned");
        validate_connection_close(
            &s,
            epoch,
            self.stop.load(Ordering::Acquire),
            self.quit.load(Ordering::Acquire),
            &id,
        )?;
        self.send(Command::CloseConnection { epoch, id })
    }

    pub fn close_all_connections(&self, epoch: u64) -> io::Result<()> {
        let s = self.snapshot.lock().expect("snapshot poisoned");
        if self.stop.load(Ordering::Acquire)
            || self.quit.load(Ordering::Acquire)
            || !s.can_close_active_connection(epoch)
        {
            return Err(io::Error::other(STALE_CONNECTION_CLOSE));
        }
        drop(s);
        self.send(Command::CloseAllConnections { epoch })
    }

    pub fn clear_closed_connections(&self) {
        let mut s = self.snapshot.lock().expect("snapshot poisoned");
        s.connection_history.clear_closed();
        s.revision = s.revision.wrapping_add(1);
    }

    pub fn enable_system_proxy(&self, consent: crate::system_proxy::Consent) -> io::Result<()> {
        #[cfg(all(target_os = "macos", feature = "macos-proxy-preview"))]
        {
            let (epoch, port) = {
                let current = self.snapshot.lock().expect("snapshot poisoned");
                let port = match current.engine {
                    EngineStatus::Running { mixed_port }
                        if current.system_proxy == ProxyState::Off && !current.apply_pending() =>
                    {
                        mixed_port
                    }
                    _ => {
                        return Err(io::Error::other(
                            "Paw's mixed listener is not ready for system proxy",
                        ));
                    }
                };
                (
                    current.probe_epoch,
                    std::num::NonZeroU16::new(port)
                        .ok_or_else(|| io::Error::other("Invalid listener port"))?,
                )
            };
            let auth = crate::system_proxy::macos_authorization::Authorization::request(consent)
                .map_err(io::Error::other)?;
            self.send(Command::SystemProxy(ProxyAction::AuthorizedEnable(
                auth, epoch, port,
            )))
        }
        #[cfg(not(all(target_os = "macos", feature = "macos-proxy-preview")))]
        self.send(Command::SystemProxy(ProxyAction::Enable(consent)))
    }

    pub fn restore_system_proxy(&self) -> io::Result<()> {
        #[cfg(all(target_os = "macos", feature = "macos-proxy-preview"))]
        {
            if !matches!(
                self.snapshot
                    .lock()
                    .expect("snapshot poisoned")
                    .system_proxy,
                ProxyState::On(_) | ProxyState::Recovery
            ) {
                return Err(io::Error::other("Paw has no proxy operation to restore"));
            }
            let auth = crate::system_proxy::macos_authorization::Authorization::request(
                crate::system_proxy::Consent::GrantedByUser,
            )
            .map_err(io::Error::other)?;
            self.send(Command::SystemProxy(ProxyAction::AuthorizedRestore(auth)))
        }
        #[cfg(not(all(target_os = "macos", feature = "macos-proxy-preview")))]
        self.send(Command::SystemProxy(ProxyAction::Restore))
    }

    pub fn refresh_system_proxy(&self) -> io::Result<()> {
        self.send(Command::SystemProxy(ProxyAction::Refresh))
    }

    pub fn stop(&self) {
        change(&self.snapshot, |s| {
            self.stop.store(true, Ordering::Release);
            close_matching::expire(s);
            s.stop_result = None;
            s.apply_reservation = None;
            s.group_probe = None;
            s.unlock.reset();
            clear_rule_provider_read_state(s);
            s.rule_provider_refresh.cancel_queued();
        });
    }

    fn submit_apply(&self, input: ProfileInput) -> io::Result<()> {
        let mut s = self.snapshot.lock().expect("snapshot poisoned");
        if self.stop.load(Ordering::Acquire)
            || self.quit.load(Ordering::Acquire)
            || !matches!(s.engine, EngineStatus::Running { .. })
        {
            return Err(Error::new(
                ErrorKind::NotConnected,
                "Start Meow before applying a live profile",
            ));
        }
        if s.provider_refresh_uncertain {
            return Err(Error::new(
                ErrorKind::WouldBlock,
                PROVIDER_REFRESH_UNCERTAIN,
            ));
        }
        if s.rule_provider_refresh.blocks_apply() {
            return Err(Error::new(
                ErrorKind::WouldBlock,
                RULE_PROVIDER_REFRESH_BUSY,
            ));
        }
        if s.apply_reservation.is_some() {
            return Err(Error::new(
                ErrorKind::WouldBlock,
                "A live profile apply is already pending",
            ));
        }
        s.next_apply_id = s.next_apply_id.wrapping_add(1);
        let reservation = ApplyReservation {
            id: s.next_apply_id,
            generation: s.probe_epoch,
        };
        s.apply_reservation = Some(reservation);
        if let Err(error) = self.send(Command::ApplyProfile(input, reservation)) {
            s.apply_reservation = None;
            return Err(error);
        }
        s.group_probe = None;
        s.unlock.reset();
        s.revision = s.revision.wrapping_add(1);
        Ok(())
    }

    fn send(&self, command: Command) -> io::Result<()> {
        self.command.try_send(command).map_err(|error| match error {
            mpsc::TrySendError::Full(_) => {
                Error::new(ErrorKind::WouldBlock, "Meow command queue is busy")
            }
            mpsc::TrySendError::Disconnected(_) => {
                Error::new(ErrorKind::BrokenPipe, "Meow worker stopped")
            }
        })
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        change(&self.snapshot, |s| {
            self.quit.store(true, Ordering::Release);
            s.apply_reservation = None;
            s.unlock.reset();
        });
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

enum ProbeCompletion {
    Single(u64, ProxyProbeTarget, ProxyProbeStatus),
    Group {
        epoch: u64,
        run_id: u64,
        url: url::Url,
        index: usize,
        target: ProxyProbeTarget,
        status: ProxyProbeStatus,
    },
}

fn run(
    binary: Option<PathBuf>,
    proxy: ProxyControl,
    receiver: Receiver<Command>,
    snapshot: &Mutex<Snapshot>,
    control: &WorkerControl,
) {
    let next_mixed_port = &control.next_mixed_port;
    let stop = &control.stop;
    let quit = &control.quit;
    let current_enhance = || {
        control
            .enhance
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    };
    proxy.publish(snapshot, None);
    let mut logs = None;
    let mut session: Option<Session> = None;
    let mut telemetry = Telemetry::default();
    // Do not block Stop/Quit on a slow remote provider fetch.
    let (refresh_tx, refresh_rx) = mpsc::channel();
    let mut generation = 0_u64;
    let mut refresh_inflight: Option<u64> = None;
    let mut refresh_job: Option<ProviderRefreshJob> = None;
    let (rule_provider_tx, rule_provider_rx) = mpsc::channel();
    let mut rule_provider_inflight = None;
    let mut rule_provider_update = rule_provider_refresh::Worker::new();
    let (probe_tx, probe_rx) = mpsc::channel();
    let (unlock_tx, unlock_rx) = mpsc::channel();
    let (unlock_progress_tx, unlock_progress_rx) = mpsc::channel();
    let mut probe_inflight: usize = 0;
    let cancelled = || stop.load(Ordering::Acquire) || quit.load(Ordering::Acquire);
    loop {
        if quit.load(Ordering::Acquire) {
            break;
        }
        let stopping = {
            let mut s = snapshot.lock().expect("snapshot poisoned");
            if stop.swap(false, Ordering::AcqRel) {
                s.apply_reservation = None;
                s.engine = EngineStatus::Stopping;
                s.revision = s.revision.wrapping_add(1);
                true
            } else {
                false
            }
        };
        if stopping {
            telemetry.invalidate();
            if !proxy.restore_current(snapshot) {
                change(snapshot, |s| {
                    s.stop_result = Some(false);
                    s.action_error = s.system_proxy_error.clone();
                    if let Some(active) = &session {
                        s.engine = EngineStatus::Running {
                            mixed_port: active.mixed_port,
                        };
                    } else {
                        s.engine = EngineStatus::Stopped;
                    }
                });
                continue;
            }
            generation = generation.wrapping_add(1);
            // Retire already queued actions from the old session.
            while let Ok(command) = receiver.try_recv() {
                match command {
                    Command::RunUnlock(_, job) => change(snapshot, |s| {
                        s.unlock
                            .finish(job.without_checks(unlock::Phase::Cancelled));
                    }),
                    Command::CloseConnection { .. } | Command::CloseAllConnections { .. } => {
                        change(snapshot, |s| {
                            s.action_error = Some(STALE_CONNECTION_CLOSE.into());
                        })
                    }
                    Command::ApplyRefreshedSubscription(request) => request.skip(),
                    _ => {}
                }
            }
            let engine = if let Some(active) = session.take() {
                match active.stop() {
                    Ok(()) => EngineStatus::Stopped,
                    Err(error) => EngineStatus::Error(error.to_string()),
                }
            } else {
                EngineStatus::Stopped
            };
            logs.take();
            let stopped = matches!(engine, EngineStatus::Stopped);
            clear_telemetry(snapshot, generation, engine);
            change(snapshot, |s| s.stop_result = Some(stopped));
            continue;
        }

        if let Some(active) = session.as_mut() {
            match active.status() {
                Ok(None) => {}
                Ok(Some(code)) => {
                    proxy.restore_current(snapshot);
                    telemetry.invalidate();
                    generation = generation.wrapping_add(1);
                    session.take();
                    logs.take();
                    clear_telemetry(
                        snapshot,
                        generation,
                        EngineStatus::Error(format!("Meow exited ({code})")),
                    );
                }
                Err(error) => {
                    proxy.restore_current(snapshot);
                    telemetry.invalidate();
                    generation = generation.wrapping_add(1);
                    session.take();
                    logs.take();
                    clear_telemetry(snapshot, generation, EngineStatus::Error(error.to_string()));
                }
            }
        }

        match receiver.recv_timeout(Duration::from_millis(75)) {
            Ok(Command::RunUnlock(epoch, job)) => {
                let result = match &session {
                    Some(active) if epoch == generation && !cancelled() => {
                        let progress_tx = unlock_progress_tx.clone();
                        job.dispatch_with_progress(
                            active.controller.unlock_client(),
                            unlock_tx.clone(),
                            move |ticket, rows| {
                                let _ = progress_tx.send((ticket, rows));
                            },
                        )
                    }
                    _ => Err(job.without_checks(unlock::Phase::Unavailable)),
                };
                if let Err(completion) = result {
                    change(snapshot, |s| s.unlock.finish(completion));
                }
            }
            Ok(Command::CloseAllConnections { epoch }) => {
                let valid = {
                    let s = snapshot.lock().expect("snapshot poisoned");
                    session.is_some()
                        && epoch == generation
                        && !stop.load(Ordering::Acquire)
                        && !quit.load(Ordering::Acquire)
                        && s.can_close_active_connection(epoch)
                };
                if valid {
                    if let Err(error) = session
                        .as_ref()
                        .expect("validated session")
                        .controller
                        .close_all_connections()
                    {
                        change(snapshot, |s| s.action_error = Some(error.to_string()));
                    } else {
                        change(snapshot, |s| s.action_error = None);
                    }
                    telemetry.invalidate();
                } else {
                    change(snapshot, |s| {
                        s.action_error = Some(STALE_CONNECTION_CLOSE.into());
                    });
                }
            }
            Ok(Command::CloseConnection { epoch, id }) => {
                execute_connection_close(
                    snapshot,
                    epoch,
                    generation,
                    session.is_some(),
                    (stop, quit),
                    &id,
                    || {
                        session
                            .as_ref()
                            .expect("validated session")
                            .controller
                            .close_connection(&id)
                            .map_err(|e| e.to_string())
                    },
                );
                telemetry.invalidate();
            }
            Ok(Command::CloseMatching(review)) => {
                if let Some(active) = session.as_ref() {
                    close_matching::execute(
                        snapshot,
                        generation,
                        &review,
                        cancelled,
                        || active.controller.connections(),
                        |id| active.controller.close_connection(id),
                    );
                    telemetry.invalidate();
                }
            }
            Ok(Command::ApplyRefreshedSubscription(request)) => {
                let session_ready = session.is_some() && refresh_inflight != Some(generation);
                if subscription_refresh::execute(
                    request,
                    snapshot,
                    &mut generation,
                    session_ready,
                    cancelled,
                    |profile| {
                        let active = session.as_ref().expect("refresh requires a session");
                        let enhance_cfg = current_enhance();
                        let active_key = snapshot.lock().ok().and_then(|s| {
                            s.profile.as_ref().map(|p| p.to_string_lossy().into_owned())
                        });
                        if enhance_cfg.has_enhancements_for(active_key.as_deref()) {
                            let (enhanced, _) = crate::profile::enhance::apply_enhancements(
                                profile,
                                active_key.as_deref(),
                                &enhance_cfg,
                                true,
                            )
                            .map_err(|failure| {
                                ApplyError::Prepare(Error::other(format!(
                                    "[{}] {}",
                                    failure.stage, failure.message
                                )))
                            })?;
                            active.apply_profile(&enhanced)?;
                            change(snapshot, |s| {
                                s.enhanced_active = true;
                                s.diagnostics = enhanced.diagnostics();
                            });
                        } else {
                            active.apply_profile(profile)?;
                            change(snapshot, |s| {
                                s.enhanced_active = false;
                                s.diagnostics = profile.diagnostics();
                            });
                        }
                        let updated_cfg = if cancelled() {
                            None
                        } else {
                            active.controller.runtime_config().ok()
                        };
                        let mode = updated_cfg.as_ref().and_then(|c| c.mode).or_else(|| {
                            (!cancelled())
                                .then(|| active.controller.mode().ok())
                                .flatten()
                        });
                        change(snapshot, |s| s.runtime_config = updated_cfg);
                        Ok(mode)
                    },
                ) {
                    telemetry.invalidate();
                }
            }
            Ok(_) if cancelled() => continue,
            Ok(Command::RetryLogs(epoch, history)) => {
                if let Some(active) = session.as_ref() {
                    let s = snapshot.lock().expect("snapshot poisoned");
                    retry_log_worker(
                        &s,
                        generation,
                        epoch,
                        history,
                        &active.controller,
                        &mut logs,
                    );
                }
            }
            Ok(Command::PatchRuntimeConfig { epoch, patch }) => {
                if epoch == generation
                    && !cancelled()
                    && let Some(active) = session.as_ref()
                {
                    let result = active.controller.patch_runtime_config(&patch);
                    // A request can time out after Meow applied it. Always
                    // read back the live settings before rendering the result.
                    let updated = active.controller.runtime_config().ok();
                    let confirmed = updated.as_ref().is_some_and(|cfg| patch.matches(cfg));
                    let error = if confirmed {
                        None
                    } else if result.is_err() {
                        Some("Could not apply runtime configuration patch.".into())
                    } else {
                        Some("The running Meow did not confirm the requested configuration.".into())
                    };
                    change(snapshot, |s| {
                        if s.probe_epoch == epoch {
                            if updated.is_some() {
                                s.runtime_config = updated;
                            }
                            s.action_error = error;
                        }
                    });
                }
            }
            Ok(Command::SystemProxy(action)) => {
                proxy.handle(action, snapshot, || {
                    if cancelled() {
                        return Err("The Paw session is stopping.".into());
                    }
                    let active = session.as_mut().ok_or("Start Paw's managed Meow first.")?;
                    let address = active.verified_mixed_listener_addr().map_err(|e| {
                        format!("Cannot verify Paw's mixed listener ownership: {e}")
                    })?;
                    if cancelled() {
                        return Err("The Paw session is stopping.".into());
                    }
                    std::num::NonZeroU16::new(address.port())
                        .ok_or_else(|| "Paw's verified mixed listener has no port.".into())
                });
            }
            Ok(cmd @ (Command::Start(_) | Command::Restart(_))) => {
                let (is_restart, input) = match cmd {
                    Command::Start(input) => (false, input),
                    Command::Restart(input) => (true, input),
                    _ => unreachable!(),
                };
                let Some(binary) = &binary else {
                    change(snapshot, |s| {
                        s.action_error = Some("Choose a Meow executable before starting.".into())
                    });
                    continue;
                };
                let path = input.key();
                if !is_restart && session.is_some() {
                    change(snapshot, |s| {
                        s.action_error =
                            Some("Stop the current profile before starting another".into())
                    });
                    continue;
                }
                let enhance_cfg = current_enhance();
                let prepared = if is_restart {
                    let blocked = snapshot.lock().expect("snapshot poisoned").apply_pending();
                    if blocked {
                        change(snapshot, |s| {
                            s.action_error = Some("A live profile apply is already pending".into())
                        });
                        continue;
                    }
                    // Parse the replacement before touching the active listener.
                    let prepared = match input.load_with_enhance(&enhance_cfg) {
                        Ok(prepared) => prepared,
                        Err(error) => {
                            change(snapshot, |s| s.action_error = Some(error.to_string()));
                            continue;
                        }
                    };
                    // If someone changed the desktop proxy after Paw enabled it,
                    // leave both the external settings and our listener in place.
                    if cancelled() || !proxy.restore_current(snapshot) {
                        if !cancelled() {
                            change(snapshot, |s| s.action_error = s.system_proxy_error.clone());
                        }
                        continue;
                    }
                    telemetry.invalidate();
                    generation = generation.wrapping_add(1);
                    logs.take();
                    if let Some(active) = session.take()
                        && let Err(error) = active.stop()
                    {
                        clear_telemetry(
                            snapshot,
                            generation,
                            EngineStatus::Error(error.to_string()),
                        );
                        continue;
                    }
                    clear_telemetry(snapshot, generation, EngineStatus::Starting);
                    Some(prepared)
                } else {
                    generation = generation.wrapping_add(1);
                    None
                };
                change(snapshot, |s| {
                    s.engine = EngineStatus::Starting;
                    s.probe_epoch = generation;
                    s.probes = ProxyProbeResults::default();
                    s.group_probe = None;
                    clear_rule_provider_state(s);
                    clear_connection_history(s);
                    s.memory = None;
                    s.core_version = None;
                    s.started_at = None;
                    s.profile = Some(path.clone());
                    s.diagnostics.clear();
                    s.action_error = None;
                });
                let mixed_port = next_mixed_port.load(Ordering::Acquire);
                let mut enhanced_flag = false;
                let loaded = prepared.map_or_else(|| input.load_with_enhance(&enhance_cfg), Ok);
                let result = loaded.and_then(|(profile, enhanced)| {
                    enhanced_flag = enhanced;
                    change(snapshot, |s| s.diagnostics = profile.diagnostics());
                    Session::launch_with_mixed_port(binary, &profile, mixed_port, cancelled)
                });
                match result {
                    Ok(active) => {
                        let (mode, core_version, runtime_config) = if cancelled() {
                            (None, None, None)
                        } else {
                            let cfg = active.controller.runtime_config().ok();
                            let mode = cfg
                                .as_ref()
                                .and_then(|c| c.mode)
                                .or_else(|| active.controller.mode().ok());
                            (
                                mode,
                                active
                                    .controller
                                    .version()
                                    .ok()
                                    .map(|info| info.version)
                                    .filter(|version| !version.is_empty()),
                                cfg,
                            )
                        };
                        let history = LogHistory::default();
                        logs = Some(LogWorker::start(active.controller.clone(), history.clone()));
                        change(snapshot, |s| {
                            s.logs = Some(history);
                            s.core_version = core_version;
                            s.started_at = Some(Instant::now());
                            s.enhanced_active = enhanced_flag;
                            s.runtime_config = runtime_config;
                            set_confirmed_mode(s, mode);
                            s.engine = EngineStatus::Running {
                                mixed_port: active.mixed_port,
                            }
                        });
                        session = Some(active);
                        telemetry.invalidate();
                    }
                    Err(error) if error.kind() == ErrorKind::Interrupted => {}
                    Err(error) => change(snapshot, |s| s.engine = start_failure(&error)),
                }
            }
            Ok(Command::ApplyProfile(input, reservation)) => {
                let path = input.key();
                {
                    let mut s = snapshot.lock().expect("snapshot poisoned");
                    // In-place config apply keeps the same controller credential.
                    // An already-issued PUT cannot be recalled safely, so refuse
                    // apply rather than let it cross into the new config.
                    if (refresh_inflight == Some(generation)
                        || s.provider_refresh_uncertain
                        || s.rule_provider_refresh.blocks_apply())
                        && s.apply_reservation == Some(reservation)
                    {
                        s.apply_reservation = None;
                        s.action_error = Some(if s.provider_refresh_uncertain {
                            PROVIDER_REFRESH_UNCERTAIN.into()
                        } else if s.rule_provider_refresh.blocks_apply() {
                            RULE_PROVIDER_REFRESH_BUSY.into()
                        } else {
                            "A provider refresh is still finishing; try applying again.".into()
                        });
                        s.revision = s.revision.wrapping_add(1);
                        continue;
                    }
                    if !begin_apply(
                        &mut s,
                        reservation,
                        generation,
                        session.is_some(),
                        cancelled(),
                        &path,
                    ) {
                        continue;
                    }
                }
                // A pending provider response belongs to the previous profile.
                telemetry.invalidate();
                generation = generation.wrapping_add(1);
                change(snapshot, |s| {
                    s.refreshing_provider = None;
                    s.provider_error = None;
                    s.provider_batch = None;
                    clear_rule_provider_state(s);
                    s.probe_epoch = generation;
                    s.probes = ProxyProbeResults::default();
                    s.group_probe = None;
                    s.connections = None;
                    clear_connection_history(s);
                });
                let active = session.as_ref().expect("apply requires a session");
                let enhance_cfg = current_enhance();
                let mut enhanced_flag = false;
                let result = input
                    .load_with_enhance(&enhance_cfg)
                    .map_err(ApplyError::Prepare)
                    .and_then(|(profile, enhanced)| {
                        enhanced_flag = enhanced;
                        change(snapshot, |s| s.diagnostics = profile.diagnostics());
                        active.apply_profile(&profile)
                    });
                let runtime_config = if result.is_ok() && !cancelled() {
                    active.controller.runtime_config().ok()
                } else {
                    None
                };
                let mode = runtime_config.as_ref().and_then(|c| c.mode).or_else(|| {
                    if result.is_ok() && !cancelled() {
                        active.controller.mode().ok()
                    } else {
                        None
                    }
                });
                let ok = result.is_ok();
                change(snapshot, |s| {
                    if ok {
                        s.enhanced_active = enhanced_flag;
                        s.runtime_config = runtime_config;
                    }
                    finish_apply(s, reservation, path, mode, result);
                });
                telemetry.invalidate();
            }
            Ok(Command::Select {
                epoch,
                selector_revision,
                mode,
                group,
                member,
            }) => {
                if let Some(active) = &session {
                    let submitted = dispatch_route_selection(
                        snapshot,
                        generation,
                        epoch,
                        selector_revision,
                        mode,
                        cancelled,
                        || active.controller.select(&group, &member),
                    );
                    if submitted {
                        let selected = active.controller.inventory().ok();
                        let mut s = snapshot.lock().expect("snapshot poisoned");
                        if route_selection_current(
                            &s,
                            generation,
                            epoch,
                            selector_revision,
                            mode,
                            cancelled(),
                        ) {
                            confirm_selected_route(&mut s, &group, &member, selected);
                            s.revision = s.revision.wrapping_add(1);
                        }
                    }
                    telemetry.invalidate();
                }
            }
            Ok(Command::UnfixProxy {
                epoch,
                selector_revision,
                mode,
                group,
            }) => {
                if let Some(active) = &session {
                    let submitted = dispatch_route_selection(
                        snapshot,
                        generation,
                        epoch,
                        selector_revision,
                        mode,
                        cancelled,
                        || active.controller.unfix_proxy(&group),
                    );
                    if submitted {
                        let refreshed = active.controller.inventory().ok().map(Arc::new);
                        let mut s = snapshot.lock().expect("snapshot poisoned");
                        if route_selection_current(
                            &s,
                            generation,
                            epoch,
                            selector_revision,
                            mode,
                            cancelled(),
                        ) {
                            retain_inventory(&mut s, refreshed);
                            s.revision = s.revision.wrapping_add(1);
                        }
                    }
                    telemetry.invalidate();
                }
            }
            Ok(Command::SetMode(mode)) => {
                change(snapshot, |s| s.group_probe = None);
                if let Some(active) = &session {
                    dispatch_mode_change(snapshot, || {
                        let result = active.controller.set_mode(mode);
                        let actual = if result.is_ok() && !cancelled() {
                            active.controller.mode().ok().or(Some(mode))
                        } else {
                            None
                        };
                        (actual, result.err().map(|e| e.to_string()))
                    });
                    telemetry.invalidate();
                }
            }
            Ok(Command::SetOwnedMode {
                epoch,
                selector_revision,
                requested,
            }) => {
                if let Some(active) = &session {
                    dispatch_owned_mode(
                        snapshot,
                        generation,
                        epoch,
                        selector_revision,
                        requested,
                        cancelled,
                        || {
                            active.controller.set_mode(requested)?;
                            active.controller.mode()
                        },
                    );
                    telemetry.invalidate();
                }
            }
            Ok(Command::RefreshProviders { epoch, name }) => {
                if session.is_none() || epoch != generation || cancelled() {
                    continue;
                }
                let mut s = snapshot.lock().expect("snapshot poisoned");
                if !provider_session_ready(&s, epoch) {
                    continue;
                }
                if refresh_job.is_some() || refresh_inflight.is_some() {
                    s.provider_error =
                        Some("A previous provider refresh is still finishing".into());
                    s.revision = s.revision.wrapping_add(1);
                    continue;
                }
                let bulk = name.is_none();
                if let Some(pending) = provider_refresh_targets(&s, name) {
                    s.provider_error = None;
                    s.provider_batch = bulk.then(|| ProviderBatchStatus {
                        total: pending.len(),
                        results: BTreeMap::new(),
                    });
                    s.revision = s.revision.wrapping_add(1);
                    refresh_job = Some(ProviderRefreshJob { epoch, pending });
                } else {
                    s.provider_error =
                        Some("No eligible HTTP provider refresh is available".into());
                    s.revision = s.revision.wrapping_add(1);
                }
            }
            Ok(Command::ProbeProxy { epoch, target, url }) => {
                if let Some(active) = &session
                    && epoch == generation
                    && probe_inflight == 0
                {
                    let mut s = snapshot.lock().expect("snapshot poisoned");
                    let resolved = s
                        .inventory
                        .as_ref()
                        .is_some_and(|inventory| qualified_target_exists(inventory, &target));
                    if s.group_probe.as_ref().is_some_and(|g| g.active)
                        || cancelled()
                        || s.inventory_stale
                        || !resolved
                    {
                        continue;
                    }
                    let controller = active.controller.clone();
                    let tx = probe_tx.clone();
                    let requested = target.clone();
                    let timeout_ms = control.probe_timeout_ms.load(Ordering::Acquire);
                    s.probes.begin(url.clone(), target.clone());
                    s.probe_busy = true;
                    probe_inflight = 1;
                    if thread::Builder::new()
                        .name("paw-proxy-probe".into())
                        .spawn(move || {
                            let status = controller
                                .delay_with_timeout(
                                    &requested.origin,
                                    &requested.name,
                                    &url,
                                    timeout_ms,
                                )
                                .ok()
                                .filter(|ms| *ms > 0)
                                .map_or(ProxyProbeStatus::Unavailable, ProxyProbeStatus::Measured);
                            let _ = tx.send(ProbeCompletion::Single(epoch, requested, status));
                        })
                        .is_err()
                    {
                        probe_inflight = 0;
                        s.probe_busy = false;
                        let group_run = s.group_run_id;
                        s.probes
                            .finish(target, ProxyProbeStatus::Unavailable, group_run);
                    }
                    s.revision = s.revision.wrapping_add(1);
                }
            }
            Ok(Command::ReadRules) => {
                if let Some(active) = &session {
                    let result = active.controller.rules();
                    change(snapshot, |s| match result {
                        Ok(rules) => {
                            s.rules = Some(Arc::new(rules));
                            s.action_error = None;
                        }
                        Err(error) => s.action_error = Some(error.to_string()),
                    });
                }
            }
            Ok(Command::ReadRuleProviders) => {
                if session.is_some() {
                    let mut s = snapshot.lock().expect("snapshot poisoned");
                    if !cancelled() && begin_rule_provider_read(&mut s, generation) {
                        s.revision = s.revision.wrapping_add(1);
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }

        while let Ok((epoch, name, result)) = refresh_rx.try_recv() {
            if refresh_inflight != Some(epoch) {
                continue;
            }
            refresh_inflight = None;
            if epoch != generation {
                continue;
            }
            let outcome = provider_refresh_outcome(&result);
            // Losing the reply is not server quiescence. Cancel all undispatched
            // work and prevent further PUTs or a same-controller config apply.
            let pending = if outcome == ProviderRefreshOutcome::Unknown {
                refresh_job
                    .take()
                    .map(|job| job.pending)
                    .unwrap_or_default()
            } else {
                VecDeque::new()
            };
            change(snapshot, |s| {
                if s.probe_epoch != epoch {
                    return;
                }
                if outcome == ProviderRefreshOutcome::Unknown {
                    s.provider_refresh_uncertain = true;
                }
                if let Some(batch) = &mut s.provider_batch {
                    batch.results.insert(name, outcome);
                    for name in pending {
                        batch
                            .results
                            .insert(name, ProviderRefreshOutcome::NotAttempted);
                    }
                    s.refreshing_provider = None;
                } else {
                    finish_provider_refresh(s, result);
                }
            });
            telemetry.invalidate();
        }

        if refresh_job
            .as_ref()
            .is_some_and(|job| job.epoch != generation)
        {
            refresh_job = None;
        }
        if let Some(active) = &session
            && refresh_inflight.is_none()
            && let Some(job) = &mut refresh_job
            && !cancelled()
        {
            let mut s = snapshot.lock().expect("snapshot poisoned");
            if provider_session_ready(&s, job.epoch) {
                if let Some(name) = job.pending.pop_front() {
                    if !fresh_http_providers(&s).any(|p| p == &name) {
                        if let Some(batch) = &mut s.provider_batch {
                            batch
                                .results
                                .insert(name, ProviderRefreshOutcome::Unavailable);
                        } else {
                            s.provider_error = Some("Provider is no longer refreshable".into());
                        }
                    } else {
                        let controller = active.controller.clone();
                        let tx = refresh_tx.clone();
                        let epoch = job.epoch;
                        let requested = name.clone();
                        s.refreshing_provider = Some(name.clone());
                        refresh_inflight = Some(epoch);
                        if thread::Builder::new()
                            .name("paw-provider-refresh".into())
                            .spawn(move || {
                                let result = controller.refresh_provider(&requested);
                                let _ = tx.send((epoch, requested, result));
                            })
                            .is_err()
                        {
                            refresh_inflight = None;
                            s.refreshing_provider = None;
                            if let Some(batch) = &mut s.provider_batch {
                                batch.results.insert(name, ProviderRefreshOutcome::Failed);
                            } else {
                                s.provider_error = Some("Could not start provider refresh".into());
                            }
                        }
                    }
                    s.revision = s.revision.wrapping_add(1);
                }
                if job.pending.is_empty() && refresh_inflight.is_none() {
                    refresh_job = None;
                }
            }
        }

        while let Ok((ticket, rows)) = unlock_progress_rx.try_recv() {
            change(snapshot, |s| s.unlock.update_progress(&ticket, rows));
        }

        while let Ok(completion) = unlock_rx.try_recv() {
            change(snapshot, |s| s.unlock.finish(completion));
        }

        rule_provider_update.poll(snapshot, session.as_ref(), generation, cancelled);

        while let Ok((epoch, result)) = rule_provider_rx.try_recv() {
            if release_rule_provider_read(&mut rule_provider_inflight, epoch) && !cancelled() {
                change(snapshot, |s| {
                    finish_rule_provider_read(s, epoch, result);
                });
            }
        }

        // Keep at most one read worker, including across profile changes. A read
        // requested for the current profile waits here for the old worker to exit.
        if let Some(active) = &session
            && rule_provider_inflight.is_none()
        {
            let mut s = snapshot.lock().expect("snapshot poisoned");
            if !cancelled()
                && s.probe_epoch == generation
                && s.rule_provider_pending
                && matches!(s.engine, EngineStatus::Running { .. })
            {
                let controller = active.controller.clone();
                let tx = rule_provider_tx.clone();
                let epoch = generation;
                rule_provider_inflight = Some(epoch);
                if thread::Builder::new()
                    .name("paw-rule-provider-read".into())
                    .spawn(move || {
                        let _ = tx.send((epoch, controller.rule_providers()));
                    })
                    .is_err()
                {
                    rule_provider_inflight = None;
                    fail_rule_provider_spawn(&mut s, epoch);
                    s.revision = s.revision.wrapping_add(1);
                }
            }
        }

        while let Ok(completion) = probe_rx.try_recv() {
            probe_inflight = probe_inflight.saturating_sub(1);
            change(snapshot, |s| {
                s.probe_busy = probe_inflight > 0;
                match completion {
                    ProbeCompletion::Single(epoch, target, status) => {
                        finish_proxy_probe(s, epoch, target, status)
                    }
                    ProbeCompletion::Group {
                        epoch,
                        run_id,
                        url,
                        index,
                        target,
                        status,
                    } => {
                        finish_group_probe(s, epoch, run_id, &url, index, &target, status);
                    }
                }
            });
            telemetry.expedite();
        }

        // The lock is held through the dispatch decision and thread creation. URL,
        // mode and session invalidation use the same lock and prevent later dispatches.
        // Count workers across runs, including late replies after cancellation.
        if let Some(active) = &session
            && probe_inflight < GROUP_PROBE_CONCURRENCY
            && !cancelled()
        {
            let mut s = snapshot.lock().expect("snapshot poisoned");
            while probe_inflight < GROUP_PROBE_CONCURRENCY && !cancelled() {
                let next = s.group_probe.as_ref().filter(|g| g.active).and_then(|g| {
                    let index = g.results.next;
                    g.results
                        .rows
                        .get(index)
                        .map(|(target, _)| (index, target.clone()))
                });
                let Some((index, target)) = next else {
                    break;
                };
                let valid = !cancelled()
                    && s.group_probe
                        .as_ref()
                        .is_some_and(|g| g.valid_target(&s, index, &target));
                if !valid {
                    if let Some(g) = &mut s.group_probe {
                        g.interrupt();
                    }
                    s.revision = s.revision.wrapping_add(1);
                    break;
                }
                let g = s.group_probe.as_mut().unwrap();
                let (epoch, run_id, url) =
                    (g.results.epoch, g.results.run_id, g.results.url.clone());
                if !g.results.begin(index) {
                    break;
                }
                let controller = active.controller.clone();
                let tx = probe_tx.clone();
                let requested = target.clone();
                let request_url = url.clone();
                let timeout_ms = control.probe_timeout_ms.load(Ordering::Acquire);
                if thread::Builder::new()
                    .name("paw-group-probe".into())
                    .spawn(move || {
                        let status = controller
                            .delay_with_timeout(
                                &requested.origin,
                                &requested.name,
                                &request_url,
                                timeout_ms,
                            )
                            .ok()
                            .filter(|ms| *ms > 0)
                            .map_or(ProxyProbeStatus::Unavailable, ProxyProbeStatus::Measured);
                        let _ = tx.send(ProbeCompletion::Group {
                            epoch,
                            run_id,
                            url: request_url,
                            index,
                            target: requested,
                            status,
                        });
                    })
                    .is_ok()
                {
                    probe_inflight += 1;
                    s.probe_busy = true;
                    s.revision = s.revision.wrapping_add(1);
                } else {
                    let g = s.group_probe.as_mut().unwrap();
                    g.results
                        .finish(epoch, run_id, index, &target, ProxyProbeStatus::Unavailable);
                    g.interrupt();
                    s.revision = s.revision.wrapping_add(1);
                    break;
                }
            }
        }

        if let Some(active) = &session
            && !cancelled()
        {
            telemetry.poll(&active.controller, generation, snapshot, cancelled);
        }
    }
    // Destruction (including tray/window quit) joins this worker. Attempt
    // exact restoration while the owned core still listens, never restore a
    // stale journal encountered at launch without a user action.
    drop(telemetry);
    proxy.restore_current(snapshot);
    change(snapshot, |s| {
        s.apply_reservation = None;
        s.applying_profile = None;
    });
}

fn release_apply(snapshot: &mut Snapshot, reservation: ApplyReservation) {
    if snapshot.apply_reservation == Some(reservation) {
        snapshot.apply_reservation = None;
    }
}

fn finish_apply(
    snapshot: &mut Snapshot,
    reservation: ApplyReservation,
    path: PathBuf,
    mode: Option<RoutingMode>,
    result: Result<(), ApplyError>,
) {
    snapshot.applying_profile = None;
    match result {
        Ok(()) => {
            snapshot.profile = Some(path);
            set_confirmed_mode(snapshot, mode);
            snapshot.inventory = None;
            snapshot.inventory_stale = false;
            snapshot.rules = None;
        }
        Err(error) => {
            if !error.rejected() {
                snapshot.profile = None;
                set_confirmed_mode(snapshot, None);
                snapshot.rules = None;
            }
            snapshot.action_error = Some(error.message());
        }
    }
    release_apply(snapshot, reservation);
}

fn begin_apply(
    snapshot: &mut Snapshot,
    reservation: ApplyReservation,
    generation: u64,
    has_session: bool,
    cancelled: bool,
    path: &std::path::Path,
) -> bool {
    if snapshot.apply_reservation != Some(reservation)
        || reservation.generation != generation
        || snapshot.probe_epoch != generation
        || !has_session
        || cancelled
        || !matches!(snapshot.engine, EngineStatus::Running { .. })
    {
        release_apply(snapshot, reservation);
        return false;
    }
    snapshot.applying_profile = Some(path.to_path_buf());
    // A close rejected while this apply was reserved must remain visible.
    if snapshot.action_error.as_deref() != Some(STALE_CONNECTION_CLOSE) {
        snapshot.action_error = None;
    }
    snapshot.diagnostics.clear();
    snapshot.revision = snapshot.revision.wrapping_add(1);
    true
}

fn retain_inventory(snapshot: &mut Snapshot, fresh: Option<Arc<Inventory>>) {
    snapshot.inventory_stale = fresh.is_none();
    if fresh.is_some() {
        snapshot.inventory = fresh;
    }
}

fn confirm_selected_route(
    snapshot: &mut Snapshot,
    group: &str,
    member: &str,
    fresh: Option<Inventory>,
) {
    let confirmed = fresh
        .as_ref()
        .and_then(|inventory| inventory.groups.get(group))
        .and_then(|proxy| proxy.now.as_deref())
        == Some(member);
    retain_inventory(snapshot, fresh.map(Arc::new));
    snapshot.action_error = (!confirmed).then(|| "Meow did not confirm the requested route".into());
}

fn set_confirmed_mode(snapshot: &mut Snapshot, mode: Option<RoutingMode>) {
    if snapshot.mode != mode {
        snapshot.selector_revision = snapshot
            .selector_revision
            .checked_add(1)
            .expect("selector revision exhausted");
        snapshot.mode = mode;
    }
}

fn dispatch_mode_change(
    snapshot: &Mutex<Snapshot>,
    set: impl FnOnce() -> (Option<RoutingMode>, Option<String>),
) {
    let (actual, error) = set();
    change(snapshot, |s| {
        if actual.is_some() {
            set_confirmed_mode(s, actual);
        }
        s.action_error = error;
    });
}

fn dispatch_owned_mode(
    snapshot: &Mutex<Snapshot>,
    generation: u64,
    epoch: u64,
    selector_revision: u64,
    requested: RoutingMode,
    cancelled: impl Fn() -> bool,
    set_and_read_back: impl FnOnce() -> Result<RoutingMode, ControllerError>,
) {
    let matches = |s: &Snapshot| {
        !cancelled()
            && epoch == generation
            && s.probe_epoch == epoch
            && s.selector_revision == selector_revision
            && matches!(s.engine, EngineStatus::Running { .. })
            && !s.apply_pending()
    };
    {
        let mut s = snapshot.lock().expect("snapshot poisoned");
        if !matches(&s) || s.inventory_stale || s.mode.is_none() {
            return;
        }
        s.inventory_stale = true;
        s.group_probe = None;
        s.action_error = None;
        s.revision = s.revision.wrapping_add(1);
    }
    let result = set_and_read_back();
    let mut s = snapshot.lock().expect("snapshot poisoned");
    if !matches(&s) {
        return;
    }
    match result {
        Ok(actual) => {
            set_confirmed_mode(&mut s, Some(actual));
            if actual != requested {
                s.action_error = Some("Meow did not confirm the requested routing mode".into());
            }
        }
        Err(error) => {
            // Keep the last confirmed selection unless a later read proves it changed.
            s.action_error = Some(error.to_string());
        }
    }
    s.revision = s.revision.wrapping_add(1);
}

// Admission is serialized with stop, quit and apply reservations. The owner
// worker retains the same session until the admitted controller call finishes;
// later reservations are handled before another queued command runs.
fn dispatch_route_selection(
    snapshot: &Mutex<Snapshot>,
    generation: u64,
    epoch: u64,
    selector_revision: u64,
    mode: RoutingMode,
    cancelled: impl Fn() -> bool,
    select: impl FnOnce() -> Result<(), ControllerError>,
) -> bool {
    let admitted = {
        let s = snapshot.lock().expect("snapshot poisoned");
        route_selection_current(&s, generation, epoch, selector_revision, mode, cancelled())
    };
    let error = if admitted {
        select().err().map(|e| e.to_string())
    } else {
        Some("Route selection is no longer available".into())
    };
    let mut s = snapshot.lock().expect("snapshot poisoned");
    // Do not publish an old call's result into a stopping or reserved session,
    // or report a rejected command against a different session.
    let same_session = !cancelled()
        && generation == epoch
        && s.probe_epoch == epoch
        && matches!(s.engine, EngineStatus::Running { .. })
        && !s.apply_pending();
    if same_session
        && (!admitted
            || route_selection_current(&s, generation, epoch, selector_revision, mode, false))
    {
        let confirmed_for_readback = admitted && error.is_none();
        s.action_error = error;
        s.revision = s.revision.wrapping_add(1);
        return confirmed_for_readback;
    }
    false
}

fn route_selection_current(
    snapshot: &Snapshot,
    generation: u64,
    epoch: u64,
    selector_revision: u64,
    mode: RoutingMode,
    cancelled: bool,
) -> bool {
    !cancelled
        && epoch == generation
        && snapshot.probe_epoch == epoch
        && snapshot.selector_revision == selector_revision
        && matches!(snapshot.engine, EngineStatus::Running { .. })
        && !snapshot.apply_pending()
        && !snapshot.inventory_stale
        && matches!(mode, RoutingMode::Rule | RoutingMode::Global)
        && snapshot.mode == Some(mode)
}

fn clear_connection_history(snapshot: &mut Snapshot) {
    snapshot.connection_sample_at = None;
    snapshot.connection_rates = Arc::default();
    snapshot.connection_direction_rates = Arc::default();
    close_matching::expire(snapshot);
    snapshot.connection_history = ConnectionHistory {
        generation: snapshot.probe_epoch,
        ..ConnectionHistory::default()
    };
}

const RULE_PROVIDER_REFRESH_BUSY: &str =
    "Rule refresh is still running or unconfirmed. Check Rule sets before applying.";

fn clear_rule_provider_state(snapshot: &mut Snapshot) {
    clear_rule_provider_read_state(snapshot);
    snapshot.rule_provider_refresh = RuleProviderRefresh::Idle;
}

fn clear_rule_provider_read_state(snapshot: &mut Snapshot) {
    snapshot.rule_providers = None;
    snapshot.rule_provider_error = None;
    snapshot.rule_provider_pending = false;
}

fn begin_rule_provider_read(snapshot: &mut Snapshot, epoch: u64) -> bool {
    if epoch != snapshot.probe_epoch
        || !matches!(snapshot.engine, EngineStatus::Running { .. })
        || snapshot.rule_provider_pending
        || rule_provider_refresh::is_active(snapshot)
    {
        return false;
    }
    snapshot.rule_provider_pending = true;
    snapshot.rule_provider_error = None;
    true
}

fn release_rule_provider_read(inflight: &mut Option<u64>, epoch: u64) -> bool {
    if *inflight != Some(epoch) {
        return false;
    }
    *inflight = None;
    true
}

fn fail_rule_provider_spawn(snapshot: &mut Snapshot, epoch: u64) {
    if epoch == snapshot.probe_epoch && snapshot.rule_provider_pending {
        snapshot.rule_provider_pending = false;
        snapshot.rule_provider_error = Some("Could not start rule provider read".into());
    }
}

fn finish_rule_provider_read(
    snapshot: &mut Snapshot,
    epoch: u64,
    result: Result<BTreeMap<String, RuleProviderStatus>, ControllerError>,
) {
    if epoch != snapshot.probe_epoch
        || !matches!(snapshot.engine, EngineStatus::Running { .. })
        || !snapshot.rule_provider_pending
    {
        return;
    }
    snapshot.rule_provider_pending = false;
    match result {
        Ok(providers) => {
            snapshot.rule_providers = Some(Arc::new(providers));
            snapshot.rule_provider_error = None;
        }
        Err(error) => {
            snapshot.rule_provider_error = Some(format!("Could not read rule providers: {error}"));
        }
    }
}

fn finish_provider_refresh(
    snapshot: &mut Snapshot,
    result: Result<(), crate::engine::controller::ControllerError>,
) {
    snapshot.refreshing_provider = None;
    snapshot.provider_error = result.err().map(|error| match error {
        crate::engine::controller::ControllerError::Unreachable => {
            PROVIDER_REFRESH_UNCERTAIN.into()
        }
        error => format!("Provider refresh failed: {error}"),
    });
}

fn apply_group_probe_action(
    s: &mut Snapshot,
    receipt: GroupProbeReceipt,
    action: GroupProbeAction,
) -> bool {
    let Some(group) = &s.group_probe else {
        return false;
    };
    if receipt != group.receipt()
        || receipt.epoch != s.probe_epoch
        || receipt.run_id != s.group_run_id
        || group.mode != s.mode
        || !matches!(s.engine, EngineStatus::Running { .. })
        || s.apply_pending()
    {
        return false;
    }
    match action {
        GroupProbeAction::Cancel if group.active => interrupt_group_probe(s),
        GroupProbeAction::Clear if !group.active => s.group_probe = None,
        _ => return false,
    }
    true
}

fn interrupt_group_probe(s: &mut Snapshot) {
    if let Some(g) = &mut s.group_probe
        && g.active
    {
        g.interrupt();
    }
}

fn finish_group_probe(
    s: &mut Snapshot,
    epoch: u64,
    run_id: u64,
    url: &url::Url,
    index: usize,
    target: &ProxyProbeTarget,
    status: ProxyProbeStatus,
) {
    let valid = s.group_probe.as_ref().is_some_and(|g| {
        g.results.epoch == epoch
            && g.results.run_id == run_id
            && &g.results.url == url
            && g.valid_target(s, index, target)
    });
    if valid {
        let g = s.group_probe.as_mut().unwrap();
        if g.results.finish(epoch, run_id, index, target, status)
            && g.results.settled == g.results.rows.len()
        {
            g.active = false;
        }
    } else if let Some(g) = &mut s.group_probe
        && g.results.epoch == epoch
        && g.results.run_id == run_id
        && g.active
    {
        g.interrupt();
    }
}

fn finish_proxy_probe(
    snapshot: &mut Snapshot,
    epoch: u64,
    target: ProxyProbeTarget,
    status: ProxyProbeStatus,
) {
    if epoch == snapshot.probe_epoch {
        snapshot
            .probes
            .finish(target, status, snapshot.group_run_id);
    }
}

fn clear_telemetry(snapshot: &Mutex<Snapshot>, generation: u64, engine: EngineStatus) {
    change(snapshot, |s| {
        s.engine = engine;
        s.apply_reservation = None;
        s.applying_profile = None;
        s.probe_epoch = generation;
        s.probes = ProxyProbeResults::default();
        s.group_probe = None;
        s.unlock.reset();
        s.inventory = None;
        s.inventory_stale = false;
        s.refreshing_provider = None;
        s.provider_error = None;
        s.provider_batch = None;
        s.provider_refresh_uncertain = false;
        set_confirmed_mode(s, None);
        s.rules = None;
        clear_rule_provider_state(s);
        s.logs = None;
        s.connections = None;
        clear_connection_history(s);
        s.traffic = None;
        s.memory = None;
        s.core_version = None;
        s.started_at = None;
        s.enhanced_active = false;
        s.runtime_config = None;
        s.traffic_history = TrafficHistory::default();
        s.last_update = None;
    });
}

fn change(snapshot: &Mutex<Snapshot>, apply: impl FnOnce(&mut Snapshot)) {
    let mut snapshot = snapshot.lock().expect("snapshot poisoned");
    apply(&mut snapshot);
    snapshot.revision = snapshot.revision.wrapping_add(1);
}

fn load_profile(path: &std::path::Path) -> io::Result<Profile> {
    let file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            "Select a regular YAML file",
        ));
    }
    let mut source = String::new();
    file.take(MAX_PROFILE_BYTES as u64 + 1)
        .read_to_string(&mut source)?;
    Profile::parse(&source).map_err(Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn port_conflict_status_requires_the_owned_bind_receipt() {
        let blocked = start_failure(&Error::new(ErrorKind::AddrInUse, MixedPortConflict(7890)));
        assert!(matches!(
            blocked,
            EngineStatus::MixedPortInUse { port: 7890 }
        ));
        let unrelated = start_failure(&Error::new(ErrorKind::AddrInUse, "other address failed"));
        assert!(
            matches!(unrelated, EngineStatus::Error(message) if message == "other address failed")
        );
    }

    #[test]
    fn route_selection_rejects_changed_session_or_mode() {
        let mut snapshot = Snapshot {
            engine: EngineStatus::Running { mixed_port: 1234 },
            probe_epoch: 7,
            mode: Some(RoutingMode::Global),
            ..Default::default()
        };
        assert!(route_selection_current(
            &snapshot,
            7,
            7,
            0,
            RoutingMode::Global,
            false
        ));
        assert!(!route_selection_current(
            &snapshot,
            8,
            7,
            0,
            RoutingMode::Global,
            false
        ));
        snapshot.probe_epoch = 8;
        assert!(!route_selection_current(
            &snapshot,
            7,
            7,
            0,
            RoutingMode::Global,
            false
        ));
        snapshot.probe_epoch = 7;
        snapshot.mode = Some(RoutingMode::Direct);
        assert!(!route_selection_current(
            &snapshot,
            7,
            7,
            0,
            RoutingMode::Global,
            false
        ));
        assert!(!route_selection_current(
            &snapshot,
            7,
            7,
            0,
            RoutingMode::Direct,
            false
        ));
        snapshot.mode = None;
        assert!(!route_selection_current(
            &snapshot,
            7,
            7,
            0,
            RoutingMode::Global,
            false
        ));
        snapshot.mode = Some(RoutingMode::Rule);
        assert!(route_selection_current(
            &snapshot,
            7,
            7,
            0,
            RoutingMode::Rule,
            false
        ));
        snapshot.inventory_stale = true;
        assert!(!route_selection_current(
            &snapshot,
            7,
            7,
            0,
            RoutingMode::Rule,
            false
        ));
        snapshot.inventory_stale = false;
        assert!(!route_selection_current(
            &snapshot,
            7,
            7,
            0,
            RoutingMode::Rule,
            true
        ));
        snapshot.engine = EngineStatus::Stopped;
        assert!(!route_selection_current(
            &snapshot,
            7,
            7,
            0,
            RoutingMode::Rule,
            false
        ));
    }

    fn apply_test_desktop(capacity: usize) -> (Desktop, Receiver<Command>) {
        let (command, receiver) = mpsc::sync_channel(capacity);
        let desktop = Desktop {
            command,
            snapshot: Arc::new(Mutex::new(Snapshot {
                engine: EngineStatus::Running { mixed_port: 1234 },
                profile: Some(PathBuf::from("a.yaml")),
                probe_epoch: 7,
                ..Default::default()
            })),
            stop: Arc::new(AtomicBool::new(false)),
            quit: Arc::new(AtomicBool::new(false)),
            next_mixed_port: Arc::new(AtomicU16::new(0)),
            probe_timeout_ms: Arc::new(AtomicU32::new(2_000)),
            enhance: Arc::default(),
            worker: None,
        };
        (desktop, receiver)
    }

    #[derive(Default)]
    struct FakeRouteController {
        selections: Vec<(String, String)>,
        modes: Vec<RoutingMode>,
    }

    // Feed the real command queue through the same dispatch functions as the
    // owner loop, with an in-memory controller and no sockets or core process.
    fn dispatch_fake_route_command(
        desktop: &Desktop,
        receiver: &Receiver<Command>,
        generation: u64,
        controller: &mut FakeRouteController,
    ) {
        match receiver.try_recv().expect("queued route command") {
            Command::SetMode(mode) => dispatch_mode_change(&desktop.snapshot, || {
                controller.modes.push(mode);
                (Some(mode), None)
            }),
            Command::Select {
                epoch,
                selector_revision,
                mode,
                group,
                member,
            } => {
                dispatch_route_selection(
                    &desktop.snapshot,
                    generation,
                    epoch,
                    selector_revision,
                    mode,
                    || false,
                    || {
                        controller.selections.push((group, member));
                        Ok(())
                    },
                );
            }
            _ => panic!("expected route command"),
        }
    }

    #[test]
    fn route_confirmation_never_substitutes_the_requested_member() {
        fn inventory_with(member: &str) -> Inventory {
            let mut inventory = Inventory::default();
            inventory.groups.insert(
                "Proxy".into(),
                serde_json::from_value(serde_json::json!({"type": "Selector", "now": member}))
                    .unwrap(),
            );
            inventory
        }

        let mut state = Snapshot::default();
        confirm_selected_route(&mut state, "Proxy", "new", Some(inventory_with("old")));
        assert_eq!(
            state.inventory.as_ref().unwrap().groups["Proxy"]
                .now
                .as_deref(),
            Some("old")
        );
        assert!(state.action_error.is_some());
        confirm_selected_route(&mut state, "Proxy", "new", None);
        assert!(state.inventory_stale);
        assert_eq!(
            state.inventory.as_ref().unwrap().groups["Proxy"]
                .now
                .as_deref(),
            Some("old")
        );
        confirm_selected_route(&mut state, "Proxy", "new", Some(inventory_with("new")));
        assert_eq!(
            state.inventory.as_ref().unwrap().groups["Proxy"]
                .now
                .as_deref(),
            Some("new")
        );
        assert!(!state.inventory_stale && state.action_error.is_none());
    }

    #[test]
    fn mode_switch_requires_current_receipt_and_readback() {
        let (desktop, receiver) = apply_test_desktop(8);
        desktop.snapshot.lock().unwrap().mode = Some(RoutingMode::Rule);
        desktop.set_owned_mode(6, 0, RoutingMode::Global).unwrap();
        let mut calls = 0;
        let mut run = |reported| {
            let Command::SetOwnedMode {
                epoch,
                selector_revision,
                requested,
            } = receiver.recv().unwrap()
            else {
                panic!("expected a fenced mode request");
            };
            dispatch_owned_mode(
                &desktop.snapshot,
                7,
                epoch,
                selector_revision,
                requested,
                || false,
                || {
                    calls += 1;
                    reported
                },
            );
        };
        run(Ok(RoutingMode::Global));
        assert_eq!(desktop.snapshot().mode, Some(RoutingMode::Rule));
        desktop.set_owned_mode(7, 0, RoutingMode::Global).unwrap();
        run(Ok(RoutingMode::Direct));
        assert_eq!(calls, 1);
        let current = desktop.snapshot();
        assert_eq!(current.mode, Some(RoutingMode::Direct));
        assert_eq!(current.selector_revision, 1);
        assert!(current.action_error.is_some());
    }

    #[test]
    fn queued_selection_cannot_survive_mode_aba_and_valid_modes_dispatch() {
        let (desktop, receiver) = apply_test_desktop(8);
        desktop.snapshot.lock().unwrap().mode = Some(RoutingMode::Rule);
        let old = desktop.snapshot();
        let mut controller = FakeRouteController::default();
        desktop.set_mode(RoutingMode::Direct).unwrap();
        desktop.set_mode(RoutingMode::Rule).unwrap();
        desktop
            .select(
                old.probe_epoch,
                old.selector_revision,
                RoutingMode::Rule,
                "G".into(),
                "old".into(),
            )
            .unwrap();
        for _ in 0..3 {
            dispatch_fake_route_command(&desktop, &receiver, 7, &mut controller);
        }
        assert_eq!(controller.modes, [RoutingMode::Direct, RoutingMode::Rule]);
        assert!(controller.selections.is_empty());
        let current = desktop.snapshot();
        assert_eq!(current.selector_revision, old.selector_revision + 2);
        assert!(current.action_error.is_some());
        desktop
            .select(
                7,
                current.selector_revision,
                RoutingMode::Rule,
                "G".into(),
                "rule".into(),
            )
            .unwrap();
        dispatch_fake_route_command(&desktop, &receiver, 7, &mut controller);
        desktop.set_mode(RoutingMode::Global).unwrap();
        dispatch_fake_route_command(&desktop, &receiver, 7, &mut controller);
        let current = desktop.snapshot();
        desktop
            .select(
                7,
                current.selector_revision,
                RoutingMode::Global,
                "GLOBAL".into(),
                "global".into(),
            )
            .unwrap();
        dispatch_fake_route_command(&desktop, &receiver, 7, &mut controller);
        assert_eq!(
            controller.selections,
            [
                ("G".into(), "rule".into()),
                ("GLOBAL".into(), "global".into())
            ]
        );
        desktop.set_mode(RoutingMode::Direct).unwrap();
        dispatch_fake_route_command(&desktop, &receiver, 7, &mut controller);
        let direct = desktop.snapshot();
        desktop
            .select(
                7,
                direct.selector_revision,
                RoutingMode::Direct,
                "G".into(),
                "direct".into(),
            )
            .unwrap();
        dispatch_fake_route_command(&desktop, &receiver, 7, &mut controller);
        assert_eq!(controller.selections.len(), 2);
    }

    #[test]
    fn queued_selection_observes_reserved_apply_and_epoch() {
        let (desktop, receiver) = apply_test_desktop(8);
        desktop.snapshot.lock().unwrap().mode = Some(RoutingMode::Rule);
        let old = desktop.snapshot();
        let mut controller = FakeRouteController::default();
        desktop
            .select(
                7,
                old.selector_revision,
                RoutingMode::Rule,
                "G".into(),
                "pending".into(),
            )
            .unwrap();
        desktop.apply_profile("b.yaml".into()).unwrap();
        let pending = desktop.snapshot();
        assert!(pending.apply_pending());
        assert!(pending.applying_profile.is_none());
        dispatch_fake_route_command(&desktop, &receiver, 7, &mut controller);
        assert!(controller.selections.is_empty());
        let (_, reservation) = queued_apply(&receiver);
        release_apply(&mut desktop.snapshot.lock().unwrap(), reservation);
        assert!(!desktop.snapshot().apply_pending());
        desktop
            .select(
                7,
                old.selector_revision,
                RoutingMode::Rule,
                "G".into(),
                "old epoch".into(),
            )
            .unwrap();
        desktop.snapshot.lock().unwrap().probe_epoch = 8;
        dispatch_fake_route_command(&desktop, &receiver, 8, &mut controller);
        assert!(controller.selections.is_empty());
    }

    #[test]
    fn delayed_selection_does_not_block_snapshot_stop_or_apply_admission() {
        // The controller stays blocked until after the other thread reports
        // admission. A timeout still releases it so a regression cannot hang.
        for action in ["apply", "stop", "new session"] {
            let (desktop, receiver) = apply_test_desktop(8);
            let desktop = Arc::new(desktop);
            {
                let mut s = desktop.snapshot.lock().unwrap();
                s.mode = Some(RoutingMode::Rule);
                s.action_error = Some("current state".into());
            }
            desktop
                .select(7, 0, RoutingMode::Rule, "G".into(), "node".into())
                .unwrap();
            let (started_tx, started_rx) = mpsc::channel();
            let (release_tx, release_rx) = mpsc::channel();
            let worker_desktop = Arc::clone(&desktop);
            let worker = thread::spawn(move || {
                let Command::Select {
                    epoch,
                    selector_revision,
                    mode,
                    ..
                } = receiver.recv().unwrap()
                else {
                    panic!("expected queued selection");
                };
                dispatch_route_selection(
                    &worker_desktop.snapshot,
                    7,
                    epoch,
                    selector_revision,
                    mode,
                    || {
                        worker_desktop.stop.load(Ordering::Acquire)
                            || worker_desktop.quit.load(Ordering::Acquire)
                    },
                    || {
                        started_tx.send(()).unwrap();
                        release_rx.recv().unwrap();
                        Err(ControllerError::Unreachable)
                    },
                );
                receiver
            });
            started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
            let (done_tx, done_rx) = mpsc::channel();
            let action_desktop = Arc::clone(&desktop);
            let admission = thread::spawn(move || {
                assert_eq!(action_desktop.snapshot().probe_epoch, 7);
                match action {
                    "apply" => action_desktop.apply_profile("b.yaml".into()).unwrap(),
                    "stop" => action_desktop.stop(),
                    "new session" => {
                        change(&action_desktop.snapshot, |s| s.probe_epoch = 8);
                    }
                    _ => unreachable!(),
                }
                done_tx.send(()).unwrap();
            });
            let completed_while_delayed = done_rx.recv_timeout(Duration::from_secs(2)).is_ok();
            release_tx.send(()).unwrap();
            admission.join().unwrap();
            let receiver = worker.join().unwrap();
            assert!(
                completed_while_delayed,
                "{action} blocked on controller I/O"
            );
            let snapshot = desktop.snapshot();
            assert_eq!(snapshot.action_error.as_deref(), Some("current state"));
            if action == "apply" {
                assert!(snapshot.apply_pending());
                let _ = queued_apply(&receiver);
            } else if action == "stop" {
                assert!(desktop.stop.load(Ordering::Acquire));
            } else {
                assert_eq!(snapshot.probe_epoch, 8);
            }
        }
    }

    fn queued_apply(receiver: &Receiver<Command>) -> (ProfileInput, ApplyReservation) {
        match receiver.try_recv().expect("queued apply") {
            Command::ApplyProfile(input, reservation) => (input, reservation),
            _ => panic!("expected apply command"),
        }
    }

    #[test]
    fn apply_reservation_blocks_rapid_local_and_subscription_commands() {
        let (desktop, receiver) = apply_test_desktop(8);
        let id = "0123456789abcdef0123456789abcdef".parse().unwrap();
        desktop.apply_profile("b.yaml".into()).unwrap();
        assert_eq!(
            desktop.apply_profile("c.yaml".into()).unwrap_err().kind(),
            ErrorKind::WouldBlock
        );
        assert_eq!(
            desktop
                .apply_subscription(SubscriptionStore::new("subscriptions".into()), id)
                .unwrap_err()
                .kind(),
            ErrorKind::WouldBlock
        );
        let pending = desktop.snapshot();
        assert_eq!(pending.profile, Some("a.yaml".into()));
        assert!(pending.applying_profile.is_none());
        let (input, reservation) = queued_apply(&receiver);
        assert_eq!(input.key(), PathBuf::from("b.yaml"));
        assert!(matches!(
            receiver.try_recv(),
            Err(mpsc::TryRecvError::Empty)
        ));

        {
            let mut s = desktop.snapshot.lock().unwrap();
            assert!(begin_apply(
                &mut s,
                reservation,
                7,
                true,
                false,
                &input.key()
            ));
            assert_eq!(s.applying_profile, Some("b.yaml".into()));
        }
        assert_eq!(
            desktop.apply_profile("c.yaml".into()).unwrap_err().kind(),
            ErrorKind::WouldBlock
        );
        {
            let mut s = desktop.snapshot.lock().unwrap();
            finish_apply(&mut s, reservation, input.key(), None, Ok(()));
        }
        assert_eq!(desktop.snapshot().profile, Some("b.yaml".into()));
        desktop
            .apply_subscription(SubscriptionStore::new("subscriptions".into()), id)
            .unwrap();
        assert_eq!(
            desktop.apply_profile("c.yaml".into()).unwrap_err().kind(),
            ErrorKind::WouldBlock
        );
        assert!(matches!(
            queued_apply(&receiver).0,
            ProfileInput::Subscription { .. }
        ));
        assert!(matches!(
            receiver.try_recv(),
            Err(mpsc::TryRecvError::Empty)
        ));
    }

    #[test]
    fn apply_failure_and_enqueue_errors_release_reservation() {
        let (desktop, receiver) = apply_test_desktop(1);
        desktop.apply_profile("b.yaml".into()).unwrap();
        let (input, reservation) = queued_apply(&receiver);
        {
            let mut s = desktop.snapshot.lock().unwrap();
            assert!(begin_apply(
                &mut s,
                reservation,
                7,
                true,
                false,
                &input.key()
            ));
            finish_apply(
                &mut s,
                reservation,
                input.key(),
                None,
                Err(ApplyError::Prepare(Error::other("invalid profile"))),
            );
            assert_eq!(s.profile, Some("a.yaml".into()));
            assert!(s.applying_profile.is_none());
            assert_eq!(s.action_error.as_deref(), Some("invalid profile"));
        }
        desktop.read_rules().unwrap();
        assert_eq!(
            desktop.apply_profile("c.yaml".into()).unwrap_err().kind(),
            ErrorKind::WouldBlock
        );
        assert!(desktop.snapshot().apply_reservation.is_none());
        assert!(matches!(receiver.try_recv(), Ok(Command::ReadRules)));
        desktop.apply_profile("c.yaml".into()).unwrap();
        let (_, reservation) = queued_apply(&receiver);
        release_apply(&mut desktop.snapshot.lock().unwrap(), reservation);
        drop(receiver);
        assert_eq!(
            desktop.apply_profile("d.yaml".into()).unwrap_err().kind(),
            ErrorKind::BrokenPipe
        );
        assert!(desktop.snapshot().apply_reservation.is_none());
    }

    #[test]
    fn stale_stopped_and_cancelled_applies_cannot_keep_or_steal_reservations() {
        let (desktop, receiver) = apply_test_desktop(8);
        desktop.apply_profile("b.yaml".into()).unwrap();
        let (input, old) = queued_apply(&receiver);
        {
            let mut s = desktop.snapshot.lock().unwrap();
            assert!(!begin_apply(&mut s, old, 8, true, false, &input.key()));
            assert!(s.apply_reservation.is_none());
        }
        desktop.apply_profile("c.yaml".into()).unwrap();
        let (input, current) = queued_apply(&receiver);
        {
            let mut s = desktop.snapshot.lock().unwrap();
            assert!(!begin_apply(&mut s, old, 7, true, false, &input.key()));
            assert_eq!(s.apply_reservation, Some(current));
            assert!(!begin_apply(&mut s, current, 7, false, false, &input.key()));
            assert!(s.apply_reservation.is_none());
        }
        desktop.apply_profile("d.yaml".into()).unwrap();
        let (input, current) = queued_apply(&receiver);
        {
            let mut s = desktop.snapshot.lock().unwrap();
            assert!(!begin_apply(&mut s, current, 7, true, true, &input.key()));
            assert!(s.apply_reservation.is_none());
            s.engine = EngineStatus::Stopped;
        }
        assert_eq!(
            desktop.apply_profile("e.yaml".into()).unwrap_err().kind(),
            ErrorKind::NotConnected
        );
        {
            let mut s = desktop.snapshot.lock().unwrap();
            s.engine = EngineStatus::Running { mixed_port: 1234 };
        }
        desktop.apply_profile("f.yaml".into()).unwrap();
        let (input, stopped) = queued_apply(&receiver);
        desktop.stop();
        assert!(desktop.snapshot().apply_reservation.is_none());
        assert!(!begin_apply(
            &mut desktop.snapshot.lock().unwrap(),
            stopped,
            7,
            true,
            true,
            &input.key()
        ));
        assert_eq!(
            desktop.apply_profile("g.yaml".into()).unwrap_err().kind(),
            ErrorKind::NotConnected
        );

        let (desktop, _receiver) = apply_test_desktop(8);
        desktop.apply_profile("b.yaml".into()).unwrap();
        clear_telemetry(&desktop.snapshot, 8, EngineStatus::Error("exited".into()));
        assert!(desktop.snapshot().apply_reservation.is_none());
        assert_eq!(
            desktop.apply_profile("c.yaml".into()).unwrap_err().kind(),
            ErrorKind::NotConnected
        );

        let (desktop, _receiver) = apply_test_desktop(8);
        desktop.apply_profile("b.yaml".into()).unwrap();
        let snapshot = Arc::clone(&desktop.snapshot);
        drop(desktop);
        assert!(snapshot.lock().unwrap().apply_reservation.is_none());
    }

    fn connection(id: &str, host: &str) -> Connection {
        Connection {
            id: id.into(),
            metadata: crate::engine::controller::Metadata {
                host: host.into(),
                ..Default::default()
            },
            chains: vec!["proxy".into()],
            rule: "rule".into(),
            ..Default::default()
        }
    }

    #[test]
    fn connection_close_is_fenced_by_apply_reservation_and_generation() {
        let (desktop, receiver) = apply_test_desktop(8);
        change(&desktop.snapshot, |s| {
            s.connections = Some(Arc::new(vec![connection("reused", "old")]));
        });
        let painted_epoch = desktop.snapshot().probe_epoch;
        desktop
            .close_connection(painted_epoch, "reused".into())
            .unwrap();
        let (queued_epoch, queued_id) = match receiver.try_recv().unwrap() {
            Command::CloseConnection { epoch, id } => (epoch, id),
            _ => panic!("expected close"),
        };

        desktop.apply_profile("b.yaml".into()).unwrap();
        let (input, reservation) = queued_apply(&receiver);
        assert!(desktop.snapshot().applying_profile.is_none());
        assert!(
            !desktop
                .snapshot()
                .can_close_connection(painted_epoch, "reused")
        );
        assert_eq!(
            desktop
                .close_connection(painted_epoch, "reused".into())
                .unwrap_err()
                .kind(),
            ErrorKind::WouldBlock
        );
        execute_connection_close(
            &desktop.snapshot,
            queued_epoch,
            painted_epoch,
            true,
            (&desktop.stop, &desktop.quit),
            &queued_id,
            || panic!("reserved apply must fence queued close"),
        );
        assert_eq!(
            desktop.snapshot().action_error.as_deref(),
            Some(STALE_CONNECTION_CLOSE)
        );

        {
            let mut s = desktop.snapshot.lock().unwrap();
            assert!(begin_apply(
                &mut s,
                reservation,
                painted_epoch,
                true,
                false,
                &input.key()
            ));
            assert_eq!(s.action_error.as_deref(), Some(STALE_CONNECTION_CLOSE));
            s.probe_epoch += 1;
            s.connections = None;
            finish_apply(&mut s, reservation, input.key(), None, Ok(()));
            s.connections = Some(Arc::new(vec![connection("reused", "new")]));
        }
        assert_eq!(
            desktop
                .close_connection(painted_epoch, "reused".into())
                .unwrap_err()
                .kind(),
            ErrorKind::WouldBlock
        );
        execute_connection_close(
            &desktop.snapshot,
            queued_epoch,
            painted_epoch + 1,
            true,
            (&desktop.stop, &desktop.quit),
            &queued_id,
            || panic!("old close must not touch reused ID"),
        );
        assert_eq!(
            desktop.snapshot().action_error.as_deref(),
            Some(STALE_CONNECTION_CLOSE)
        );
        let mut closed = Vec::new();
        desktop
            .close_connection(painted_epoch + 1, "reused".into())
            .unwrap();
        let Command::CloseConnection { epoch, id } = receiver.try_recv().unwrap() else {
            panic!("expected close")
        };
        execute_connection_close(
            &desktop.snapshot,
            epoch,
            painted_epoch + 1,
            true,
            (&desktop.stop, &desktop.quit),
            &id,
            || {
                closed.push(id.clone());
                Ok(())
            },
        );
        assert_eq!(closed, ["reused"]);
        assert_eq!(desktop.snapshot().action_error, None);
    }

    #[test]
    fn connection_close_rechecks_membership_and_stop_at_execution() {
        let (desktop, receiver) = apply_test_desktop(8);
        change(&desktop.snapshot, |s| {
            s.connections = Some(Arc::new(vec![connection("id", "host")]))
        });
        desktop.close_connection(7, "id".into()).unwrap();
        let Command::CloseConnection { epoch, id } = receiver.try_recv().unwrap() else {
            panic!("expected close")
        };
        change(&desktop.snapshot, |s| {
            s.connections = Some(Arc::new(vec![]))
        });
        execute_connection_close(
            &desktop.snapshot,
            epoch,
            7,
            true,
            (&desktop.stop, &desktop.quit),
            &id,
            || panic!("removed row must not close"),
        );
        assert_eq!(
            desktop.snapshot().action_error.as_deref(),
            Some(STALE_CONNECTION_CLOSE)
        );
        assert!(desktop.close_connection(7, id.clone()).is_err());
        change(&desktop.snapshot, |s| {
            s.connections = Some(Arc::new(vec![connection("id", "host")]))
        });
        desktop.stop();
        assert!(desktop.close_connection(7, id.clone()).is_err());
        execute_connection_close(
            &desktop.snapshot,
            epoch,
            7,
            true,
            (&desktop.stop, &desktop.quit),
            &id,
            || panic!("stopped session must not close"),
        );
        assert_eq!(
            desktop.snapshot().action_error.as_deref(),
            Some(STALE_CONNECTION_CLOSE)
        );
    }

    #[test]
    fn delayed_connection_close_does_not_block_snapshot_apply_or_stop_admission() {
        let (desktop, receiver) = apply_test_desktop(8);
        let desktop = Arc::new(desktop);
        change(&desktop.snapshot, |s| {
            s.connections = Some(Arc::new(vec![connection("id", "host")]))
        });
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let worker_desktop = Arc::clone(&desktop);
        let worker = thread::spawn(move || {
            execute_connection_close(
                &worker_desktop.snapshot,
                7,
                7,
                true,
                (&worker_desktop.stop, &worker_desktop.quit),
                "id",
                || {
                    entered_tx.send(()).unwrap();
                    release_rx.recv_timeout(Duration::from_secs(3)).unwrap();
                    Ok(())
                },
            );
        });
        entered_rx.recv_timeout(Duration::from_secs(1)).unwrap();
        let admission_desktop = Arc::clone(&desktop);
        let admission = thread::spawn(move || {
            let snapshot = admission_desktop.snapshot();
            let apply = admission_desktop.apply_profile("b.yaml".into());
            let stale_after_apply = admission_desktop.close_connection(7, "id".into());
            admission_desktop.stop();
            let stale_after_stop = admission_desktop.close_connection(7, "id".into());
            done_tx
                .send((snapshot, apply, stale_after_apply, stale_after_stop))
                .unwrap();
        });
        // Always unblock the stub, even when a regression makes admission time out.
        let result = done_rx.recv_timeout(Duration::from_secs(1));
        release_tx.send(()).unwrap();
        worker.join().unwrap();
        admission.join().unwrap();
        let (snapshot, apply, stale_after_apply, stale_after_stop) =
            result.expect("snapshot and admission must finish while DELETE is delayed");
        assert_eq!(snapshot.probe_epoch, 7);
        assert!(apply.is_ok());
        assert_eq!(stale_after_apply.unwrap_err().kind(), ErrorKind::WouldBlock);
        assert_eq!(stale_after_stop.unwrap_err().kind(), ErrorKind::WouldBlock);
        assert!(desktop.stop.load(Ordering::Acquire));
        assert!(desktop.snapshot().apply_reservation.is_none());
        let _ = queued_apply(&receiver);
    }

    fn connection_sample(history: &mut ConnectionHistory, rows: Vec<Connection>) {
        history.record(Some(&Arc::new(rows)));
    }

    #[test]
    fn connection_history_uses_last_successful_sample_and_metadata() {
        let mut history = ConnectionHistory::default();
        connection_sample(
            &mut history,
            vec![connection("a", "old"), connection("b", "b")],
        );
        history.record(None);
        assert_eq!(history.recent().len(), 0);
        connection_sample(
            &mut history,
            vec![connection("a", "latest"), connection("b", "b")],
        );
        connection_sample(&mut history, vec![connection("b", "b")]);
        let closed = history.recent().collect::<Vec<_>>();
        assert_eq!(closed.len(), 1);
        assert_eq!(closed[0].id, "a");
        assert_eq!(closed[0].metadata.host, "latest");
        assert_eq!(closed[0].chains, ["proxy"]);
        assert_eq!(closed[0].rule, "rule");
        connection_sample(&mut history, vec![connection("b", "b")]);
        assert_eq!(history.recent().len(), 1);
        connection_sample(&mut history, vec![]);
        assert_eq!(
            history.recent().map(|c| c.id.as_str()).collect::<Vec<_>>(),
            ["b", "a"]
        );
    }

    #[test]
    fn connection_history_deduplicates_ids_and_allows_reuse() {
        let mut history = ConnectionHistory::default();
        connection_sample(
            &mut history,
            vec![
                connection("", "unknown"),
                connection("a", "first"),
                connection("a", "last"),
                connection("b", "b"),
            ],
        );
        connection_sample(
            &mut history,
            vec![connection("b", "first"), connection("b", "last")],
        );
        assert_eq!(
            history
                .recent()
                .map(|c| (&*c.id, &*c.metadata.host))
                .collect::<Vec<_>>(),
            [("a", "last")]
        );
        connection_sample(&mut history, vec![connection("a", "reused")]);
        connection_sample(&mut history, vec![]);
        assert_eq!(
            history
                .recent()
                .map(|c| (&*c.id, &*c.metadata.host))
                .collect::<Vec<_>>(),
            [("a", "reused"), ("b", "last"), ("a", "last")]
        );
    }

    #[test]
    fn connection_history_is_bounded_and_has_deterministic_batch_order() {
        let mut history = ConnectionHistory::default();
        let count = CLOSED_CONNECTION_LIMIT + 3;
        connection_sample(
            &mut history,
            (0..count)
                .rev()
                .map(|i| connection(&format!("{i:04}"), "host"))
                .collect(),
        );
        connection_sample(&mut history, vec![]);
        let ids = history.recent().map(|c| c.id.as_str()).collect::<Vec<_>>();
        assert_eq!(ids.len(), CLOSED_CONNECTION_LIMIT);
        assert_eq!(ids[0], format!("{:04}", count - 1));
        assert_eq!(ids[CLOSED_CONNECTION_LIMIT - 1], "0003");
        history.clear_closed();
        assert_eq!(history.recent().len(), 0);
    }

    #[test]
    fn closed_keys_survive_new_closures_and_distinguish_reused_ids() {
        let mut history = ConnectionHistory::default();
        connection_sample(&mut history, vec![connection("a", "original")]);
        connection_sample(&mut history, vec![]);
        let captured = history.clone();
        let original_key = captured.recent_keyed().next().unwrap().0;

        connection_sample(
            &mut history,
            vec![connection("a", "reused"), connection("b", "other")],
        );
        connection_sample(&mut history, vec![]);
        let rows = history.recent_keyed().collect::<Vec<_>>();
        assert_eq!(
            rows.iter().map(|(_, c)| c.id.as_str()).collect::<Vec<_>>(),
            ["b", "a", "a"]
        );
        assert_eq!(rows[2].0, original_key);
        assert_ne!(rows[1].0, original_key);
        assert_ne!(rows[0].0, rows[1].0);
        assert_eq!(captured.recent_keyed().next().unwrap().0, original_key);
        assert_eq!(rows[2].1.metadata.host, "original");
        assert_eq!(rows[1].1.metadata.host, "reused");
    }

    #[test]
    fn closed_keys_remain_stable_until_truncated() {
        let mut history = ConnectionHistory::default();
        connection_sample(&mut history, vec![connection("old", "old")]);
        connection_sample(&mut history, vec![]);
        let old_key = history.recent_keyed().next().unwrap().0;
        connection_sample(
            &mut history,
            (0..CLOSED_CONNECTION_LIMIT - 1)
                .map(|i| connection(&format!("{i:03}"), "host"))
                .collect(),
        );
        connection_sample(&mut history, vec![]);
        assert_eq!(history.recent_keyed().len(), CLOSED_CONNECTION_LIMIT);
        assert_eq!(history.recent_keyed().last().unwrap().0, old_key);
        let retained_key = history.recent_keyed().next().unwrap().0;
        connection_sample(&mut history, vec![connection("new", "new")]);
        connection_sample(&mut history, vec![]);
        assert_eq!(history.recent_keyed().len(), CLOSED_CONNECTION_LIMIT);
        assert!(!history.recent_keyed().any(|(key, _)| key == old_key));
        assert!(history.recent_keyed().any(|(key, _)| key == retained_key));
    }

    #[test]
    fn closed_keys_change_on_session_reset_and_baseline_is_cleared() {
        let mut snapshot = Snapshot {
            probe_epoch: 1,
            ..Snapshot::default()
        };
        clear_connection_history(&mut snapshot);
        connection_sample(
            &mut snapshot.connection_history,
            vec![connection("a", "old")],
        );
        connection_sample(&mut snapshot.connection_history, vec![]);
        let old_key = snapshot.connection_history.recent_keyed().next().unwrap().0;
        connection_sample(
            &mut snapshot.connection_history,
            vec![connection("live", "live")],
        );

        let snapshot = Mutex::new(snapshot);
        clear_telemetry(&snapshot, 2, EngineStatus::Stopped);
        let mut snapshot = snapshot.lock().unwrap();
        assert_eq!(snapshot.connection_history.recent_keyed().len(), 0);
        connection_sample(
            &mut snapshot.connection_history,
            vec![connection("a", "new")],
        );
        assert_eq!(snapshot.connection_history.recent_keyed().len(), 0);
        connection_sample(&mut snapshot.connection_history, vec![]);
        let (new_key, row) = snapshot.connection_history.recent_keyed().next().unwrap();
        assert_eq!(row.id, "a");
        assert_ne!(new_key, old_key);
    }

    #[test]
    fn clearing_telemetry_discards_connection_history_and_baseline() {
        let mut snapshot = Snapshot::default();
        connection_sample(
            &mut snapshot.connection_history,
            vec![connection("closed", "c"), connection("live", "l")],
        );
        connection_sample(
            &mut snapshot.connection_history,
            vec![connection("live", "l")],
        );
        snapshot.connections = Some(Arc::new(vec![connection("live", "l")]));
        let snapshot = Mutex::new(snapshot);
        clear_telemetry(&snapshot, 2, EngineStatus::Stopped);
        let mut snapshot = snapshot.lock().unwrap();
        assert!(snapshot.connections.is_none());
        assert_eq!(snapshot.connection_history.recent().len(), 0);
        connection_sample(&mut snapshot.connection_history, vec![]);
        assert_eq!(snapshot.connection_history.recent().len(), 0);
    }

    #[test]
    fn profile_generation_reset_discards_history_without_changing_active_list() {
        let mut snapshot = Snapshot::default();
        connection_sample(
            &mut snapshot.connection_history,
            vec![connection("old", "old"), connection("live", "live")],
        );
        connection_sample(
            &mut snapshot.connection_history,
            vec![connection("live", "live")],
        );
        let active = Arc::new(vec![connection("live", "live")]);
        snapshot.connections = Some(Arc::clone(&active));
        clear_connection_history(&mut snapshot);
        assert!(Arc::ptr_eq(snapshot.connections.as_ref().unwrap(), &active));
        assert_eq!(snapshot.connection_history.recent().len(), 0);
        connection_sample(&mut snapshot.connection_history, vec![]);
        assert_eq!(snapshot.connection_history.recent().len(), 0);
    }

    #[test]
    fn rule_provider_reads_keep_unknown_empty_errors_and_sessions_distinct() {
        let mut snapshot = Snapshot {
            engine: EngineStatus::Running { mixed_port: 1234 },
            probe_epoch: 7,
            inventory: Some(Arc::new(Inventory::default())),
            rules: Some(Arc::new(Vec::new())),
            action_error: Some("other action".into()),
            provider_error: Some("proxy provider".into()),
            ..Default::default()
        };
        assert!(snapshot.rule_providers.is_none());
        assert!(begin_rule_provider_read(&mut snapshot, 7));
        finish_rule_provider_read(&mut snapshot, 7, Err(ControllerError::Status(404)));
        assert!(!snapshot.rule_provider_pending);
        assert!(snapshot.rule_providers.is_none());
        assert_eq!(
            snapshot.rule_provider_error.as_deref(),
            Some("Could not read rule providers: Controller returned HTTP 404")
        );
        assert!(begin_rule_provider_read(&mut snapshot, 7));
        finish_rule_provider_read(&mut snapshot, 7, Ok(BTreeMap::new()));
        let empty = Arc::clone(snapshot.rule_providers.as_ref().unwrap());
        assert!(empty.is_empty());
        assert!(snapshot.rule_provider_error.is_none());
        assert!(begin_rule_provider_read(&mut snapshot, 7));
        finish_rule_provider_read(&mut snapshot, 7, Err(ControllerError::InvalidResponse));
        assert!(Arc::ptr_eq(
            &empty,
            snapshot.rule_providers.as_ref().unwrap()
        ));
        assert_eq!(snapshot.action_error.as_deref(), Some("other action"));
        assert_eq!(snapshot.provider_error.as_deref(), Some("proxy provider"));
        assert!(snapshot.inventory.is_some());
        assert!(snapshot.rules.is_some());

        let snapshot = Mutex::new(snapshot);
        clear_telemetry(&snapshot, 8, EngineStatus::Stopped);
        let mut state = snapshot.lock().unwrap();
        assert!(state.rule_providers.is_none());
        assert!(state.rule_provider_error.is_none());
        finish_rule_provider_read(&mut state, 7, Ok(BTreeMap::new()));
        finish_rule_provider_read(&mut state, 7, Err(ControllerError::Status(503)));
        assert!(state.rule_providers.is_none());
        assert!(state.rule_provider_error.is_none());
        state.engine = EngineStatus::Stopped;
        finish_rule_provider_read(&mut state, 8, Ok(BTreeMap::new()));
        assert!(state.rule_providers.is_none());
    }

    #[test]
    fn rule_provider_pending_deduplicates_and_retains_last_good_on_failure() {
        let providers = Arc::new(BTreeMap::new());
        let mut snapshot = Snapshot {
            engine: EngineStatus::Running { mixed_port: 1234 },
            probe_epoch: 7,
            rule_providers: Some(Arc::clone(&providers)),
            rule_provider_error: Some("previous failure".into()),
            ..Default::default()
        };
        assert!(begin_rule_provider_read(&mut snapshot, 7));
        assert!(snapshot.rule_provider_pending);
        assert!(snapshot.rule_provider_error.is_none());
        assert!(!begin_rule_provider_read(&mut snapshot, 7));
        assert!(snapshot.rule_provider_pending);
        assert!(snapshot.rule_provider_error.is_none());
        finish_rule_provider_read(&mut snapshot, 7, Err(ControllerError::InvalidResponse));
        assert!(!snapshot.rule_provider_pending);
        assert!(snapshot.rule_provider_error.is_some());
        assert!(Arc::ptr_eq(
            &providers,
            snapshot.rule_providers.as_ref().unwrap()
        ));
        assert!(begin_rule_provider_read(&mut snapshot, 7));
        assert!(snapshot.rule_provider_error.is_none());
        finish_rule_provider_read(&mut snapshot, 7, Ok(BTreeMap::new()));
        assert!(!snapshot.rule_provider_pending);
        assert!(snapshot.rule_provider_error.is_none());
    }

    #[test]
    fn old_rule_provider_completion_cannot_cancel_new_profile_request() {
        let mut snapshot = Snapshot {
            engine: EngineStatus::Running { mixed_port: 1234 },
            probe_epoch: 7,
            ..Default::default()
        };
        assert!(begin_rule_provider_read(&mut snapshot, 7));
        let mut inflight = Some(7);
        clear_rule_provider_state(&mut snapshot);
        snapshot.probe_epoch = 8;
        assert!(begin_rule_provider_read(&mut snapshot, 8));
        assert!(!begin_rule_provider_read(&mut snapshot, 8));
        assert_eq!(inflight, Some(7)); // The new request waits for the sole worker.
        assert!(release_rule_provider_read(&mut inflight, 7));
        finish_rule_provider_read(&mut snapshot, 7, Err(ControllerError::Status(503)));
        assert!(snapshot.rule_provider_pending);
        assert!(snapshot.rule_provider_error.is_none());
        assert!(snapshot.rule_providers.is_none());
        assert_eq!(inflight, None);
        inflight = Some(8);
        assert!(!release_rule_provider_read(&mut inflight, 7));
        assert_eq!(inflight, Some(8));
        assert!(release_rule_provider_read(&mut inflight, 8));
        finish_rule_provider_read(&mut snapshot, 8, Ok(BTreeMap::new()));
        assert!(!snapshot.rule_provider_pending);
        assert!(snapshot.rule_providers.is_some());
    }

    #[test]
    fn rule_provider_spawn_failure_and_stop_clear_only_current_pending() {
        let providers = Arc::new(BTreeMap::new());
        let mut snapshot = Snapshot {
            engine: EngineStatus::Running { mixed_port: 1234 },
            probe_epoch: 8,
            rule_providers: Some(Arc::clone(&providers)),
            ..Default::default()
        };
        assert!(begin_rule_provider_read(&mut snapshot, 8));
        fail_rule_provider_spawn(&mut snapshot, 7);
        assert!(snapshot.rule_provider_pending);
        fail_rule_provider_spawn(&mut snapshot, 8);
        assert!(!snapshot.rule_provider_pending);
        assert_eq!(
            snapshot.rule_provider_error.as_deref(),
            Some("Could not start rule provider read")
        );
        assert!(Arc::ptr_eq(
            &providers,
            snapshot.rule_providers.as_ref().unwrap()
        ));
        assert!(begin_rule_provider_read(&mut snapshot, 8));

        let (command, _receiver) = mpsc::sync_channel(1);
        let desktop = Desktop {
            command,
            snapshot: Arc::new(Mutex::new(snapshot)),
            stop: Arc::new(AtomicBool::new(false)),
            quit: Arc::new(AtomicBool::new(false)),
            next_mixed_port: Arc::new(AtomicU16::new(0)),
            probe_timeout_ms: Arc::new(AtomicU32::new(2_000)),
            enhance: Arc::default(),
            worker: None,
        };
        desktop.stop();
        let mut state = desktop.snapshot.lock().unwrap();
        assert!(!state.rule_provider_pending);
        assert!(state.rule_providers.is_none());
        assert!(state.rule_provider_error.is_none());
        finish_rule_provider_read(&mut state, 8, Ok(BTreeMap::new()));
        assert!(state.rule_providers.is_none());
        assert!(!state.rule_provider_pending);
    }

    #[test]
    fn group_targets_are_ordered_deduplicated_and_skip_ambiguous_members() {
        use crate::engine::controller::{Node, Proxy};
        let mut inventory = Inventory::default();
        let group = |members: &[&str]| Proxy {
            all: Some(members.iter().map(|s| (*s).to_owned()).collect()),
            ..Default::default()
        };
        inventory.groups.insert(
            "root".into(),
            group(&["a", "nested", "a", "ambiguous", "collision", "missing", "b"]),
        );
        inventory
            .groups
            .insert("nested".into(), group(&["b", "root", "a"]));
        inventory.groups.insert("collision".into(), group(&["c"]));
        for (name, origin) in [
            ("a", Origin::Local),
            ("b", Origin::Provider("P".into())),
            ("c", Origin::Local),
            ("ambiguous", Origin::Local),
            ("ambiguous", Origin::Provider("P".into())),
            ("collision", Origin::Local),
        ] {
            inventory.nodes.push(Node {
                name: name.into(),
                origin,
                proxy: Proxy::default(),
            });
        }
        assert_eq!(
            group_probe_targets(&inventory, "root").unwrap(),
            vec![
                ProxyProbeTarget {
                    name: "a".into(),
                    origin: Origin::Local
                },
                ProxyProbeTarget {
                    name: "nested".into(),
                    origin: Origin::Local
                },
                ProxyProbeTarget {
                    name: "b".into(),
                    origin: Origin::Provider("P".into())
                },
            ]
        );
        assert_eq!(
            group_probe_targets(&inventory, "absent"),
            Err(GroupProbePreparationError::MissingGroup)
        );
    }

    #[test]
    fn large_groups_dispatch_all_direct_members_in_bounded_waves() {
        use crate::engine::controller::{Node, Proxy};
        let mut inventory = Inventory::default();
        let names: Vec<_> = (0..300).map(|i| format!("n{i}")).collect();
        inventory.groups.insert(
            "root".into(),
            Proxy {
                all: Some(names.clone()),
                ..Default::default()
            },
        );
        inventory.nodes = names
            .into_iter()
            .map(|name| Node {
                name,
                origin: Origin::Local,
                proxy: Proxy::default(),
            })
            .collect();
        let targets = group_probe_targets(&inventory, "root").unwrap();
        assert_eq!(targets.len(), 300);
        let mut results = GroupProbeResults::new(
            1,
            1,
            parse_probe_url("https://example.test/").unwrap(),
            targets.clone(),
        )
        .unwrap();
        for i in 0..GROUP_PROBE_CONCURRENCY {
            assert!(results.begin(i));
        }
        assert!(!results.begin(GROUP_PROBE_CONCURRENCY));
        assert!(results.finish(1, 1, 3, &targets[3], ProxyProbeStatus::Measured(1)));
        assert!(results.begin(GROUP_PROBE_CONCURRENCY));
    }

    #[test]
    fn group_results_reject_stale_or_mismatched_completions() {
        let target = ProxyProbeTarget {
            name: "a".into(),
            origin: Origin::Local,
        };
        let other = ProxyProbeTarget {
            name: "b".into(),
            origin: Origin::Local,
        };
        let url = parse_probe_url("https://example.invalid/").unwrap();
        assert!(
            GroupProbeResults::new(4, 1, url.clone(), vec![target.clone(), target.clone()])
                .is_none()
        );
        let mut results =
            GroupProbeResults::new(4, 2, url.clone(), vec![target.clone(), other.clone()]).unwrap();
        assert!(results.begin(0));
        assert!(results.begin(1));
        assert!(!results.finish(3, 2, 0, &target, ProxyProbeStatus::Measured(10)));
        assert!(!results.finish(4, 1, 0, &target, ProxyProbeStatus::Measured(10)));
        assert!(!results.finish(4, 2, 0, &other, ProxyProbeStatus::Measured(10)));
        assert!(!results.finish(4, 2, 0, &target, ProxyProbeStatus::Running));
        assert!(results.finish(4, 2, 0, &target, ProxyProbeStatus::Measured(10)));
        assert!(!results.begin(0));
        assert!(!results.begin(1));
        assert!(results.finish(4, 2, 1, &other, ProxyProbeStatus::Unavailable));
        assert_eq!(results.url, url);
        assert_eq!(results.rows()[0].1, Some(ProxyProbeStatus::Measured(10)));
        assert_eq!(results.rows()[1].1, Some(ProxyProbeStatus::Unavailable));
    }

    #[test]
    fn comparison_fixture_rejects_stale_context_and_completes_sequentially() {
        use crate::engine::controller::{Node, Proxy};
        let a = ProxyProbeTarget {
            name: "a".into(),
            origin: Origin::Provider("provider".into()),
        };
        let b = ProxyProbeTarget {
            name: "b".into(),
            origin: Origin::Local,
        };
        let url = parse_probe_url("https://example.invalid/check").unwrap();
        let mut inventory = Inventory::default();
        inventory.groups.insert(
            "group".into(),
            Proxy {
                all: Some(vec!["a".into(), "b".into()]),
                ..Default::default()
            },
        );
        for target in [&a, &b] {
            inventory.nodes.push(Node {
                name: target.name.clone(),
                origin: target.origin.clone(),
                proxy: Proxy::default(),
            });
        }
        let mut s = Snapshot {
            probe_epoch: 7,
            group_run_id: 42,
            mode: Some(RoutingMode::Rule),
            inventory: Some(Arc::new(inventory)),
            ..Default::default()
        };
        let results =
            GroupProbeResults::new(7, 42, url.clone(), vec![a.clone(), b.clone()]).unwrap();
        s.group_probe = Some(GroupComparison {
            group: "group".into(),
            results,
            active: true,
            interrupted: false,
            mode: s.mode,
        });
        assert!(s.group_probe.as_ref().unwrap().valid_target(&s, 0, &a));
        assert!(
            !s.group_probe
                .as_ref()
                .unwrap()
                .is_current_completed(&s, "group", Some(&url))
        );
        assert!(s.group_probe.as_mut().unwrap().results.begin(0));
        finish_group_probe(&mut s, 7, 41, &url, 0, &a, ProxyProbeStatus::Measured(1));
        assert!(s.group_probe.as_ref().unwrap().active);
        finish_group_probe(&mut s, 7, 42, &url, 0, &a, ProxyProbeStatus::Measured(15));
        assert!(s.group_probe.as_mut().unwrap().results.begin(1));
        finish_group_probe(&mut s, 7, 42, &url, 1, &b, ProxyProbeStatus::Unavailable);
        let g = s.group_probe.as_ref().unwrap();
        assert!(!g.active && !g.interrupted);
        assert_eq!(g.results.rows()[0].1, Some(ProxyProbeStatus::Measured(15)));
        assert_eq!(g.results.rows()[1].1, Some(ProxyProbeStatus::Unavailable));
        assert!(g.is_current_completed(&s, "group", Some(&url)));
        assert!(!g.is_current_completed(&s, "other", Some(&url)));
        assert!(!g.is_current_completed(&s, "group", None));
        let other_url = parse_probe_url("https://example.invalid/other").unwrap();
        assert!(!g.is_current_completed(&s, "group", Some(&other_url)));
        let mut stale = s.clone();
        stale.probe_epoch += 1;
        assert!(!g.is_current_completed(&stale, "group", Some(&url)));
        stale = s.clone();
        stale.group_run_id += 1;
        assert!(!g.is_current_completed(&stale, "group", Some(&url)));
        stale = s.clone();
        stale.mode = Some(RoutingMode::Direct);
        assert!(!g.is_current_completed(&stale, "group", Some(&url)));
        let mut interrupted = g.clone();
        interrupted.interrupted = true;
        assert!(!interrupted.is_current_completed(&s, "group", Some(&url)));

        for change in 0..5 {
            let results = GroupProbeResults::new(7, 43, url.clone(), vec![a.clone()]).unwrap();
            s.group_probe = Some(GroupComparison {
                group: "group".into(),
                results,
                active: true,
                interrupted: false,
                mode: Some(RoutingMode::Rule),
            });
            s.probe_epoch = 7;
            s.group_run_id = 43;
            s.mode = Some(RoutingMode::Rule);
            let mut inventory = Inventory::default();
            inventory.nodes.push(Node {
                name: a.name.clone(),
                origin: a.origin.clone(),
                proxy: Proxy::default(),
            });
            s.inventory = Some(Arc::new(inventory));
            assert!(s.group_probe.as_mut().unwrap().results.begin(0));
            let mut completion_url = url.clone();
            match change {
                0 => interrupt_group_probe(&mut s),
                1 => s.probe_epoch += 1,
                2 => s.mode = Some(RoutingMode::Direct),
                3 => Arc::make_mut(s.inventory.as_mut().unwrap()).nodes[0].origin = Origin::Local,
                _ => completion_url = parse_probe_url("https://example.invalid/other").unwrap(),
            }
            finish_group_probe(
                &mut s,
                7,
                43,
                &completion_url,
                0,
                &a,
                ProxyProbeStatus::Measured(99),
            );
            let g = s.group_probe.as_ref().unwrap();
            assert!(!g.active && g.interrupted);
            assert_eq!(g.results.rows()[0].1, None);
        }
    }

    #[test]
    fn group_comparison_actions_match_run_and_preserve_other_measurements() {
        use GroupProbeAction::{Cancel, Clear};
        let url = parse_probe_url("https://127.0.0.1:1234/compare").unwrap();
        let target = ProxyProbeTarget {
            name: "fixture node".into(),
            origin: Origin::Local,
        };
        let comparison = |group: &str, epoch, run_id| GroupComparison {
            group: group.to_owned(),
            results: GroupProbeResults::new(epoch, run_id, url.clone(), vec![target.clone()])
                .unwrap(),
            active: true,
            interrupted: false,
            mode: Some(RoutingMode::Rule),
        };
        let mut snapshot = Snapshot {
            engine: EngineStatus::Running { mixed_port: 7890 },
            probe_epoch: 7,
            group_run_id: 42,
            mode: Some(RoutingMode::Rule),
            group_probe: Some(comparison("first", 7, 42)),
            ..Default::default()
        };
        snapshot.probes.begin(url.clone(), target.clone());
        finish_proxy_probe(
            &mut snapshot,
            7,
            target.clone(),
            ProxyProbeStatus::Measured(16),
        );
        let first = snapshot.group_probe.as_ref().unwrap().receipt();
        assert!(!apply_group_probe_action(&mut snapshot, first, Clear));

        // A queued click cannot affect a newer comparison on a different group
        // in the same engine, or one stale against the next engine generation.
        snapshot.group_run_id = 43;
        snapshot.group_probe = Some(comparison("second", 7, 43));
        let second = snapshot.group_probe.as_ref().unwrap().receipt();
        assert!(!apply_group_probe_action(&mut snapshot, first, Cancel));
        assert!(!apply_group_probe_action(&mut snapshot, first, Clear));
        snapshot.probe_epoch = 8;
        assert!(!apply_group_probe_action(&mut snapshot, second, Cancel));
        snapshot.probe_epoch = 7;
        snapshot.mode = Some(RoutingMode::Direct);
        assert!(!apply_group_probe_action(&mut snapshot, second, Cancel));
        snapshot.mode = Some(RoutingMode::Rule);

        assert!(snapshot.group_probe.as_mut().unwrap().results.begin(0));
        assert!(apply_group_probe_action(&mut snapshot, second, Cancel));
        assert!(!apply_group_probe_action(&mut snapshot, second, Cancel));
        assert!(snapshot.group_probe.as_ref().unwrap().interrupted);
        assert!(apply_group_probe_action(&mut snapshot, second, Clear));
        finish_group_probe(
            &mut snapshot,
            7,
            43,
            &url,
            0,
            &target,
            ProxyProbeStatus::Measured(99),
        );
        assert!(snapshot.group_probe.is_none());
        assert!(!apply_group_probe_action(&mut snapshot, second, Clear));
        assert_eq!(
            snapshot.probes.status(&url, &target),
            Some(ProxyProbeStatus::Measured(16))
        );

        // Clearing a completed result also removes its Delay-sort override.
        snapshot.group_run_id = 44;
        let mut done = comparison("second", 7, 44);
        assert!(done.results.begin(0));
        assert!(
            done.results
                .finish(7, 44, 0, &target, ProxyProbeStatus::Measured(20))
        );
        done.active = false;
        let receipt = done.receipt();
        assert!(done.is_current_completed(&snapshot, "second", Some(&url)));
        snapshot.group_probe = Some(done);
        assert!(!apply_group_probe_action(&mut snapshot, second, Clear));
        assert!(apply_group_probe_action(&mut snapshot, receipt, Clear));
        assert!(snapshot.group_probe.is_none());
    }

    #[test]
    fn proxy_probe_rejects_ambiguous_targets_and_stale_completions() {
        use crate::engine::controller::{Node, Proxy};
        let node = |origin| Node {
            origin,
            name: "Example".into(),
            proxy: Proxy::default(),
        };
        let mut inventory = Inventory::default();
        inventory.nodes.push(node(Origin::Provider("One".into())));
        let origin = unique_proxy(&inventory, "Example").unwrap();
        inventory.nodes.push(node(Origin::Provider("Two".into())));
        assert!(unique_proxy(&inventory, "Example").is_none());
        inventory.nodes.pop();
        inventory.groups.insert("Example".into(), Proxy::default());
        assert!(unique_proxy(&inventory, "Example").is_none());

        let target = ProxyProbeTarget {
            origin,
            name: "Example".into(),
        };
        let url = parse_probe_url("https://example.invalid/ping").unwrap();
        let mut s = Snapshot {
            probe_epoch: 12,
            ..Default::default()
        };
        s.probes.begin(url.clone(), target.clone());
        finish_proxy_probe(&mut s, 11, target.clone(), ProxyProbeStatus::Measured(10));
        assert_eq!(
            s.probes.status(&url, &target),
            Some(ProxyProbeStatus::Running)
        );
        finish_proxy_probe(&mut s, 12, target.clone(), ProxyProbeStatus::Measured(20));
        assert_eq!(
            s.probes.status(&url, &target),
            Some(ProxyProbeStatus::Measured(20))
        );
    }

    #[test]
    fn probe_display_status_respects_cross_source_recency_and_exact_target() {
        let url = parse_probe_url("https://example.invalid/check").unwrap();
        let target = ProxyProbeTarget {
            name: "node".into(),
            origin: Origin::Local,
        };
        let mut probes = ProxyProbeResults::default();
        probes.begin(url.clone(), target.clone());
        probes.finish(target.clone(), ProxyProbeStatus::Unavailable, 3);
        let mut group = GroupProbeResults::new(1, 4, url.clone(), vec![target.clone()]).unwrap();
        assert!(group.begin(0));
        assert!(group.finish(1, 4, 0, &target, ProxyProbeStatus::Measured(25)));
        let result =
            |probes: &ProxyProbeResults| probes.display_status(&url, &target, Some(&group));
        assert_eq!(
            result(&probes),
            Some((ProxyProbeSource::Comparison, ProxyProbeStatus::Measured(25)))
        );
        probes.begin(url.clone(), target.clone());
        assert_eq!(
            result(&probes),
            Some((ProxyProbeSource::Single, ProxyProbeStatus::Running))
        );
        probes.finish(target.clone(), ProxyProbeStatus::Unavailable, 4);
        assert_eq!(
            result(&probes),
            Some((ProxyProbeSource::Single, ProxyProbeStatus::Unavailable))
        );
        let mut changed = target.clone();
        changed.origin = Origin::Provider("other".into());
        assert_eq!(probes.display_status(&url, &changed, Some(&group)), None);
        let other = parse_probe_url("https://example.invalid/other").unwrap();
        assert_eq!(probes.display_status(&other, &target, Some(&group)), None);
    }

    #[test]
    fn probe_results_are_bounded_by_recency_and_bound_to_the_test_url() {
        let first_url = parse_probe_url("https://example.invalid/a").unwrap();
        let second_url = parse_probe_url("https://example.invalid/b").unwrap();
        let target = |i: usize| ProxyProbeTarget {
            name: format!("Node {i}"),
            origin: Origin::Provider("Provider".into()),
        };
        let mut results = ProxyProbeResults::default();
        for i in 0..PROBE_RESULT_LIMIT {
            results.begin(first_url.clone(), target(i));
            results.finish(target(i), ProxyProbeStatus::Measured(20), 0);
        }
        results.begin(first_url.clone(), target(0));
        results.finish(target(0), ProxyProbeStatus::Unavailable, 0);
        results.begin(first_url.clone(), target(PROBE_RESULT_LIMIT));
        assert!(results.is_running());
        assert_eq!(
            results.status(&first_url, &target(0)),
            Some(ProxyProbeStatus::Unavailable)
        );
        assert_eq!(results.status(&second_url, &target(0)), None);
        results.finish(target(PROBE_RESULT_LIMIT), ProxyProbeStatus::Measured(5), 0);
        assert!(!results.is_running());
        assert_eq!(results.settled.len(), PROBE_RESULT_LIMIT);
        assert_eq!(results.status(&first_url, &target(1)), None);
        assert_eq!(
            results.status(&first_url, &target(0)),
            Some(ProxyProbeStatus::Unavailable)
        );
        results.begin(second_url.clone(), target(2));
        assert_eq!(results.status(&first_url, &target(0)), None);
        assert_eq!(results.status(&second_url, &target(0)), None);
        assert_eq!(
            results.status(&second_url, &target(2)),
            Some(ProxyProbeStatus::Running)
        );
    }

    #[test]
    fn probe_urls_are_explicit_https_without_credentials_or_fragments() {
        assert!(parse_probe_url(" https://127.0.0.1:1234/check?x=1 ").is_some());
        for value in [
            "",
            "example.invalid",
            "http://127.0.0.1",
            "https:example.invalid",
            "https://a:b@example.invalid",
            "https://@example.invalid",
            "https://example.invalid/#x",
        ] {
            assert!(parse_probe_url(value).is_none(), "accepted {value}");
        }
    }

    #[test]
    fn provider_outage_blocks_identity_resolution_and_recovery_restores_it() {
        use crate::engine::controller::{Node, Proxy};
        let mut inventory = Inventory::default();
        inventory.groups.insert(
            "G".into(),
            Proxy {
                all: Some(vec!["A".into()]),
                ..Default::default()
            },
        );
        inventory.nodes.push(Node {
            name: "A".into(),
            origin: Origin::Local,
            proxy: Proxy::default(),
        });
        let target = ProxyProbeTarget {
            name: "A".into(),
            origin: Origin::Local,
        };
        let mut snapshot = Snapshot {
            inventory: Some(Arc::new(inventory)),
            probe_epoch: 1,
            group_run_id: 1,
            ..Default::default()
        };
        let results = GroupProbeResults::new(
            1,
            1,
            parse_probe_url("https://example.invalid/").unwrap(),
            vec![target.clone()],
        )
        .unwrap();
        snapshot.group_probe = Some(GroupComparison {
            group: "G".into(),
            results,
            active: true,
            interrupted: false,
            mode: None,
        });
        assert!(
            snapshot
                .group_probe
                .as_ref()
                .unwrap()
                .valid_target(&snapshot, 0, &target)
        );
        Arc::make_mut(snapshot.inventory.as_mut().unwrap()).provider_error = Some("503".into());
        let degraded = snapshot.inventory.as_ref().unwrap();
        assert_eq!(unique_proxy(degraded, "A"), None);
        assert_eq!(
            group_probe_targets(degraded, "G"),
            Err(GroupProbePreparationError::ProviderUnavailable)
        );
        assert!(
            !snapshot
                .group_probe
                .as_ref()
                .unwrap()
                .valid_target(&snapshot, 0, &target)
        );
        let mut recovered = (**degraded).clone();
        recovered.provider_error = None;
        retain_inventory(&mut snapshot, Some(Arc::new(recovered)));
        assert_eq!(
            unique_proxy(snapshot.inventory.as_ref().unwrap(), "A"),
            Some(Origin::Local)
        );
        assert_eq!(
            group_probe_targets(snapshot.inventory.as_ref().unwrap(), "G").unwrap(),
            vec![target.clone()]
        );
        assert!(
            snapshot
                .group_probe
                .as_ref()
                .unwrap()
                .valid_target(&snapshot, 0, &target)
        );
        retain_inventory(&mut snapshot, None);
        assert!(snapshot.inventory_stale);
        assert!(
            !snapshot
                .group_probe
                .as_ref()
                .unwrap()
                .valid_target(&snapshot, 0, &target)
        );
        retain_inventory(&mut snapshot, Some(Arc::new(Inventory::default())));
        assert!(!snapshot.inventory_stale);
    }

    #[test]
    fn provider_batch_targets_are_bounded_fresh_and_http_only() {
        use crate::engine::controller::ProviderStatus;
        let status = |vehicle: &str| ProviderStatus {
            vehicle_type: vehicle.into(),
            updated_at: None,
            subscription_info: None,
        };
        let mut s = Snapshot {
            engine: EngineStatus::Running { mixed_port: 1234 },
            probe_epoch: 8,
            inventory: Some(Arc::new(Inventory::default())),
            ..Default::default()
        };
        assert!(provider_session_ready(&s, 8));
        assert!(!provider_session_ready(&s, 9));
        assert!(provider_refresh_targets(&s, None).is_none());
        let inventory = Arc::make_mut(s.inventory.as_mut().unwrap());
        inventory.providers.insert("local".into(), status("File"));
        inventory.providers.insert("http".into(), status("hTtP"));
        assert_eq!(provider_refresh_targets(&s, None).unwrap(), ["http"]);
        assert!(provider_refresh_targets(&s, Some("local".into())).is_none());
        s.inventory_stale = true;
        assert!(provider_refresh_targets(&s, None).is_none());
        s.inventory_stale = false;
        let inventory = Arc::make_mut(s.inventory.as_mut().unwrap());
        for i in 0..MAX_PROVIDER_REFRESH_BATCH {
            inventory
                .providers
                .insert(format!("Http {i}"), status("HTTP"));
        }
        assert!(provider_refresh_targets(&s, None).is_none());
        assert_eq!(
            provider_refresh_targets(&s, Some("http".into())).unwrap(),
            ["http"]
        );
        Arc::make_mut(s.inventory.as_mut().unwrap()).provider_error = Some("test".into());
        assert!(provider_refresh_targets(&s, None).is_none());
    }

    #[test]
    fn failed_provider_refresh_and_lost_sample_preserve_last_inventory() {
        let mut snapshot = Snapshot {
            inventory: Some(Arc::new(Inventory::default())),
            refreshing_provider: Some("one".into()),
            ..Default::default()
        };
        let before = Arc::clone(snapshot.inventory.as_ref().unwrap());
        finish_provider_refresh(
            &mut snapshot,
            Err(crate::engine::controller::ControllerError::Status(503)),
        );
        retain_inventory(&mut snapshot, None);
        assert!(Arc::ptr_eq(&before, snapshot.inventory.as_ref().unwrap()));
        assert!(snapshot.refreshing_provider.is_none());
        assert!(snapshot.provider_error.as_deref().unwrap().contains("503"));
        finish_provider_refresh(
            &mut snapshot,
            Err(crate::engine::controller::ControllerError::Unreachable),
        );
        assert!(
            snapshot
                .provider_error
                .as_deref()
                .unwrap()
                .contains("unknown")
        );
        snapshot.action_error = Some("unrelated error".into());
        finish_provider_refresh(&mut snapshot, Ok(()));
        assert!(snapshot.provider_error.is_none());
        assert_eq!(snapshot.action_error.as_deref(), Some("unrelated error"));
    }

    #[test]
    fn log_history_is_bounded_and_newest_first() {
        let history = LogHistory::default();
        for i in 0..LOG_CAPACITY + 3 {
            history.push(LogEntry {
                time: String::new(),
                level: "info".into(),
                message: i.to_string(),
            });
        }
        let snapshot = history.snapshot();
        assert_eq!(snapshot.total_pushed, LOG_CAPACITY as u64 + 3);
        assert_eq!(snapshot.entries.len(), LOG_CAPACITY);
        assert_eq!(snapshot.entries[0].message, (LOG_CAPACITY + 2).to_string());
        assert_eq!(snapshot.entries[LOG_CAPACITY - 1].message, "3");
        history.clear();
        history.push(snapshot.entries[0].clone());
        let next = history.snapshot();
        assert_eq!(next.clear_generation, snapshot.clear_generation + 1);
        assert_eq!(next.total_pushed, snapshot.total_pushed + 1);
        assert_eq!(next.entries, [snapshot.entries[0].clone()]);
    }

    fn wait_for_log_state(history: &LogHistory, state: LogStreamState) {
        wait_for_log_state_until(history, state, Instant::now() + Duration::from_secs(8));
    }

    fn wait_for_log_state_until(history: &LogHistory, state: LogStreamState, deadline: Instant) {
        while history.state() != state {
            assert!(
                Instant::now() < deadline,
                "expected {state:?}, got {:?}",
                history.state()
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn log_retry_requires_current_exhausted_session_and_history() {
        let history = LogHistory::default();
        history.push(LogEntry {
            time: "now".into(),
            level: "info".into(),
            message: "kept".into(),
        });
        history.set_state(LogStreamState::Unavailable);
        let mut snapshot = Snapshot {
            engine: EngineStatus::Running { mixed_port: 1234 },
            probe_epoch: 7,
            logs: Some(history.clone()),
            ..Snapshot::default()
        };
        assert!(log_retry_eligible(&snapshot, 7, 7, &history));
        assert!(!log_retry_eligible(&snapshot, 8, 7, &history));
        assert!(!log_retry_eligible(&snapshot, 7, 6, &history));
        let other = LogHistory::default();
        other.set_state(LogStreamState::Unavailable);
        assert!(!log_retry_eligible(&snapshot, 7, 7, &other));
        snapshot.applying_profile = Some("other.yaml".into());
        assert!(!log_retry_eligible(&snapshot, 7, 7, &history));
        snapshot.applying_profile = None;
        history.set_state(LogStreamState::Unsupported);
        assert!(!log_retry_eligible(&snapshot, 7, 7, &history));
        history.set_state(LogStreamState::Connected);
        assert!(!log_retry_eligible(&snapshot, 7, 7, &history));
        assert_eq!(history.recent()[0].message, "kept");
        snapshot.engine = EngineStatus::Stopped;
        history.set_state(LogStreamState::Unavailable);
        assert!(!log_retry_eligible(&snapshot, 7, 7, &history));
    }

    #[test]
    fn log_retry_reuses_authenticated_session_and_history() {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let controller = crate::engine::controller::Controller::new(
            listener.local_addr().unwrap(),
            "fake-secret".into(),
        )
        .unwrap();
        let (release, wait) = mpsc::channel();
        let server = thread::spawn(move || {
            for attempt in 0..=LOG_RETRY_LIMIT {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut reader = BufReader::new(&stream);
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                assert!(line.starts_with("GET /logs?format=structured HTTP/"));
                let mut authorized = false;
                loop {
                    line.clear();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" {
                        break;
                    }
                    authorized |= line
                        .trim()
                        .eq_ignore_ascii_case("authorization: Bearer fake-secret");
                }
                assert!(authorized);
                if attempt < LOG_RETRY_LIMIT {
                    stream
                        .write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n")
                        .unwrap();
                } else {
                    stream.write_all(b"HTTP/1.1 200 OK\r\n\r\n{\"time\":\"now\",\"level\":\"info\",\"message\":\"recovered\"}\n").unwrap();
                    wait.recv_timeout(Duration::from_secs(8)).unwrap();
                }
            }
        });
        let history = LogHistory::default();
        history.push(LogEntry {
            time: "before".into(),
            level: "info".into(),
            message: "retained".into(),
        });
        let mut worker = Some(LogWorker::start(controller.clone(), history.clone()));
        wait_for_log_state(&history, LogStreamState::Unavailable);
        let snapshot = Snapshot {
            engine: EngineStatus::Running { mixed_port: 1234 },
            probe_epoch: 7,
            logs: Some(history.clone()),
            ..Snapshot::default()
        };
        retry_log_worker(&snapshot, 7, 7, history.clone(), &controller, &mut worker);
        wait_for_log_state(&history, LogStreamState::Connected);
        let deadline = Instant::now() + Duration::from_secs(2);
        while history.recent().len() < 2 {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(history.recent()[1].message, "retained");
        assert_eq!(snapshot.probe_epoch, 7);
        assert!(matches!(
            snapshot.engine,
            EngineStatus::Running { mixed_port: 1234 }
        ));
        history.clear();
        assert!(history.recent().is_empty());
        release.send(()).unwrap();
        drop(worker);
        server.join().unwrap();
    }

    #[test]
    fn log_worker_scripted_health_and_retry_budget() {
        let history = LogHistory::default();
        let stop = Arc::new(AtomicBool::new(false));
        let (advance, gate) = mpsc::channel();
        let worker = thread::spawn({
            let history = history.clone();
            let stop = stop.clone();
            move || {
                let mut attempt = 0;
                run_log_worker(&history, &stop, |history, _| {
                    attempt += 1;
                    match attempt {
                        1 => (Err(ControllerError::Unreachable), false),
                        2 => {
                            history.set_state(LogStreamState::Connected);
                            gate.recv_timeout(Duration::from_secs(5)).unwrap();
                            history.push(LogEntry {
                                time: "now".into(),
                                level: "info".into(),
                                message: "retained".into(),
                            });
                            (Ok(()), true)
                        }
                        3 => (Err(ControllerError::Status(404)), false),
                        _ => panic!("unexpected retry"),
                    }
                });
            }
        });
        wait_for_log_state(&history, LogStreamState::Reconnecting);
        wait_for_log_state(&history, LogStreamState::Connected);
        assert!(history.recent().is_empty());
        advance.send(()).unwrap();
        wait_for_log_state(&history, LogStreamState::Reconnecting);
        assert_eq!(history.recent()[0].message, "retained");
        wait_for_log_state(&history, LogStreamState::Unsupported);
        worker.join().unwrap();
        history.clear();
        assert_eq!(history.state(), LogStreamState::Unsupported);

        let history = LogHistory::default();
        let stop = AtomicBool::new(false);
        let mut attempts = 0;
        run_log_worker(&history, &stop, |_, _| {
            attempts += 1;
            (Err(ControllerError::Unreachable), false)
        });
        assert_eq!(attempts, LOG_RETRY_LIMIT);
        assert_eq!(history.state(), LogStreamState::Unavailable);
    }

    fn log_fixture_request(listener: &std::net::TcpListener) -> std::net::TcpStream {
        read_log_fixture_request(listener.accept().unwrap().0)
    }

    fn read_log_fixture_request(stream: std::net::TcpStream) -> std::net::TcpStream {
        use std::io::{BufRead, BufReader};
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut reader = BufReader::new(&stream);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert!(line.starts_with("GET /logs?format=structured HTTP/"));
        loop {
            line.clear();
            assert_ne!(
                reader.read_line(&mut line).unwrap(),
                0,
                "incomplete request"
            );
            if line == "\r\n" {
                break;
            }
        }
        stream
    }

    #[test]
    fn log_worker_reports_recovery_empty_and_unsupported_preserving_history() {
        use std::io::Write;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let controller = crate::engine::controller::Controller::new(
            listener.local_addr().unwrap(),
            String::new(),
        )
        .unwrap();
        let (send_entry, entry_signal) = mpsc::channel();
        let (close_stream, close_signal) = mpsc::channel();
        let (close_recovered, recovered_signal) = mpsc::channel();
        let server = thread::spawn(move || {
            let mut first = log_fixture_request(&listener);
            first
                .write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n")
                .unwrap();
            let mut second = log_fixture_request(&listener);
            second
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n")
                .unwrap();
            entry_signal.recv_timeout(Duration::from_secs(8)).unwrap();
            second
                .write_all(b"{\"time\":\"now\",\"level\":\"info\",\"message\":\"retained\"}\n")
                .unwrap();
            close_signal.recv_timeout(Duration::from_secs(8)).unwrap();
            drop(second);
            let mut third = log_fixture_request(&listener);
            third
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n")
                .unwrap();
            recovered_signal
                .recv_timeout(Duration::from_secs(8))
                .unwrap();
            drop(third);
            let mut fourth = log_fixture_request(&listener);
            fourth
                .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n")
                .unwrap();
        });
        let history = LogHistory::default();
        let worker = LogWorker::start(controller, history.clone());
        wait_for_log_state(&history, LogStreamState::Reconnecting);
        wait_for_log_state(&history, LogStreamState::Connected);
        assert!(history.recent().is_empty());
        let idle_until = Instant::now() + Duration::from_millis(4500);
        while Instant::now() < idle_until {
            assert_eq!(history.state(), LogStreamState::Connected);
            assert!(history.recent().is_empty());
            thread::sleep(Duration::from_millis(20));
        }
        send_entry.send(()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        while history.recent().is_empty() {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(10));
        }
        close_stream.send(()).unwrap();
        wait_for_log_state(&history, LogStreamState::Reconnecting);
        assert_eq!(history.recent()[0].message, "retained");
        wait_for_log_state(&history, LogStreamState::Connected);
        close_recovered.send(()).unwrap();
        wait_for_log_state(&history, LogStreamState::Unsupported);
        assert_eq!(history.recent()[0].message, "retained");
        history.clear();
        assert!(history.recent().is_empty());
        assert_eq!(history.state(), LogStreamState::Unsupported);
        drop(worker);
        server.join().unwrap();
    }

    #[test]
    fn log_worker_limits_failures_and_stops_promptly_during_backoff() {
        use std::io::Write;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let controller = crate::engine::controller::Controller::new(
            listener.local_addr().unwrap(),
            String::new(),
        )
        .unwrap();
        let server = thread::spawn(move || {
            for _ in 0..LOG_RETRY_LIMIT {
                let mut stream = log_fixture_request(&listener);
                stream
                    .write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n")
                    .unwrap();
            }
        });
        let history = LogHistory::default();
        let worker = LogWorker::start(controller, history.clone());
        wait_for_log_state(&history, LogStreamState::Unavailable);
        drop(worker);
        server.join().unwrap();

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let controller = crate::engine::controller::Controller::new(
            listener.local_addr().unwrap(),
            String::new(),
        )
        .unwrap();
        let server = thread::spawn(move || {
            let mut stream = log_fixture_request(&listener);
            stream
                .write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n")
                .unwrap();
        });
        let history = LogHistory::default();
        let worker = LogWorker::start(controller, history.clone());
        wait_for_log_state(&history, LogStreamState::Reconnecting);
        let start = Instant::now();
        drop(worker);
        assert!(start.elapsed() < Duration::from_secs(1));
        server.join().unwrap();
    }

    #[test]
    fn log_worker_exhausts_refused_connections() {
        use crate::engine::controller::LOG_CONNECT_TIMEOUT;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let controller = crate::engine::controller::Controller::new(
            listener.local_addr().unwrap(),
            String::new(),
        )
        .unwrap();
        drop(listener);
        let history = LogHistory::default();
        // Windows can take the entire connect timeout even on a closed loopback port.
        // Budget all five connects and the actual delays, plus room for scheduling.
        let deadline = Instant::now()
            + LOG_CONNECT_TIMEOUT * (LOG_RETRY_LIMIT as u32)
            + (1..LOG_RETRY_LIMIT).map(log_retry_delay).sum::<Duration>()
            + Duration::from_secs(3);
        let worker = LogWorker::start(controller, history.clone());
        wait_for_log_state_until(&history, LogStreamState::Unavailable, deadline);
        assert!(history.recent().is_empty());
        drop(worker);
    }

    #[test]
    fn log_worker_bounds_empty_eof_retries() {
        use std::io::Write;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let controller = crate::engine::controller::Controller::new(
            listener.local_addr().unwrap(),
            String::new(),
        )
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(8);
        let server = thread::spawn(move || {
            for _ in 0..LOG_RETRY_LIMIT {
                let stream = loop {
                    match listener.accept() {
                        Ok((stream, _)) => break stream,
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            assert!(Instant::now() < deadline, "missing log retry");
                            thread::sleep(Duration::from_millis(10));
                        }
                        Err(e) => panic!("could not accept log retry: {e}"),
                    }
                };
                stream.set_nonblocking(false).unwrap();
                let mut stream = read_log_fixture_request(stream);
                stream
                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")
                    .unwrap();
            }
        });
        let history = LogHistory::default();
        let worker = LogWorker::start(controller, history.clone());
        wait_for_log_state_until(&history, LogStreamState::Unavailable, deadline);
        assert!(history.recent().is_empty());
        drop(worker);
        server.join().unwrap();
    }

    #[test]
    fn log_worker_stops_with_an_idle_open_stream() {
        use std::io::Write;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let controller = crate::engine::controller::Controller::new(
            listener.local_addr().unwrap(),
            String::new(),
        )
        .unwrap();
        let (release, wait) = mpsc::channel();
        let server = thread::spawn(move || {
            let mut stream = log_fixture_request(&listener);
            stream.write_all(b"HTTP/1.1 200 OK\r\n\r\n").unwrap();
            wait.recv_timeout(Duration::from_secs(8)).unwrap();
        });
        let history = LogHistory::default();
        let worker = LogWorker::start(controller, history.clone());
        wait_for_log_state(&history, LogStreamState::Connected);
        let start = Instant::now();
        drop(worker);
        assert!(start.elapsed() < Duration::from_secs(6));
        release.send(()).unwrap();
        server.join().unwrap();
    }

    #[test]
    fn traffic_history_bounds_gaps_and_preserves_zero() {
        let base = Instant::now();
        let mut series = TrafficHistory::default();
        let rate = TrafficRate { up: 42, down: 7 };
        let zero = TrafficRate { up: 0, down: 0 };
        series.record(base, Some(rate));
        series.record(base + Duration::from_millis(700), None);
        series.record(base + Duration::from_secs(2), Some(zero));
        assert_eq!(
            series.recent().collect::<Vec<_>>(),
            vec![Some(rate), None, Some(zero)]
        );
        series.record(
            base + Duration::from_secs(TRAFFIC_WINDOW_SECS as u64 + 100),
            Some(rate),
        );
        let entries = series.recent().collect::<Vec<_>>();
        assert_eq!(entries.len(), TRAFFIC_WINDOW_SECS);
        assert!(
            entries[..TRAFFIC_WINDOW_SECS - 1]
                .iter()
                .all(Option::is_none)
        );
        assert_eq!(entries.last(), Some(&Some(rate)));
    }

    #[test]
    fn bad_profile_reports_a_revision_without_launching_an_engine() {
        let d = tempfile::tempdir().unwrap();
        let profile = d.path().join("bad.yaml");
        std::fs::write(&profile, "- not-a-profile").unwrap();
        let app = Desktop::new(d.path().join("does-not-exist")).unwrap();
        app.start(profile).unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        let state = loop {
            let state = app.snapshot();
            if matches!(state.engine, EngineStatus::Error(_)) || Instant::now() >= deadline {
                break state;
            }
            thread::sleep(Duration::from_millis(10));
        };
        assert!(matches!(state.engine, EngineStatus::Error(_)));
        assert!(state.revision >= 2);
        assert!(state.traffic.is_none());
    }
}
