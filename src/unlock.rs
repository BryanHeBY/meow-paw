//! Explicit service reachability checks over a capability-advertising managed core.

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

pub const ROUTE_LIMIT: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Idle,
    Checking,
    Cancelling,
    Unsupported,
    NoRoutes,
    Complete,
    Cancelled,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Pending,
    Passed { elapsed_ms: u32 },
    Http(u16),
    TimedOut,
    Failed,
    Cancelled,
    NotRun,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub route: String,
    pub checks: [Status; 2],
}

#[derive(Clone, Debug, Default)]
pub struct State {
    pub phase: Phase,
    pub rows: Vec<Row>,
    #[cfg(any(target_os = "linux", target_os = "macos", windows, test))]
    active: Option<transport::Ticket>,
}

impl State {
    #[cfg(any(target_os = "linux", target_os = "macos", windows, test))]
    pub fn is_busy(&self) -> bool {
        self.active.is_some()
    }
}

pub mod media;
pub use media::{
    ExitIpInfo, MEDIA_SERVICES, MediaCategory, MediaResult, MediaService, MediaStatus,
    SITE_TARGETS, SiteStatus, SiteTarget, default_media_results, fetch_exit_ip,
    format_region_with_flag, merge_saved_media_results, probe_service, probe_site,
};

#[cfg(any(target_os = "linux", target_os = "macos", windows, test))]
mod transport;
#[cfg(any(target_os = "linux", target_os = "macos", windows, test))]
pub(crate) use transport::Client;
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
pub(crate) use transport::{Job, routes};
