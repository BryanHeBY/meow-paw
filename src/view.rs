use crate::preferences::{LanguagePreference, Preferences, ThemePreference};
use gpui_kit::base::{Button as SemanticButton, Disableable, Selectable, TestTextExt};
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
use gpui_kit::component::Sizable;
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
use gpui_kit::component::WindowExt;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use meow_paw::i18n::{Locale, Message};
use meow_paw::subscription;
use meow_paw::subscription_store::{
    DisplayInterval, RefreshPolicy, RemovalSnapshot, SubscriptionId, SubscriptionMetadata,
    SubscriptionStore,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

mod appearance;
mod dialog;
mod theme;
mod typography;
use appearance::{DARK, LIGHT, Palette};
mod empty_state;
use empty_state::Art as EmptyArt;
mod file_picker;
#[cfg(any(target_os = "linux", windows))]
mod group_view_preferences;
mod home_dashboard;
mod home_info;
mod home_routes;
mod home_traffic;
#[cfg(any(target_os = "linux", windows))]
use crate::preferences::ProxyOrder;
mod local_yaml_import;
mod notice;
mod page_search;
mod page_shell;
mod pages;
use page_shell::PageTools;
mod profile_editor;
mod profiles_layout;
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
mod profiles_runtime;
#[cfg(any(target_os = "linux", windows))]
mod proxy_group_navigation;
#[cfg(any(target_os = "linux", windows))]
mod proxy_toolbar;
mod route_controls;
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
mod rule_provider_refresh;
mod session_affordance;
mod settings_search;
mod sidebar;
mod sidebar_layout;
mod subscription_batch;
mod subscription_schedule;
use sidebar_layout::SidebarLayout;
#[cfg(any(
    target_os = "linux",
    windows,
    all(target_os = "macos", feature = "macos-proxy-preview")
))]
mod system_proxy_control;

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
mod connection_close_review;
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
mod connection_order;
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
mod connection_table;
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
use connection_order::{
    ConnectionOrder, ConnectionProtocol, matches_connection, matching_connections,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    Overview,
    Proxies,
    Profiles,
    Connections,
    Rules,
    Logs,
    Unlock,
    Settings,
}

impl Page {
    pub(crate) const ALL: [Self; 8] = [
        Self::Overview,
        Self::Proxies,
        Self::Profiles,
        Self::Connections,
        Self::Rules,
        Self::Logs,
        Self::Unlock,
        Self::Settings,
    ];

    pub fn from_name(name: &str) -> Option<Self> {
        if name.eq_ignore_ascii_case("overview") {
            return Some(Self::Overview);
        }
        if name.eq_ignore_ascii_case("route-diagnostics") {
            return Some(Self::Unlock);
        }
        Self::ALL
            .into_iter()
            .find(|p| p.cli_name().eq_ignore_ascii_case(name))
    }
    pub(crate) fn cli_name(self) -> &'static str {
        match self {
            Self::Overview => "Home",
            Self::Proxies => "Proxies",
            Self::Profiles => "Profiles",
            Self::Connections => "Connections",
            Self::Rules => "Rules",
            Self::Logs => "Logs",
            Self::Unlock => "Unlock",
            Self::Settings => "Settings",
        }
    }
    fn message(self) -> Message {
        match self {
            Self::Overview => Message::Home,
            Self::Proxies => Message::Proxies,
            Self::Profiles => Message::Profiles,
            Self::Connections => Message::Connections,
            Self::Rules => Message::Rules,
            Self::Logs => Message::Logs,
            Self::Unlock => Message::Unlock,
            Self::Settings => Message::Settings,
        }
    }
    fn icon(self) -> &'static str {
        match self {
            Self::Overview => "icons/house.svg",
            Self::Proxies => "icons/wifi.svg",
            Self::Profiles => "icons/server.svg",
            Self::Connections => "icons/globe.svg",
            Self::Rules => "icons/git-branch.svg",
            Self::Logs => "icons/list.svg",
            Self::Unlock => "icons/radio-tower.svg",
            Self::Settings => "icons/settings.svg",
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn page_filter_rendered(
    page: Page,
    snapshot: &meow_paw::app::Snapshot,
    rule_sets_open: bool,
    closed_connections_open: bool,
) -> bool {
    use meow_paw::app::EngineStatus;
    let running = matches!(snapshot.engine, EngineStatus::Running { .. });
    match page {
        Page::Profiles | Page::Settings => true,
        Page::Proxies => cfg!(any(target_os = "linux", windows)) && snapshot.inventory.is_some(),
        Page::Rules => running && !rule_sets_open && snapshot.rules.is_some(),
        Page::Connections => running && (closed_connections_open || snapshot.connections.is_some()),
        Page::Logs => snapshot.logs.is_some(),
        _ => false,
    }
}

// Provider metadata is controller-supplied. Avoid displaying URL-like values or
// control characters even if they appear in an otherwise displayable field.
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn safe_rule_set_text(value: &str, hidden: &str) -> String {
    if value.is_empty()
        || value.chars().count() > 160
        || value
            .chars()
            .any(|c| c.is_control() || matches!(c, '/' | '\\' | '?' | '#' | '@'))
    {
        hidden.to_owned()
    } else {
        value.to_owned()
    }
}

fn subscription_download_feedback(error: subscription::DownloadError) -> Message {
    use subscription::DownloadError;
    match error {
        DownloadError::InvalidUrl => Message::InvalidSubscriptionUrl,
        DownloadError::Request => Message::SubscriptionDownloadFailed,
        DownloadError::TooLarge => Message::SubscriptionTooLarge,
        DownloadError::InvalidText => Message::SubscriptionInvalidText,
        DownloadError::NoProxies => Message::SubscriptionNoProxies,
        DownloadError::InvalidProfile(_) => Message::SubscriptionInvalidProfile,
    }
}

fn subscription_write_feedback(error: std::io::Error, fallback: Message) -> Message {
    if error.kind() == std::io::ErrorKind::WouldBlock {
        Message::SubscriptionWriteConflict
    } else {
        fallback
    }
}

#[derive(Debug, PartialEq, Eq)]
enum ImportEditorEffect {
    Clear,
    Failure(Message),
    Unchanged,
}

// A result may only change the editor that launched it.
fn import_editor_effect(
    start_revision: u64,
    current_revision: u64,
    entry_open: bool,
    failure: Option<Message>,
) -> ImportEditorEffect {
    if !entry_open || start_revision != current_revision {
        ImportEditorEffect::Unchanged
    } else if let Some(message) = failure {
        ImportEditorEffect::Failure(message)
    } else {
        ImportEditorEffect::Clear
    }
}

// Mirrors the downloader policy; the downloader validates again before a request.
fn valid_subscription_url(input: &str) -> bool {
    url::Url::parse(input.trim()).is_ok_and(|url| {
        url.scheme() == "https"
            && url.has_host()
            && url.username().is_empty()
            && url.password().is_none()
            && url.fragment().is_none()
    })
}

fn subscription_name_valid(input: &str) -> bool {
    input.chars().count() <= 80
}

fn subscription_form_status(
    busy: bool,
    pending: Message,
    notice: Option<Message>,
) -> Option<Message> {
    if busy { Some(pending) } else { notice }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn subscription_mutation_has_stable_session(snapshot: &meow_paw::app::Snapshot) -> bool {
    use meow_paw::app::EngineStatus;
    !snapshot.apply_pending()
        && match snapshot.engine {
            EngineStatus::Stopped => true,
            EngineStatus::Running { .. } => snapshot.profile.is_some(),
            _ => false,
        }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn first_import_start_result(
    path: &std::path::Path,
    snapshot: &meow_paw::app::Snapshot,
) -> Option<Message> {
    use meow_paw::app::EngineStatus;
    match &snapshot.engine {
        EngineStatus::Starting => None,
        EngineStatus::Running { .. } if snapshot.profile.as_deref() == Some(path) => {
            Some(Message::SubscriptionImportRunning)
        }
        _ => Some(Message::SubscriptionImportNotRunning),
    }
}

fn removal_has_profile_reference(
    path: &std::path::Path,
    selected: Option<&std::path::Path>,
    remembered: &[PathBuf],
    running: Option<&std::path::Path>,
    applying: Option<&std::path::Path>,
) -> bool {
    selected == Some(path)
        || remembered.iter().any(|candidate| candidate == path)
        || running == Some(path)
        || applying == Some(path)
}

#[cfg(test)]
#[path = "view/profile_form_tests.rs"]
mod profile_form_tests;

fn subscription_paths(dir: PathBuf) -> std::io::Result<Vec<PathBuf>> {
    let store = SubscriptionStore::new(dir);
    Ok(store
        .ids()?
        .into_iter()
        .map(|id| store.record_path(id))
        .collect())
}

const METADATA_BATCH_SIZE: usize = 8;

// A manual result, including a failed metadata read, wins over an older batch.
fn merge_subscription_metadata(
    current: &mut HashMap<PathBuf, Option<SubscriptionMetadata>>,
    known_paths: &[PathBuf],
    batch: Vec<(PathBuf, Option<SubscriptionMetadata>)>,
) {
    for (path, metadata) in batch {
        if known_paths.contains(&path) {
            current.entry(path).or_insert(metadata);
        }
    }
}

fn subscription_display_name(
    locale: Locale,
    id: SubscriptionId,
    metadata: Option<&SubscriptionMetadata>,
) -> String {
    metadata
        .and_then(|metadata| metadata.name.clone())
        .unwrap_or_else(|| {
            format!(
                "{} {}",
                locale.message(Message::Subscription),
                &id.to_string()[..8]
            )
        })
}

// Provider expiration timestamps are absolute; keep the displayed date in UTC.
fn provider_date(timestamp: i64) -> Option<String> {
    if timestamp <= 0 {
        return None;
    }
    let date = time::OffsetDateTime::from_unix_timestamp(timestamp)
        .ok()?
        .date();
    Some(format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        date.month() as u8,
        date.day()
    ))
}

#[derive(Debug, PartialEq, Eq)]
enum ProfileListState {
    Empty,
    NoMatches,
    Matches,
}

fn profile_list_state(total: usize, matches: usize) -> ProfileListState {
    if total == 0 {
        ProfileListState::Empty
    } else if matches == 0 {
        ProfileListState::NoMatches
    } else {
        ProfileListState::Matches
    }
}

fn profile_card_visible(matches: bool, editing: bool) -> bool {
    matches || editing
}

fn local_profile_display_name(path: &std::path::Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum LogLevelFilter {
    #[default]
    All,
    Debug,
    Info,
    Warn,
    Error,
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
impl LogLevelFilter {
    const ALL: [Self; 5] = [Self::All, Self::Debug, Self::Info, Self::Warn, Self::Error];

    fn label(self) -> Message {
        match self {
            Self::All => Message::LogLevelAll,
            Self::Debug => Message::LogLevelDebug,
            Self::Info => Message::LogLevelInfo,
            Self::Warn => Message::LogLevelWarn,
            Self::Error => Message::LogLevelError,
        }
    }

    fn matches(self, level: &str) -> bool {
        match self {
            Self::All => true,
            Self::Debug => level.eq_ignore_ascii_case("debug"),
            Self::Info => level.eq_ignore_ascii_case("info"),
            Self::Warn => {
                level.eq_ignore_ascii_case("warn") || level.eq_ignore_ascii_case("warning")
            }
            Self::Error => level.eq_ignore_ascii_case("error") || level.eq_ignore_ascii_case("err"),
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
enum LogOrder {
    #[default]
    NewestFirst,
    OldestFirst,
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
impl LogOrder {
    fn toggle(&mut self) {
        *self = match self {
            Self::NewestFirst => Self::OldestFirst,
            Self::OldestFirst => Self::NewestFirst,
        };
    }

    fn label(self) -> Message {
        match self {
            Self::NewestFirst => Message::LogNewestFirst,
            Self::OldestFirst => Message::LogOldestFirst,
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[derive(Default)]
struct LogReview {
    paused: Option<Vec<meow_paw::engine::controller::LogEntry>>,
    order: LogOrder,
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
impl LogReview {
    fn toggle_pause(&mut self, live: impl FnOnce() -> Vec<meow_paw::engine::controller::LogEntry>) {
        if self.paused.is_some() {
            self.paused = None;
        } else {
            self.paused = Some(live());
        }
    }

    fn entries(
        &self,
        live: impl FnOnce() -> Vec<meow_paw::engine::controller::LogEntry>,
    ) -> Vec<meow_paw::engine::controller::LogEntry> {
        self.paused.clone().unwrap_or_else(live)
    }

    fn reset_pause(&mut self) {
        self.paused = None;
    }

    fn visible<'a>(
        &self,
        entries: &'a [meow_paw::engine::controller::LogEntry],
        query: &str,
        level: LogLevelFilter,
    ) -> Vec<&'a meow_paw::engine::controller::LogEntry> {
        let mut visible = filter_logs(entries, query, level);
        if self.order == LogOrder::OldestFirst {
            visible.reverse();
        }
        visible
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn log_review_context_changed(
    old: &meow_paw::app::Snapshot,
    new: &meow_paw::app::Snapshot,
) -> bool {
    old.probe_epoch != new.probe_epoch
        || old.profile != new.profile
        || new.applying_profile.is_some()
        || !matches!(new.engine, meow_paw::app::EngineStatus::Running { .. })
        || new.logs.is_none()
}

// Whole-window policy, not content width: keep stacked rows on both
// sides of the sidebar's compact breakpoint. Restore columns at 900 px.
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn stack_log_entry_metadata(viewport: Pixels) -> bool {
    viewport < px(900.)
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn log_stream_guidance(
    state: meow_paw::app::LogStreamState,
    locale: Locale,
) -> Option<(&'static str, &'static str)> {
    use meow_paw::app::LogStreamState::*;
    match (state, locale) {
        (Connected, _) => None,
        (Connecting, Locale::En) => Some((
            "Connecting to logs",
            "Connecting to the current Meow session.",
        )),
        (Connecting, Locale::ZhCn) => Some(("正在连接日志", "正在连接当前 Meow 会话。")),
        (Reconnecting, Locale::En) => Some((
            "Reconnecting to logs",
            "The log stream was interrupted. Paw is trying again.",
        )),
        (Reconnecting, Locale::ZhCn) => Some(("正在重新连接日志", "日志流已中断，Paw 正在重试。")),
        (Unsupported, Locale::En) => Some((
            "Logs unavailable",
            "This controller does not support the log endpoint.",
        )),
        (Unsupported, Locale::ZhCn) => Some(("日志不可用", "此控制器不支持日志接口。")),
        (Unavailable, Locale::En) => Some((
            "Logs unavailable",
            "Paw could not reconnect. Retry the log stream.",
        )),
        (Unavailable, Locale::ZhCn) => Some(("日志不可用", "Paw 无法重新连接。请重试日志流。")),
    }
}

// Keep the literal separators shared; highlight offsets are relative to this text.
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn log_row_text(entry: &meow_paw::engine::controller::LogEntry) -> String {
    format!("{} {} {}", entry.time, entry.level, entry.message)
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn filter_logs<'a>(
    entries: &'a [meow_paw::engine::controller::LogEntry],
    query: &str,
    level: LogLevelFilter,
) -> Vec<&'a meow_paw::engine::controller::LogEntry> {
    let query = query.trim().to_lowercase();
    entries
        .iter()
        .filter(|entry| {
            level.matches(&entry.level)
                && (query.is_empty() || log_row_text(entry).to_lowercase().contains(&query))
        })
        .collect()
}

// Bound decoration cost independently of log length and row count.
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
const LOG_MATCH_HIGHLIGHT_LIMIT: usize = 64;

// Match against the same combined, lowercased string as the filter. Map each
// transformed character back to its complete source character so an expansion
// such as İ -> i + combining dot never produces an invalid UTF-8 range.
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn log_match_ranges(
    entry: &meow_paw::engine::controller::LogEntry,
    query: &str,
) -> [Vec<std::ops::Range<usize>>; 3] {
    let mut result: [Vec<std::ops::Range<usize>>; 3] = Default::default();
    if query.is_empty() {
        return result;
    }
    let combined = log_row_text(entry);
    let lowered = combined.to_lowercase();
    let fields = [
        0..entry.time.len(),
        entry.time.len() + 1..entry.time.len() + 1 + entry.level.len(),
        entry.time.len() + entry.level.len() + 2..combined.len(),
    ];
    // Whole-string folding preserves contextual sigma. Each contextual
    // substitute occupies the same number of bytes as its scalar fold.
    let mut matches = lowered
        .match_indices(query)
        .map(|(start, matched)| start..start + matched.len())
        .peekable();
    let mut transformed_offset = 0;
    let mut highlight_count = 0;
    for (start, ch) in combined.char_indices() {
        let transformed_start = transformed_offset;
        transformed_offset += ch.to_lowercase().map(char::len_utf8).sum::<usize>();
        while matches
            .peek()
            .is_some_and(|matched| matched.end <= transformed_start)
        {
            matches.next();
        }
        let Some(matched) = matches.peek() else { break };
        if matched.start < transformed_offset {
            let source = start..start + ch.len_utf8();
            for (field, ranges) in fields.iter().zip(result.iter_mut()) {
                let start = source.start.max(field.start);
                let end = source.end.min(field.end);
                if start < end {
                    let range = start - field.start..end - field.start;
                    if let Some(last) = ranges.last_mut()
                        && range.start <= last.end
                    {
                        last.end = last.end.max(range.end);
                    } else {
                        // Let the final run finish, but leave later runs plain.
                        if highlight_count == LOG_MATCH_HIGHLIGHT_LIMIT {
                            return result;
                        }
                        highlight_count += 1;
                        ranges.push(range);
                    }
                }
            }
        }
    }
    result
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn highlighted_log_text(
    palette: Palette,
    text: String,
    ranges: Vec<std::ops::Range<usize>>,
) -> StyledText {
    StyledText::new(text).with_highlights(ranges.into_iter().map(move |range| {
        (
            range,
            HighlightStyle {
                color: Some(rgb(palette.accent).into()),
                background_color: Some(rgb(palette.accent_fill).into()),
                ..Default::default()
            },
        )
    }))
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[derive(Clone)]
enum ConnectionDetailSelection {
    Active {
        sample: std::sync::Arc<Vec<meow_paw::engine::controller::Connection>>,
        index: usize,
    },
    Closed(meow_paw::app::ClosedConnectionKey),
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProfileApplyIntent {
    Cold(u64),
    Live(u64),
}

pub struct Paw {
    dark_preview: bool,
    system_appearance: WindowAppearance,
    theme_save_failed: bool,
    theme_choice_focus: [FocusHandle; 3],
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    _page_filter_shortcut: Subscription,
    page: Page,
    body_scroll: [ScrollHandle; Page::ALL.len()],
    locale: Locale,
    profile: Option<PathBuf>,
    binary: Option<PathBuf>,
    error: Option<String>,
    show_engine_path: bool,
    show_usage: bool,
    preferences: Preferences,
    subscription_paths: Vec<PathBuf>,
    subscription_metadata: HashMap<PathBuf, Option<SubscriptionMetadata>>,
    subscription_metadata_started: bool,
    subscription_busy: bool,
    subscription_batch: Option<subscription_batch::Progress>,
    subscription_busy_message: Message,
    subscription_rename: Option<PathBuf>,
    subscription_removal: Option<(PathBuf, RemovalSnapshot)>,
    subscription_removal_focus: FocusHandle,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    pending_start_epoch: Option<u64>,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    first_import_start: Option<PathBuf>,
    subscription_name: Entity<InputState>,
    subscription_notice: Option<Message>,
    subscription_entry_open: bool,
    subscription_url_revision: u64,
    subscription_window: AnyWindowHandle,
    subscription_url: Option<Entity<InputState>>,
    subscription_add_focus: FocusHandle,
    _subscription_url_changes: Subscription,
    preference_warning: Option<String>,
    file_picker: file_picker::Picker,
    local_yaml_import: local_yaml_import::State,
    file_picker_task: Option<Task<()>>,
    profile_editor: profile_editor::State,
    profile_select_mode: bool,
    selected_profiles: std::collections::HashSet<PathBuf>,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    show_runtime_settings: Option<u64>,
    language_save_failed: bool,
    motion_save_failed: bool,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    mixed_port_input: Entity<InputState>,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    settings_port_shortcut: bool,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    mixed_port_notice: Option<Message>,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    quit_after_stop: bool,
    #[cfg(any(
        target_os = "linux",
        windows,
        all(target_os = "macos", feature = "macos-proxy-preview")
    ))]
    home_proxy_review: Option<system_proxy_control::EnableTicket>,
    #[cfg(any(
        target_os = "linux",
        windows,
        all(target_os = "macos", feature = "macos-proxy-preview")
    ))]
    home_proxy_action_focus: FocusHandle,
    #[cfg(any(
        target_os = "linux",
        windows,
        all(target_os = "macos", feature = "macos-proxy-preview")
    ))]
    home_proxy_cancel_focus: FocusHandle,
    language_choice_focus: [FocusHandle; 3],
    engine_browse_focus: FocusHandle,
    engine_reveal_focus: FocusHandle,
    engine_copy_focus: FocusHandle,
    search: Entity<InputState>,
    _search_changes: Subscription,
    profile_filter: Entity<InputState>,
    revealed_local_profile_path: Option<PathBuf>,
    _profile_filter_changes: Subscription,
    rule_filter: Entity<InputState>,
    _rule_filter_changes: Subscription,
    settings_query: Entity<InputState>,
    _settings_query_changes: Subscription,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    rules_scroll: UniformListScrollHandle,
    page_search: HashMap<Page, page_search::Search>,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    rule_sets_open: bool,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    rule_sets_read_failed: bool,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    rules_tab_focus: FocusHandle,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    rule_sets_tab_focus: FocusHandle,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    rule_sets_read_focus: FocusHandle,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    closed_connections_open: bool,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    connection_detail: Option<ConnectionDetailSelection>,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    connection_detail_focus: FocusHandle,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    connection_detail_return: Option<ConnectionDetailSelection>,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    active_connections_tab_focus: FocusHandle,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    closed_connections_tab_focus: FocusHandle,
    connection_filter: Entity<InputState>,
    _connection_filter_changes: Subscription,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    connection_order: ConnectionOrder,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    connection_protocol: ConnectionProtocol,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    connection_protocol_focus: FocusHandle,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    connection_order_focus: FocusHandle,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    connection_close_review: Option<std::sync::Arc<connection_close_review::MatchingReview>>,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    connection_close_review_focus: FocusHandle,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    connection_close_cancel_focus: FocusHandle,

    log_filter: Entity<InputState>,
    _log_filter_changes: Subscription,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    log_level: LogLevelFilter,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    log_review: LogReview,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    log_pause_focus: FocusHandle,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    log_order_focus: FocusHandle,
    probe_url: Entity<InputState>,
    _probe_url_changes: Subscription,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    desktop: Option<meow_paw::app::Desktop>,
    #[cfg(any(target_os = "linux", windows))]
    expanded_groups: std::collections::HashSet<String>,
    #[cfg(any(target_os = "linux", windows))]
    proxy_order: std::collections::HashMap<String, ProxyOrder>,
    #[cfg(any(target_os = "linux", windows))]
    group_route_tools: HashMap<String, GroupRouteTools>,
    #[cfg(any(target_os = "linux", windows))]
    pending_group_filters: group_view_preferences::PendingFilters,
    #[cfg(any(target_os = "linux", windows))]
    pending_group_test_urls: group_view_preferences::PendingTestUrls,
    #[cfg(any(target_os = "linux", windows))]
    proxy_group_scroll: ScrollHandle,
    #[cfg(any(target_os = "linux", windows))]
    proxy_scroll_offsets: HashMap<meow_paw::engine::controller::RoutingMode, Point<Pixels>>,
    #[cfg(any(target_os = "linux", windows))]
    last_proxy_mode: Option<meow_paw::engine::controller::RoutingMode>,
    #[cfg(any(target_os = "linux", windows))]
    proxy_providers_focus: FocusHandle,
    #[cfg(any(target_os = "linux", windows))]
    proxy_search_open: bool,
    #[cfg(any(target_os = "linux", windows))]
    proxy_search_focus: FocusHandle,
    #[cfg(any(target_os = "linux", windows))]
    proxy_search_clear_focus: FocusHandle,
    #[cfg(any(target_os = "linux", windows))]
    home_engine_details_focus: FocusHandle,
    home_cards_focus: FocusHandle,
    home_restart_focus: FocusHandle,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    home_selected_group: Option<String>,
    #[cfg(any(target_os = "linux", windows))]
    proxy_probe_settings_open: bool,
    #[cfg(any(target_os = "linux", windows))]
    locate_route: Option<home_routes::LocateRoute>,
    #[cfg(target_os = "macos")]
    mac_route_filter: Option<route_controls::MacRouteFilter>,
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    snapshot: meow_paw::app::Snapshot,
}

fn subscribe_search(search: &Entity<InputState>, cx: &mut Context<Paw>) -> Subscription {
    cx.subscribe(search, |_: &mut Paw, _, event, cx| {
        if matches!(event, InputEvent::Change) {
            cx.notify();
        }
    })
}

fn subscribe_rule_filter(input: &Entity<InputState>, cx: &mut Context<Paw>) -> Subscription {
    cx.subscribe(input, |paw: &mut Paw, _, event, cx| {
        if matches!(event, InputEvent::Change) {
            paw.reset_rules_scroll();
            cx.notify();
        }
    })
}

fn subscribe_subscription_url(input: &Entity<InputState>, cx: &mut Context<Paw>) -> Subscription {
    cx.subscribe(input, |paw: &mut Paw, _, event, cx| match event {
        InputEvent::Change => {
            paw.subscription_url_revision = paw.subscription_url_revision.wrapping_add(1);
            if paw.subscription_notice == Some(Message::InvalidSubscriptionUrl) {
                paw.subscription_notice = None;
            }
            cx.notify();
        }
        InputEvent::PressEnter {
            secondary: false, ..
        } if paw.subscription_entry_open && !paw.subscription_busy => {
            paw.import_subscription(cx);
        }
        _ => {}
    })
}

fn subscribe_probe_url(input: &Entity<InputState>, cx: &mut Context<Paw>) -> Subscription {
    cx.subscribe(input, |_paw: &mut Paw, _, event, cx| {
        if matches!(event, InputEvent::Change) {
            #[cfg(any(target_os = "linux", windows))]
            if let Some(desktop) = &_paw.desktop {
                desktop.invalidate_group_probe();
            }
            cx.notify();
        }
    })
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn register_page_filter_shortcut(
    paw: WeakEntity<Paw>,
    window: &Window,
    cx: &mut App,
) -> Subscription {
    let window_id = window.window_handle().window_id();
    // A Div action cannot receive a key when no element in the window
    // has focus. Scope this interceptor to the originating window and
    // keep it alive only as long as this view.
    cx.intercept_keystrokes(move |event, window, cx| {
        if window.window_handle().window_id() != window_id {
            return;
        }
        let modifiers = event.keystroke.modifiers;
        let handled = match event.keystroke.key.as_str() {
            "f" if modifiers
                == (Modifiers {
                    control: !cfg!(target_os = "macos"),
                    platform: cfg!(target_os = "macos"),
                    ..Modifiers::default()
                }) =>
            {
                paw.update(cx, |paw, cx| paw.focus_page_filter(window, cx))
            }
            #[cfg(any(target_os = "linux", windows))]
            "escape" if modifiers == Modifiers::default() => {
                paw.update(cx, |paw, cx| paw.dismiss_proxy_search_shortcut(window, cx))
            }
            _ => return,
        };
        if handled.unwrap_or(false) {
            cx.stop_propagation();
        }
    })
}

/// Deterministic visual-test data; no controller, profile, tray or external requests.
#[cfg(feature = "visual-test")]
pub fn seed_proxy_fixture(paw: &Entity<Paw>, cx: &mut App) {
    #[cfg(any(target_os = "linux", windows))]
    {
        use meow_paw::engine::controller::{Inventory, ProviderStatus, Proxy, RoutingMode};
        let group = |kind: &str, selected: &str, members: &[&str]| Proxy {
            kind: kind.into(),
            now: Some(selected.into()),
            all: Some(members.iter().map(|name| (*name).into()).collect()),
            ..Proxy::default()
        };
        let (auto, daily, work, hk, jp, provider) = match paw.read(cx).locale {
            Locale::En => (
                "Auto Select",
                "Daily Proxy",
                "Work",
                "Hong Kong 01",
                "Tokyo 02",
                "Sample Provider",
            ),
            Locale::ZhCn => (
                "自动选择",
                "日常代理",
                "工作连接",
                "香港 01",
                "东京 02",
                "示例供应商",
            ),
        };
        let inventory = Inventory {
            groups: [
                (
                    auto.into(),
                    group("URLTest", hk, &[hk, jp, "Singapore East"]),
                ),
                (
                    daily.into(),
                    group("Selector", jp, &[auto, hk, jp, "Singapore East", "DIRECT"]),
                ),
                (work.into(), group("Selector", "DIRECT", &["DIRECT", jp])),
            ]
            .into(),
            providers: [(
                provider.into(),
                ProviderStatus {
                    vehicle_type: "HTTP".into(),
                    updated_at: None,
                    subscription_info: None,
                },
            )]
            .into(),
            ..Inventory::default()
        };
        paw.update(cx, |paw, cx| {
            paw.snapshot.mode = Some(RoutingMode::Rule);
            paw.snapshot.inventory = Some(std::sync::Arc::new(inventory));
            paw.expanded_groups.insert(daily.into());
            cx.notify();
        });
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    let _ = (paw, cx);
}

pub fn rebind_window(paw: &Entity<Paw>, window: &mut Window, cx: &mut App) {
    let query = paw.read(cx).search.read(cx).value();
    let search = cx.new(|cx| InputState::new(window, cx).default_value(query));
    let query = paw.read(cx).profile_filter.read(cx).value();
    let profile_filter = cx.new(|cx| InputState::new(window, cx).default_value(query));
    let query = paw.read(cx).settings_query.read(cx).value();
    let label = paw.read(cx).locale.message(Message::SearchSettings);
    let settings_query = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(label)
            .default_value(query)
    });
    let query = paw.read(cx).rule_filter.read(cx).value();
    let rule_label = paw.read(cx).locale.message(Message::RulePayloadFilter);
    let rule_filter = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(rule_label)
            .default_value(query)
    });
    let query = paw.read(cx).connection_filter.read(cx).value();
    let connection_label = paw.read(cx).locale.message(Message::Filter);
    let connection_filter = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(connection_label)
            .default_value(query)
    });
    let query = paw.read(cx).log_filter.read(cx).value();
    let log_filter_label = paw.read(cx).locale.message(Message::Filter);
    let log_filter = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(log_filter_label)
            .default_value(query)
    });
    let query = paw.read(cx).probe_url.read(cx).value();
    let probe_url = cx.new(|cx| InputState::new(window, cx).default_value(query));
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    let mixed_port_input = {
        let value = paw.read(cx).mixed_port_input.read(cx).value();
        cx.new(|cx| InputState::new(window, cx).default_value(value))
    };
    let query = paw.read(cx).subscription_name.read(cx).value();
    let subscription_name = cx.new(|cx| InputState::new(window, cx).default_value(query));
    let query = paw
        .read(cx)
        .subscription_url
        .as_ref()
        .map(|input| input.read(cx).value())
        .unwrap_or_default();
    let subscription_url = cx.new(|cx| InputState::new(window, cx).default_value(query));
    paw.update(cx, |state, cx| {
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        {
            state.mixed_port_input = mixed_port_input;
        }
        #[cfg(any(target_os = "linux", windows))]
        {
            let locale = state.locale;
            for (name, tools) in &mut state.group_route_tools {
                for (field, slot) in [
                    (GroupRouteField::Url, &mut tools.url),
                    (GroupRouteField::Filter, &mut tools.filter),
                ] {
                    if let Some(old) = slot {
                        let value = old.input.read(cx).value();
                        *slot = Some(GroupRouteInput::new(name, field, value, locale, window, cx));
                    }
                }
            }
        }
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        {
            state._page_filter_shortcut =
                register_page_filter_shortcut(cx.weak_entity(), window, cx);
        }
        state.bind_window_theme(window, cx);
        state.subscription_window = window.window_handle();
        state._subscription_url_changes = subscribe_subscription_url(&subscription_url, cx);
        state.subscription_url = Some(subscription_url);
        state.subscription_name = subscription_name;
        state._log_filter_changes = subscribe_search(&log_filter, cx);
        state.log_filter = log_filter;
        state._probe_url_changes = subscribe_probe_url(&probe_url, cx);
        state.probe_url = probe_url;
        state._search_changes = subscribe_search(&search, cx);
        state.search = search;
        state._profile_filter_changes = subscribe_search(&profile_filter, cx);
        state.profile_filter = profile_filter;
        state._rule_filter_changes = subscribe_rule_filter(&rule_filter, cx);
        state.rule_filter = rule_filter;
        state._settings_query_changes = subscribe_search(&settings_query, cx);
        state.settings_query = settings_query;
        state._connection_filter_changes = subscribe_search(&connection_filter, cx);
        state.connection_filter = connection_filter;
        cx.notify();
    });
}

pub fn open(
    binary: Option<PathBuf>,
    profile: Option<PathBuf>,
    (page, locale): (Page, Locale),
    start: bool,
    (preferences, warning): (Preferences, Option<&str>),
    window: &mut Window,
    cx: &mut App,
) -> Entity<Paw> {
    #[cfg(any(target_os = "linux", windows))]
    install_provider_panel_keys(cx);
    let search = cx.new(|cx| InputState::new(window, cx));
    let profile_filter = cx.new(|cx| InputState::new(window, cx));
    let settings_query = cx
        .new(|cx| InputState::new(window, cx).placeholder(locale.message(Message::SearchSettings)));
    let rule_filter = cx.new(|cx| {
        InputState::new(window, cx).placeholder(locale.message(Message::RulePayloadFilter))
    });
    let connection_filter =
        cx.new(|cx| InputState::new(window, cx).placeholder(locale.message(Message::Filter)));
    let log_filter =
        cx.new(|cx| InputState::new(window, cx).placeholder(locale.message(Message::Filter)));
    let probe_url =
        cx.new(|cx| InputState::new(window, cx).default_value(route_controls::DEFAULT_PROBE_URL));
    let subscription_url = cx.new(|cx| InputState::new(window, cx));
    let subscription_name = cx.new(|cx| InputState::new(window, cx));
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    let mixed_port_input = cx.new(|cx| {
        InputState::new(window, cx).default_value(preferences.saved_mixed_port().to_string())
    });
    cx.new(|cx| {
        let subscription_url_changes = subscribe_subscription_url(&subscription_url, cx);
        let log_filter_changes = subscribe_search(&log_filter, cx);
        let probe_url_changes = subscribe_probe_url(&probe_url, cx);
        let search_changes = subscribe_search(&search, cx);
        let profile_filter_changes = subscribe_search(&profile_filter, cx);
        let rule_filter_changes = subscribe_rule_filter(&rule_filter, cx);
        let connection_filter_changes = subscribe_search(&connection_filter, cx);
        let (subscription_paths, subscription_notice) = preferences
            .subscription_dir()
            .map(subscription_paths)
            .map_or((Vec::new(), None), |result| match result {
                Ok(paths) => (paths, None),
                Err(_) => (Vec::new(), Some(Message::ListSubscriptionsFailed)),
            });
        let mut paw = Paw {
            dark_preview: false,
            system_appearance: window.appearance(),
            theme_save_failed: false,
            theme_choice_focus: std::array::from_fn(|_| cx.focus_handle()),
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            _page_filter_shortcut: register_page_filter_shortcut(cx.weak_entity(), window, cx),
            page,
            body_scroll: Default::default(),
            locale,
            profile,
            #[cfg(any(
                target_os = "linux",
                windows,
                all(target_os = "macos", feature = "macos-proxy-preview")
            ))]
            desktop: if binary.is_some() || preferences.proxy_state_dir().is_some() {
                meow_paw::app::Desktop::with_desktop_proxy(
                    binary.clone(),
                    preferences.mixed_port(),
                    preferences.proxy_state_dir(),
                )
                .ok()
            } else {
                None
            },
            #[cfg(all(target_os = "macos", not(feature = "macos-proxy-preview")))]
            desktop: binary.as_ref().and_then(|binary| {
                meow_paw::app::Desktop::with_mixed_port(binary.clone(), preferences.mixed_port())
                    .ok()
            }),
            binary,
            #[cfg(any(target_os = "linux", windows))]
            expanded_groups: Default::default(),
            #[cfg(any(target_os = "linux", windows))]
            proxy_order: Default::default(),
            #[cfg(any(target_os = "linux", windows))]
            group_route_tools: Default::default(),
            #[cfg(any(target_os = "linux", windows))]
            pending_group_filters: Default::default(),
            #[cfg(any(target_os = "linux", windows))]
            pending_group_test_urls: Default::default(),
            #[cfg(any(target_os = "linux", windows))]
            proxy_group_scroll: ScrollHandle::new(),
            #[cfg(any(target_os = "linux", windows))]
            proxy_scroll_offsets: Default::default(),
            #[cfg(any(target_os = "linux", windows))]
            last_proxy_mode: None,
            #[cfg(any(target_os = "linux", windows))]
            proxy_providers_focus: cx.focus_handle(),
            #[cfg(any(target_os = "linux", windows))]
            proxy_search_open: false,
            #[cfg(any(target_os = "linux", windows))]
            proxy_search_focus: cx.focus_handle(),
            #[cfg(any(target_os = "linux", windows))]
            proxy_search_clear_focus: cx.focus_handle(),
            #[cfg(any(target_os = "linux", windows))]
            home_engine_details_focus: cx.focus_handle(),
            home_cards_focus: cx.focus_handle(),
            home_restart_focus: cx.focus_handle(),
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            home_selected_group: None,
            #[cfg(any(target_os = "linux", windows))]
            proxy_probe_settings_open: false,
            #[cfg(any(target_os = "linux", windows))]
            locate_route: None,
            #[cfg(target_os = "macos")]
            mac_route_filter: None,
            error: None,
            show_engine_path: false,
            show_usage: false,
            preferences,
            subscription_paths,
            subscription_metadata: HashMap::new(),
            subscription_metadata_started: false,
            subscription_busy: false,
            subscription_batch: None,
            subscription_busy_message: Message::DownloadingSubscription,
            subscription_rename: None,
            subscription_removal: None,
            subscription_removal_focus: cx.focus_handle(),
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            pending_start_epoch: None,
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            first_import_start: None,
            subscription_name,
            subscription_notice,
            subscription_entry_open: false,
            subscription_url_revision: 0,
            subscription_window: window.window_handle(),
            subscription_url: Some(subscription_url),
            subscription_add_focus: cx.focus_handle(),
            _subscription_url_changes: subscription_url_changes,
            preference_warning: warning.map(str::to_owned),
            file_picker: file_picker::Picker::default(),
            local_yaml_import: local_yaml_import::State::default(),
            file_picker_task: None,
            profile_editor: Default::default(),
            profile_select_mode: false,
            selected_profiles: Default::default(),
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            show_runtime_settings: None,
            language_save_failed: false,
            motion_save_failed: false,
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            mixed_port_input,
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            settings_port_shortcut: false,
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            mixed_port_notice: None,
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            quit_after_stop: false,
            #[cfg(any(
                target_os = "linux",
                windows,
                all(target_os = "macos", feature = "macos-proxy-preview")
            ))]
            home_proxy_review: None,
            #[cfg(any(
                target_os = "linux",
                windows,
                all(target_os = "macos", feature = "macos-proxy-preview")
            ))]
            home_proxy_action_focus: cx.focus_handle(),
            #[cfg(any(
                target_os = "linux",
                windows,
                all(target_os = "macos", feature = "macos-proxy-preview")
            ))]
            home_proxy_cancel_focus: cx.focus_handle(),
            language_choice_focus: std::array::from_fn(|_| cx.focus_handle()),
            engine_browse_focus: cx.focus_handle(),
            engine_reveal_focus: cx.focus_handle(),
            engine_copy_focus: cx.focus_handle(),
            search,
            _search_changes: search_changes,
            profile_filter,
            revealed_local_profile_path: None,
            _profile_filter_changes: profile_filter_changes,
            rule_filter,
            _rule_filter_changes: rule_filter_changes,
            _settings_query_changes: subscribe_search(&settings_query, cx),
            settings_query,
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            rules_scroll: UniformListScrollHandle::new(),
            page_search: HashMap::new(),
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            rule_sets_open: false,
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            rule_sets_read_failed: false,
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            rules_tab_focus: cx.focus_handle(),
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            rule_sets_tab_focus: cx.focus_handle(),
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            rule_sets_read_focus: cx.focus_handle(),
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            closed_connections_open: false,
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            connection_detail: None,
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            connection_detail_focus: cx.focus_handle(),
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            connection_detail_return: None,
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            active_connections_tab_focus: cx.focus_handle(),
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            closed_connections_tab_focus: cx.focus_handle(),
            connection_filter,
            _connection_filter_changes: connection_filter_changes,
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            connection_order: ConnectionOrder::default(),
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            connection_protocol: ConnectionProtocol::default(),
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            connection_protocol_focus: cx.focus_handle(),
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            connection_order_focus: cx.focus_handle(),
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            connection_close_review: None,
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            connection_close_review_focus: cx.focus_handle(),
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            connection_close_cancel_focus: cx.focus_handle(),

            log_filter,
            _log_filter_changes: log_filter_changes,
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            log_level: LogLevelFilter::All,
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            log_review: LogReview::default(),
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            log_pause_focus: cx.focus_handle(),
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            log_order_focus: cx.focus_handle(),
            probe_url,
            _probe_url_changes: probe_url_changes,
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            snapshot: Default::default(),
        };
        paw.bind_window_theme(window, cx);
        theme::sync_motion(paw.preferences.reduce_motion(), cx);
        paw.load_subscription_metadata(cx);
        paw.start_subscription_scheduler(cx);
        if start {
            paw.start();
        }
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(300))
                    .await;
                if weak
                    .update(cx, |paw: &mut Paw, cx| {
                        #[cfg(any(target_os = "linux", windows))]
                        paw.flush_group_filters(false);
                        if paw.refresh() {
                            cx.notify();
                        }
                        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
                        if paw.quit_after_stop
                            && let Some(stopped) = paw.snapshot.stop_result
                        {
                            paw.quit_after_stop = false;
                            if stopped {
                                cx.quit();
                            } else {
                                paw.navigate_to(Page::Settings);
                                cx.notify();
                            }
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        paw
    })
}

impl Paw {
    fn content_palette(&self) -> Palette {
        self.chrome_palette()
    }

    pub fn quit_pending(&self) -> bool {
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        {
            self.quit_after_stop
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        false
    }

    pub fn request_quit(&mut self, cx: &mut Context<Self>) {
        #[cfg(any(target_os = "linux", windows))]
        self.flush_group_filters(true);
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if let Some(desktop) = &self.desktop {
            if !self.quit_after_stop {
                self.quit_after_stop = true;
                #[cfg(any(
                    target_os = "linux",
                    windows,
                    all(target_os = "macos", feature = "macos-proxy-preview")
                ))]
                {
                    self.home_proxy_review = None;
                }
                self.snapshot.stop_result = None;
                desktop.stop();
            }
            return;
        }
        cx.quit();
    }

    fn start(&mut self) {
        let Some(profile) = self.profile.clone() else {
            self.error = Some(self.locale.message(Message::ChooseYaml).into());
            return;
        };
        self.start_profile(profile);
    }

    fn start_profile(&mut self, profile: PathBuf) {
        self.error = None;
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        {
            let Some(desktop) = self
                .desktop
                .as_ref()
                .filter(|_| self.binary.is_some() && !self.quit_after_stop)
            else {
                self.error = Some("Choose a Meow executable in Settings before starting.".into());
                return;
            };
            let snapshot = desktop.snapshot();
            if self.profile_apply_intent(&snapshot)
                != Some(ProfileApplyIntent::Cold(snapshot.probe_epoch))
            {
                return;
            }
            let result = if let Some((store, id)) = self.subscription_for(&profile) {
                desktop.start_subscription(store, id)
            } else {
                desktop.start(profile)
            };
            if result.is_ok() {
                self.pending_start_epoch = Some(snapshot.probe_epoch);
            }
            self.error = result.err().map(|e| e.to_string());
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        {
            let _ = profile;
            self.error =
                Some("Managed engine sessions are not enabled on this platform yet.".into());
        }
    }
    fn refresh(&mut self) -> bool {
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if let Some(desktop) = &self.desktop {
            let snap = desktop.snapshot();
            if self
                .pending_start_epoch
                .is_some_and(|epoch| snap.probe_epoch != epoch)
            {
                self.pending_start_epoch = None;
            }
            if self.snapshot.revision != snap.revision {
                if self.snapshot.profile != snap.profile
                    || snap.runtime_summary().map(|receipt| receipt.epoch)
                        != self.show_runtime_settings
                {
                    self.show_runtime_settings = None;
                }
                if self.pending_start_epoch.is_none()
                    && let Some(path) = self.first_import_start.as_deref()
                    && let Some(notice) = first_import_start_result(path, &snap)
                {
                    self.first_import_start = None;
                    if self.subscription_notice == Some(Message::SubscriptionImportStarting) {
                        self.subscription_notice = Some(notice);
                    }
                }
                #[cfg(any(target_os = "linux", target_os = "macos", windows))]
                {
                    if !matches!(&snap.engine, meow_paw::app::EngineStatus::Running { .. }) {
                        self.rule_sets_read_failed = false;
                    }
                    if self.snapshot.probe_epoch != snap.probe_epoch
                        || self.snapshot.profile != snap.profile
                        || snap.applying_profile.is_some()
                        || !matches!(snap.engine, meow_paw::app::EngineStatus::Running { .. })
                    {
                        self.connection_detail = None;
                        self.connection_detail_return = None;
                    }
                    if log_review_context_changed(&self.snapshot, &snap) {
                        self.log_review.reset_pause();
                    }
                }
                #[cfg(any(target_os = "linux", windows))]
                {
                    if self.snapshot.probe_epoch != snap.probe_epoch
                        || self.snapshot.profile != snap.profile
                    {
                        self.group_route_tools.clear();
                    }
                    if self.snapshot.profile != snap.profile {
                        self.restore_group_views(snap.profile.as_deref());
                    }
                }
                let reload_open_rules =
                    self.page == Page::Rules && entered_telemetry_session(&self.snapshot, &snap);
                self.snapshot = snap;
                if reload_open_rules {
                    if self.rule_sets_open {
                        self.request_rule_sets_once();
                    } else if self.snapshot.rules.is_none() {
                        self.read_rules();
                    }
                }
                return true;
            }
        }
        false
    }

    fn state(&self) -> (&'static str, Option<u16>) {
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        {
            session_phase(&self.snapshot.engine)
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        {
            ("Not enabled", None)
        }
    }

    fn engine_error(&self) -> Option<&str> {
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if let meow_paw::app::EngineStatus::Error(error) = &self.snapshot.engine {
            return Some(error);
        }
        None
    }

    fn issue(&self) -> Option<String> {
        if let Some(error) = self.engine_error() {
            return Some(error.to_owned());
        }
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        {
            if self.snapshot.provider_error.is_some() {
                return self.snapshot.provider_error.clone();
            }
            if self.snapshot.action_error.is_some() {
                return self.snapshot.action_error.clone();
            }
        }
        self.error.clone()
    }

    fn telemetry_placeholder(&self, title: Message, detail: Message) -> Div {
        let palette = self.content_palette();
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        let (title, detail) = telemetry_status_copy(&self.snapshot).unwrap_or((title, detail));
        empty_state::themed_panel(
            palette,
            match title {
                Message::Applying | Message::OverviewStarting | Message::Stopping => {
                    EmptyArt::Waiting
                }
                Message::OverviewEngineError => EmptyArt::Unavailable,
                _ => EmptyArt::NoTelemetry,
            },
            self.locale.message(title),
            self.locale.message(detail),
        )
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn request_rule_sets_once(&mut self) {
        if active_telemetry(&self.snapshot)
            && self.snapshot.rule_providers.is_none()
            && !self.snapshot.rule_provider_pending
        {
            self.rule_sets_read_failed = self
                .desktop
                .as_ref()
                .is_none_or(|desktop| desktop.read_rule_providers().is_err());
        }
    }

    fn read_rules(&mut self) {
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if active_telemetry(&self.snapshot) {
            self.error = self
                .desktop
                .as_ref()
                .and_then(|d| d.read_rules().err())
                .map(|e| e.to_string());
        }
    }

    fn reset_rules_scroll(&self) {
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        {
            self.rules_scroll.scroll_to_item(0, ScrollStrategy::Top);
            self.rules_scroll
                .0
                .borrow()
                .base_handle
                .set_offset(point(px(0.), px(0.)));
        }
    }

    fn rules(&self, width: Pixels, tools: &mut PageTools, cx: &mut Context<Self>) -> Div {
        let palette = self.content_palette();
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if active_telemetry(&self.snapshot) {
            let button = secondary_button(
                palette,
                "refresh-rules",
                self.locale.message(Message::RefreshRules),
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.read_rules();
                cx.notify();
            }));
            let rules_tab = subscription_button(
                "rules-tab",
                self.locale.message(Message::Rules),
                !self.rule_sets_open,
                cx,
            )
            .toggled(!self.rule_sets_open)
            .track_focus(&self.rules_tab_focus)
            .on_click(cx.listener(|this, _, window, cx| {
                this.rules_tab_focus.focus(window, cx);
                this.rule_sets_open = false;
                cx.notify();
            }));
            let rule_sets_tab = subscription_button(
                "rule-sets-tab",
                self.locale.message(Message::RuleSets),
                self.rule_sets_open,
                cx,
            )
            .toggled(self.rule_sets_open)
            .track_focus(&self.rule_sets_tab_focus)
            .on_click(cx.listener(|this, _, window, cx| {
                this.rule_sets_tab_focus.focus(window, cx);
                this.rule_sets_open = true;
                this.rule_sets_read_failed = false;
                this.request_rule_sets_once();
                cx.notify();
            }));
            let page = div().flex().flex_col().gap_3();
            // On very narrow windows keep the input useful instead of compressing it
            // between the fixed-width actions and count.
            let wrap = width < px(740.);
            let actions = div()
                .id("rules-toolbar")
                .flex()
                .when(wrap, |row| row.flex_wrap())
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_shrink_0()
                        .gap_2()
                        .child(rules_tab)
                        .child(rule_sets_tab),
                );
            if self.rule_sets_open {
                tools.toolbar = Some(actions.into_any_element());
                return page.child(self.rule_sets(cx));
            }
            return match &self.snapshot.rules {
                Some(rules) => {
                    let value = self.rule_filter.read(cx).value();
                    let pattern = self.search_pattern(Page::Rules, &value);
                    let results: Vec<(usize, usize)> = match &pattern {
                        page_search::Pattern::Plain(_) => {
                            meow_paw::rule_inspection::matching_rules(rules, &value)
                                .into_iter()
                                .map(|(line, _)| (line, line - 1))
                                .collect()
                        }
                        page_search::Pattern::Advanced(regex) => rules
                            .iter()
                            .enumerate()
                            .filter(|(_, rule)| regex.is_match(&rule.payload))
                            .map(|(index, _)| (index + 1, index))
                            .collect(),
                        page_search::Pattern::Invalid => Vec::new(),
                    };
                    let filter = div()
                        .flex()
                        .flex_1()
                        .when(wrap, |filter| filter.flex_basis(px(280.)))
                        .min_w_0()
                        .items_center()
                        .gap_2()
                        .child(page_shell::search_field(
                            "rules-payload-search",
                            &self.rule_filter,
                        ))
                        .child(page_search::options_menu(self, Page::Rules, cx))
                        .child(chip(
                            self.locale.rule_match_count(results.len(), rules.len()),
                            palette.accent,
                            palette.accent_fill,
                        ));
                    tools.actions = Some(button.into_any_element());
                    tools.toolbar = Some(actions.child(filter).into_any_element());
                    if matches!(pattern, page_search::Pattern::Invalid) {
                        return page.child(page_search::invalid_message(
                            self.locale,
                            self.content_palette(),
                        ));
                    }
                    if results.is_empty() {
                        let (title, detail) = rule_empty_copy(rules.len());
                        return page.child(empty_state::themed_panel(
                            palette,
                            if rules.is_empty() {
                                EmptyArt::NoTelemetry
                            } else {
                                EmptyArt::NoMatches
                            },
                            self.locale.message(title),
                            self.locale.message(detail),
                        ));
                    }
                    tools.body_mode = page_shell::BodyMode::FullBleed;
                    let scrolled = self.rules_scroll.0.borrow().base_handle.offset().y < px(-120.);
                    tools.scroll_top = page_shell::scroll_top_button(
                        scrolled,
                        self.locale,
                        self.chrome_palette(),
                        cx.listener(|this, _, _, cx| {
                            this.reset_rules_scroll();
                            cx.notify();
                        }),
                    );
                    let rules = std::sync::Arc::clone(rules);
                    let total = results.len();
                    let list = uniform_list("rules-virtual-list", total, move |range, _, _| {
                        range
                            .map(|slot| {
                                let (line, index) = results[slot];
                                let rule = &rules[index];
                                rule_row(
                                    div().text_color(rgb(palette.muted)).child(line.to_string()),
                                    div()
                                        .truncate()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(rule.kind.clone()),
                                    div().truncate().text_color(rgb(palette.muted)).child(
                                        if rule.payload.is_empty() {
                                            "—".into()
                                        } else {
                                            rule.payload.clone()
                                        },
                                    ),
                                    div().truncate().child(rule.proxy.clone()),
                                )
                                .h(px(34.))
                                .border_b_1()
                                .border_color(rgb(palette.line))
                            })
                            .collect()
                    })
                    .flex_1()
                    .min_h_0()
                    .track_scroll(&self.rules_scroll);
                    let table = themed_card(palette)
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .child(
                            rule_row(
                                section_label(
                                    palette,
                                    self.locale.message(Message::RuleLineColumn),
                                ),
                                section_label(
                                    palette,
                                    self.locale.message(Message::RuleTypeColumn),
                                ),
                                section_label(
                                    palette,
                                    self.locale.message(Message::RuleMatchColumn),
                                ),
                                section_label(
                                    palette,
                                    self.locale.message(Message::RulePolicyColumn),
                                ),
                            )
                            .id("rules-table-header")
                            .test_support()
                            .flex_shrink_0()
                            .bg(rgb(palette.accent_fill))
                            .rounded_md(),
                        )
                        .child(list);
                    page.flex_1().min_h_0().child(table)
                }
                None => {
                    tools.actions = Some(button.into_any_element());
                    tools.toolbar = Some(actions.into_any_element());
                    page.child(empty_state::themed_panel(
                        palette,
                        EmptyArt::Unavailable,
                        self.locale.message(Message::NoRuleSnapshot),
                        self.locale.message(Message::RefreshRulesDetail),
                    ))
                }
            };
        }
        let _ = (width, tools, cx);
        self.telemetry_placeholder(Message::NoRunningSession, Message::StartToViewRules)
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn rule_sets(&self, cx: &mut Context<Self>) -> Div {
        let palette = self.content_palette();
        let pending = self.snapshot.rule_provider_pending;
        let refreshing = matches!(
            self.snapshot.rule_provider_refresh,
            meow_paw::app::RuleProviderRefresh::Queued(_)
                | meow_paw::app::RuleProviderRefresh::Running(_)
        );
        let read = subscription_button(
            "read-rule-sets",
            self.locale.message(if pending {
                Message::ReadingRuleSets
            } else {
                Message::ReadRuleSets
            }),
            false,
            cx,
        )
        .track_focus(&self.rule_sets_read_focus)
        .disabled(pending || refreshing)
        .when(pending, |read| read.opacity(0.65))
        .on_click(cx.listener(|this, _, _, cx| {
            if this.snapshot.rule_provider_pending {
                return;
            }
            this.rule_sets_read_failed = this
                .desktop
                .as_ref()
                .is_none_or(|desktop| desktop.read_rule_providers().is_err());
            cx.notify();
        }));
        let mut panel = themed_card(palette)
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.locale.message(Message::RuleSets)),
                    )
                    .child(read),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(self.locale.message(Message::RuleSetRefreshScope)),
            );
        if self.rule_sets_read_failed || self.snapshot.rule_provider_error.is_some() {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.error))
                    .child(self.locale.message(Message::RuleSetsUnavailable)),
            );
        }
        match &self.snapshot.rule_providers {
            None if !pending
                && !self.rule_sets_read_failed
                && self.snapshot.rule_provider_error.is_none() =>
            {
                panel.child(
                    div()
                        .text_sm()
                        .text_color(rgb(palette.muted))
                        .child(self.locale.message(Message::RuleSetsNotLoaded)),
                )
            }
            None => panel,
            Some(providers) if providers.is_empty() => panel.child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(self.locale.message(Message::RuleSetsEmpty)),
            ),
            Some(providers) => panel.children(providers.iter().enumerate().map(
                |(index, (name, provider))| {
                    let hidden = self.locale.message(Message::RuleSetRedacted);
                    let safe = |value: &str| safe_rule_set_text(value, hidden);
                    let mut details = format!(
                        "{} / {} · {}: {}",
                        safe(&provider.behavior),
                        safe(&provider.format),
                        self.locale.message(Message::RuleSetSource),
                        safe(&provider.vehicle_type)
                    );
                    if let Some(count) = provider.rule_count {
                        details.push_str(&format!(
                            " · {}: {}",
                            self.locale.message(Message::RuleSetCount),
                            count
                        ));
                    }
                    if let Some(updated) = &provider.updated_at {
                        details.push_str(&format!(
                            " · {}: {}",
                            self.locale.message(Message::RuleSetUpdated),
                            safe(updated)
                        ));
                    }
                    let label = safe(name);
                    let refresh = self.rule_set_refresh(name, &label, index, cx);
                    div()
                        .border_t_1()
                        .border_color(rgb(palette.line))
                        .pt_2()
                        .min_w_0()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .justify_between()
                                .gap_2()
                                .child(div().min_w_0().font_weight(FontWeight::MEDIUM).child(label))
                                .child(refresh),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(rgb(palette.muted))
                                .child(details),
                        )
                        .children(self.rule_set_refresh_feedback(name))
                },
            )),
        }
    }

    fn logs(&self, viewport: Pixels, tools: &mut PageTools, cx: &mut Context<Self>) -> Div {
        let palette = self.content_palette();
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if active_telemetry(&self.snapshot)
            && let Some(history) = self.snapshot.logs.as_ref()
        {
            let entries = self.log_review.entries(|| history.recent());
            let query = self.log_filter.read(cx).value();
            let pattern = self.search_pattern(Page::Logs, &query);
            let visible = match &pattern {
                page_search::Pattern::Plain(_) => {
                    self.log_review.visible(&entries, &query, self.log_level)
                }
                page_search::Pattern::Advanced(regex) => {
                    let mut found: Vec<_> = entries
                        .iter()
                        .filter(|entry| {
                            self.log_level.matches(&entry.level)
                                && regex.is_match(&log_row_text(entry))
                        })
                        .collect();
                    if self.log_review.order == LogOrder::OldestFirst {
                        found.reverse();
                    }
                    found
                }
                page_search::Pattern::Invalid => Vec::new(),
            };
            let paused = self.log_review.paused.is_some();
            let guidance = log_stream_guidance(history.state(), self.locale);
            let retry_context = self.snapshot.clone();
            let retry_history = history.clone();
            let retry = subscription_button(
                "retry-logs",
                match self.locale {
                    Locale::En => "Retry",
                    Locale::ZhCn => "重试",
                },
                false,
                cx,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.refresh();
                if !log_review_context_changed(&retry_context, &this.snapshot)
                    && let Some(desktop) = &this.desktop
                {
                    this.error = desktop
                        .retry_logs(retry_context.probe_epoch, retry_history.clone())
                        .err()
                        .map(|e| e.to_string());
                }
                cx.notify();
            }));
            let pause_context = self.snapshot.clone();
            let pause = subscription_button(
                "log-pause",
                self.locale.message(if paused {
                    Message::ResumeLogs
                } else {
                    Message::PauseLogs
                }),
                paused,
                cx,
            )
            .track_focus(&self.log_pause_focus)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.log_pause_focus.focus(window, cx);
                this.refresh();
                if !log_review_context_changed(&pause_context, &this.snapshot)
                    && let Some(history) = this.snapshot.logs.as_ref()
                {
                    this.log_review.toggle_pause(|| history.recent());
                }
                cx.notify();
            }));
            let order = subscription_button(
                "log-order",
                self.locale.message(self.log_review.order.label()),
                false,
                cx,
            )
            .track_focus(&self.log_order_focus)
            .on_click(cx.listener(|this, _, window, cx| {
                this.log_order_focus.focus(window, cx);
                this.log_review.order.toggle();
                cx.notify();
            }));
            let clear_context = self.snapshot.clone();
            let clear = subscription_button(
                "clear-logs",
                self.locale.message(if paused {
                    Message::ClearLiveLogs
                } else {
                    Message::ClearLogs
                }),
                false,
                cx,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.refresh();
                if !log_review_context_changed(&clear_context, &this.snapshot)
                    && let Some(history) = this.snapshot.logs.as_ref()
                {
                    history.clear();
                }
                cx.notify();
            }));
            tools.actions = Some(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(pause)
                    .child(order)
                    .child(clear)
                    .into_any_element(),
            );
            let panel = div()
                .flex()
                .flex_col()
                .gap_3()
                .when(paused, |panel| {
                    panel.child(
                        div()
                            .text_sm()
                            .text_color(rgb(palette.muted))
                            .child(self.locale.message(Message::LogsPausedCaption)),
                    )
                })
                .when_some(guidance, |panel, (title, detail)| {
                    panel.child(telemetry_empty_state(palette, title, detail))
                })
                .when(
                    history.state() == meow_paw::app::LogStreamState::Unavailable,
                    |panel| panel.child(retry),
                );
            let level_filters = div().flex().flex_wrap().gap_1().children(
                LogLevelFilter::ALL
                    .into_iter()
                    .enumerate()
                    .map(|(index, level)| {
                        let selected = self.log_level == level;
                        subscription_button(
                            ("log-level-filter", index),
                            self.locale.message(level.label()),
                            selected,
                            cx,
                        )
                        .toggled(selected)
                        .px_2()
                        .py_1()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.log_level = level;
                            cx.notify();
                        }))
                    }),
            );
            tools.toolbar = Some(
                div()
                    .id("log-filters-toolbar")
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(level_filters)
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w(px(175.))
                            .items_center()
                            .gap_1()
                            .when(viewport < px(740.), |row| {
                                row.flex_basis(gpui_kit::relative(1.))
                            })
                            .child(page_shell::search_field(
                                "logs-filter-field",
                                &self.log_filter,
                            ))
                            .child(page_search::options_menu(self, Page::Logs, cx)),
                    )
                    .child(chip(
                        self.locale.visible_log_count(visible.len(), entries.len()),
                        palette.accent,
                        palette.accent_fill,
                    ))
                    .into_any_element(),
            );
            if matches!(pattern, page_search::Pattern::Invalid) {
                return panel.child(page_search::invalid_message(self.locale, palette));
            }
            if entries.is_empty() && (paused || guidance.is_none()) {
                return panel.child(empty_state::themed_panel(
                    palette,
                    if paused {
                        EmptyArt::NoTelemetry
                    } else {
                        EmptyArt::Waiting
                    },
                    self.locale.message(if paused {
                        Message::PausedLogsEmpty
                    } else {
                        Message::WaitingForLogs
                    }),
                    self.locale.message(if paused {
                        Message::PausedLogsEmptyDetail
                    } else {
                        Message::WaitingForLogsDetail
                    }),
                ));
            }
            if entries.is_empty() {
                return panel;
            }
            if visible.is_empty() {
                return panel.child(empty_state::themed_panel(
                    palette,
                    EmptyArt::NoMatches,
                    self.locale.message(Message::NoMatchingLogs),
                    self.locale.message(Message::LogFilterDetail),
                ));
            }
            let stacked = stack_log_entry_metadata(viewport);
            let query = query.trim().to_lowercase();
            return panel.child(themed_card(palette).children(
                visible.into_iter().enumerate().map(|(index, entry)| {
                    let color = match entry.level.as_str() {
                        "error" => palette.error,
                        "warn" => palette.warn,
                        "debug" => palette.muted,
                        _ => palette.accent,
                    };
                    let [time_matches, level_matches, message_matches] = match &pattern {
                        page_search::Pattern::Advanced(regex) => {
                            page_search::log_highlights(regex, entry)
                        }
                        _ => log_match_ranges(entry, &query),
                    };
                    let metadata = div()
                        .id(("log-entry-metadata", index))
                        .test_support()
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .gap_2()
                        .when(!stacked, |metadata| metadata.w(px(138.)))
                        .child(
                            div()
                                .when(!stacked, |time| time.w(px(70.)))
                                .text_sm()
                                .text_color(rgb(palette.muted))
                                .child(highlighted_log_text(
                                    palette,
                                    entry.time.clone(),
                                    time_matches,
                                )),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .rounded_md()
                                .px_2()
                                .py_1()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(color))
                                .bg(rgb(palette.canvas))
                                .child(highlighted_log_text(
                                    palette,
                                    entry.level.clone(),
                                    level_matches,
                                )),
                        );
                    let message = div()
                        .id(("log-entry-message", index))
                        .test_support()
                        .min_w_0()
                        .when(stacked, |message| message.w_full())
                        .when(!stacked, |message| message.flex_1())
                        .text_sm()
                        .child(highlighted_log_text(
                            palette,
                            entry.message.clone(),
                            message_matches,
                        ));
                    div()
                        .flex()
                        .items_start()
                        .when(stacked, |row| row.flex_col().gap_1())
                        .when(!stacked, |row| row.gap_2())
                        .py_1()
                        .border_b_1()
                        .border_color(rgb(palette.line))
                        .child(metadata)
                        .child(message)
                }),
            ));
        }
        let _ = (viewport, tools, cx);
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if active_telemetry(&self.snapshot) {
            return empty_state::themed_panel(
                palette,
                EmptyArt::Waiting,
                self.locale.message(Message::WaitingForLogs),
                self.locale.message(Message::WaitingForLogsDetail),
            );
        }
        self.telemetry_placeholder(Message::NoRunningSession, Message::StartToViewLogs)
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn desktop_available(&self) -> bool {
        self.desktop.is_some()
    }

    fn page_issue_banner(&self, cx: &mut Context<Self>) -> Option<Div> {
        let palette = self.content_palette();
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if let meow_paw::app::EngineStatus::MixedPortInUse { port } = self.snapshot.engine {
            // A failed bind is authoritative, not a reason to take over the
            // existing listener or quietly switch to a different port.
            return Some(self.mixed_port_conflict(port, cx));
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        let _ = cx;
        #[cfg(any(target_os = "linux", windows))]
        if self.page == Page::Overview && self.engine_error().is_some() {
            return Some(self.overview_engine_error(cx));
        }
        self.issue().map(|issue| {
            div()
                .p_3()
                .mb_3()
                .rounded_md()
                .bg(rgb(palette.error_fill))
                .text_color(rgb(palette.error))
                .child(issue)
        })
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn mixed_port_conflict(&self, port: u16, cx: &mut Context<Self>) -> Div {
        let palette = self.content_palette();
        let message = match self.locale {
            Locale::En => format!("Local proxy port 127.0.0.1:{port} is already in use."),
            Locale::ZhCn => format!("本地代理端口 127.0.0.1:{port} 已被占用。"),
        };
        let guidance = self.locale.message(Message::MixedProxyPortConflictHelp);
        let banner = div()
            .id("mixed-proxy-port-conflict")
            .test_support()
            .p_3()
            .mb_3()
            .rounded_md()
            .bg(rgb(palette.error_fill))
            .text_color(rgb(palette.error))
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .min_w_0()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(message))
                    .child(div().text_sm().child(guidance)),
            )
            .when(self.page != Page::Settings, |banner| {
                banner.child(
                    semantic_secondary_button(
                        palette,
                        "mixed-proxy-port-settings",
                        self.locale.message(Message::MixedProxyPortOpenSettings),
                    )
                    .on_click(cx.listener(|this, event, window, cx| {
                        if matches!(event, ClickEvent::Keyboard(_)) {
                            cx.stop_propagation();
                        }
                        this.navigate_to(Page::Settings);
                        this.settings_port_shortcut = true;
                        this.mixed_port_input.focus_handle(cx).focus(window, cx);
                        cx.notify();
                    })),
                )
            });
        div().child(banner)
    }

    /// Route a tray destination through the same cleanup as sidebar navigation.
    pub(crate) fn navigate_from_tray(
        &mut self,
        page: Page,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        debug_assert!(matches!(page, Page::Proxies | Page::Settings));
        self.navigate_to(page);
        if !self.subscription_busy && self.subscription_rename.is_some() {
            self.cancel_rename(window, cx);
        }
        cx.notify();
    }

    fn navigate_to(&mut self, page: Page) {
        if self.page != page {
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            {
                self.settings_port_shortcut = false;
                self.show_runtime_settings = None;
            }
            #[cfg(any(
                target_os = "linux",
                windows,
                all(target_os = "macos", feature = "macos-proxy-preview")
            ))]
            {
                self.home_proxy_review = None;
            }
            self.revealed_local_profile_path = None;
            self.file_picker.leave_page();
            self.file_picker_task = None;
            self.page = page;
        }
    }

    fn file_picker_status(&self, kind: file_picker::Kind) -> Option<impl IntoElement> {
        let palette = self.content_palette();
        let (message, color) = if self.file_picker.waiting(kind) {
            (Message::FilePickerWaiting, palette.muted)
        } else {
            (
                match self.file_picker.failure(kind)? {
                    file_picker::Failure::Backend => Message::FilePickerFailed,
                    file_picker::Failure::NoLocalFile => Message::FilePickerNoLocalFile,
                },
                palette.error,
            )
        };
        Some(
            div()
                .id("file-picker-status")
                .test_support()
                .text_sm()
                .text_color(rgb(color))
                .child(self.locale.message(message)),
        )
    }

    fn file_picker_caption(&self, kind: file_picker::Kind, normal: Message) -> &'static str {
        self.locale.message(if self.file_picker.waiting(kind) {
            Message::FilePickerCancelWait
        } else {
            normal
        })
    }

    fn choose_file(&mut self, kind: file_picker::Kind, cx: &mut Context<Self>) {
        if self.file_picker.cancel_wait(kind) {
            self.file_picker_task = None;
            cx.notify();
            return;
        }
        let Some(request) = self.file_picker.begin(kind) else {
            return;
        };
        cx.notify();
        let current = match kind {
            file_picker::Kind::Engine => self.binary.clone(),
            file_picker::Kind::Profile => self.profile.clone(),
        };
        let selection = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(
                self.locale
                    .message(match kind {
                        file_picker::Kind::Engine => Message::ChooseMeowExecutable,
                        file_picker::Kind::Profile => Message::ChooseYaml,
                    })
                    .into(),
            ),
        });
        self.file_picker_task = Some(cx.spawn(async move |weak, cx| {
            let reply = file_picker::Completion::from_reply(selection.await);
            let _ = weak.update(cx, |paw: &mut Paw, cx| {
                let Some(reply) = paw.file_picker.finish(request, reply) else {
                    return;
                };
                if let file_picker::Completion::Selected(path) = reply {
                    match kind {
                        file_picker::Kind::Engine if paw.binary == current => {
                            paw.choose_binary(path)
                        }
                        file_picker::Kind::Profile if paw.profile == current => {
                            paw.select_local_profile(path)
                        }
                        _ => {}
                    }
                }
                cx.notify();
            });
        }));
    }

    fn subscription_for(
        &self,
        path: &std::path::Path,
    ) -> Option<(SubscriptionStore, SubscriptionId)> {
        let store = SubscriptionStore::new(self.preferences.subscription_dir()?);
        let id = store.id_for_record(path)?;
        Some((store, id))
    }

    fn load_subscription_metadata(&mut self, cx: &mut Context<Self>) {
        if self.subscription_metadata_started {
            return;
        }
        self.subscription_metadata_started = true;
        let Some(dir) = self.preferences.subscription_dir() else {
            return;
        };
        let paths = self.subscription_paths.clone();
        cx.spawn(async move |weak, cx| {
            for chunk in paths.chunks(METADATA_BATCH_SIZE) {
                let chunk = chunk.to_vec();
                let dir = dir.clone();
                let batch: Vec<_> = cx
                    .background_executor()
                    .spawn(async move {
                        let store = SubscriptionStore::new(dir);
                        chunk
                            .into_iter()
                            .map(|path| {
                                let metadata = store
                                    .id_for_record(&path)
                                    .and_then(|id| store.metadata(id).ok());
                                (path, metadata)
                            })
                            .collect()
                    })
                    .await;
                if weak
                    .update(cx, |paw, cx| {
                        merge_subscription_metadata(
                            &mut paw.subscription_metadata,
                            &paw.subscription_paths,
                            batch,
                        );
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    fn subscription_removal_blocked(&self, path: &std::path::Path) -> bool {
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if let Some(desktop) = &self.desktop {
            let snapshot = desktop.snapshot();
            if self.pending_start_epoch.is_some()
                || !subscription_mutation_has_stable_session(&snapshot)
                || removal_has_profile_reference(
                    path,
                    self.profile.as_deref(),
                    self.preferences.profiles(),
                    snapshot.profile.as_deref(),
                    snapshot.applying_profile.as_deref(),
                )
            {
                return true;
            }
        }
        removal_has_profile_reference(
            path,
            self.profile.as_deref(),
            self.preferences.profiles(),
            None,
            None,
        )
    }

    fn subscription_detach_blocked(&self, path: &std::path::Path) -> bool {
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if let Some(desktop) = &self.desktop {
            let snapshot = desktop.snapshot();
            if self.pending_start_epoch.is_some()
                || !subscription_mutation_has_stable_session(&snapshot)
                || removal_has_profile_reference(
                    path,
                    self.profile.as_deref(),
                    &[],
                    snapshot.profile.as_deref(),
                    snapshot.applying_profile.as_deref(),
                )
            {
                return true;
            }
        }
        removal_has_profile_reference(path, self.profile.as_deref(), &[], None, None)
    }

    fn prepare_subscription_removal(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.subscription_busy
            || self.subscription_removal.is_some()
            || self.subscription_rename.is_some()
            || self.subscription_entry_open
        {
            return;
        }
        self.subscription_notice = None;
        if self.subscription_removal_blocked(&path) {
            self.subscription_notice = Some(Message::SubscriptionRemoveBlocked);
        } else if let Some((mut store, id)) = self.subscription_for(&path) {
            match store.prepare_removal(id) {
                Ok(snapshot) => {
                    self.subscription_removal = Some((path, snapshot));
                    self.subscription_removal_focus.focus(window, cx);
                }
                Err(error) => {
                    self.subscription_notice = Some(subscription_write_feedback(
                        error,
                        Message::SubscriptionRemoveFailed,
                    ))
                }
            }
        }
        cx.notify();
    }

    fn confirm_subscription_removal(&mut self, cx: &mut Context<Self>) {
        let Some((path, snapshot)) = self.subscription_removal.take() else {
            return;
        };
        if self.subscription_busy {
            self.subscription_notice = Some(Message::SubscriptionWriteConflict);
        } else if self.subscription_removal_blocked(&path) {
            self.subscription_notice = Some(Message::SubscriptionRemoveBlocked);
        } else if let Some((mut store, id)) = self.subscription_for(&path) {
            match self
                .preferences
                .with_unreferenced_profile(&path, || store.remove_if_unchanged(id, &snapshot))
            {
                Ok(()) => {
                    self.subscription_paths.retain(|p| p != &path);
                    self.subscription_metadata.remove(&path);
                    self.subscription_notice = Some(Message::SubscriptionRemoved);
                }
                Err(error) => {
                    self.subscription_notice =
                        Some(if error.kind() == std::io::ErrorKind::AlreadyExists {
                            Message::SubscriptionRemoveBlocked
                        } else {
                            subscription_write_feedback(error, Message::SubscriptionRemoveFailed)
                        });
                }
            }
        } else {
            self.subscription_notice = Some(Message::SubscriptionRemoveFailed);
        }
        cx.notify();
    }

    fn cancel_subscription(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.subscription_busy {
            return;
        }
        self.subscription_url_revision = self.subscription_url_revision.wrapping_add(1);
        self.subscription_url
            .as_ref()
            .unwrap()
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.subscription_entry_open = false;
        self.subscription_notice = None;
        if self.page == Page::Profiles && self.preferences.subscription_dir().is_some() {
            self.subscription_add_focus.focus(window, cx);
        }
        cx.notify();
    }

    fn cancel_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.subscription_busy {
            return;
        }
        self.subscription_name
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.subscription_rename = None;
        self.subscription_notice = None;
        if self.page == Page::Profiles && !self.subscription_busy {
            self.subscription_add_focus.focus(window, cx);
        }
        cx.notify();
    }

    fn save_rename(&mut self, cx: &mut Context<Self>) {
        if self.subscription_busy {
            return;
        }
        let Some(path) = self.subscription_rename.clone() else {
            return;
        };
        let Some((mut store, id)) = self.subscription_for(&path) else {
            return;
        };
        let name = self.subscription_name.read(cx).value().to_string();
        if !subscription_name_valid(&name) {
            self.subscription_notice = Some(Message::SubscriptionNameTooLong);
            cx.notify();
            return;
        }
        self.subscription_busy = true;
        self.subscription_busy_message = Message::SavingSubscriptionName;
        self.subscription_notice = None;
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { store.rename(id, &name) })
                .await;
            let _ = weak.update(cx, |paw, cx| {
                paw.subscription_busy = false;
                match result {
                    Ok(metadata) => {
                        paw.subscription_metadata.insert(path, Some(metadata));
                        paw.subscription_rename = None;
                    }
                    Err(error) => {
                        if paw.page != Page::Profiles {
                            paw.subscription_rename = None;
                        }
                        paw.subscription_notice = Some(subscription_write_feedback(
                            error,
                            Message::SubscriptionNameSaveFailed,
                        ));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn subscription_proxy_port(&self) -> Option<u16> {
        self.preferences
            .subscription_use_proxy()
            .then(|| self.state().1)
            .flatten()
    }

    fn import_subscription(&mut self, cx: &mut Context<Self>) {
        if self.subscription_busy {
            return;
        }
        let Some(dir) = self.preferences.subscription_dir() else {
            return;
        };
        let url = self
            .subscription_url
            .as_ref()
            .unwrap()
            .read(cx)
            .value()
            .to_string();
        if !valid_subscription_url(&url) {
            self.subscription_notice = Some(Message::InvalidSubscriptionUrl);
            cx.notify();
            return;
        }
        let revision = self.subscription_url_revision;
        let proxy_port = self.subscription_proxy_port();
        self.subscription_busy = true;
        self.subscription_busy_message = Message::DownloadingSubscription;
        self.subscription_notice = None;
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let mut result = Some(
                cx.background_executor()
                    .spawn(async move {
                        let candidate = subscription::fetch_via_proxy(&url, proxy_port)
                            .map_err(subscription_download_feedback)?;
                        let mut store = SubscriptionStore::new(dir);
                        let id = store
                            .import(&url, candidate, RefreshPolicy::default())
                            .map_err(|error| {
                                subscription_write_feedback(error, Message::SubscriptionSaveFailed)
                            })?;
                        Ok((store.record_path(id), store.metadata(id).ok()))
                    })
                    .await,
            );
            let Ok(handle) = weak.update(cx, |paw, _| paw.subscription_window) else {
                return;
            };
            let _ = handle.update(cx, |_, window, cx| {
                let _ = weak.update(cx, |paw, cx| {
                    paw.finish_subscription_import(
                        result.take().unwrap(),
                        revision,
                        Some(window),
                        cx,
                    );
                });
            });
            if let Some(result) = result {
                let _ = weak.update(cx, |paw, cx| {
                    paw.finish_subscription_import(result, revision, None, cx);
                });
            }
        })
        .detach();
    }

    fn finish_subscription_import(
        &mut self,
        result: Result<(PathBuf, Option<SubscriptionMetadata>), Message>,
        revision: u64,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        self.subscription_busy = false;
        let effect = import_editor_effect(
            revision,
            self.subscription_url_revision,
            self.subscription_entry_open,
            result.as_ref().err().copied(),
        );
        match result {
            Ok((path, metadata)) => {
                if !self.subscription_paths.contains(&path) {
                    self.subscription_paths.push(path.clone());
                }
                self.subscription_metadata.insert(path.clone(), metadata);
                self.subscription_notice = Some(Message::SubscriptionSaved);
                if effect == ImportEditorEffect::Clear {
                    if let Some(window) = window {
                        self.subscription_url
                            .as_ref()
                            .unwrap()
                            .update(cx, |input, cx| input.set_value("", window, cx));
                    } else {
                        // The window was closed; discard the input and recreate it on rebind.
                        self.subscription_url = None;
                    }
                    self.subscription_entry_open = false;
                    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
                    self.start_first_import(path);
                }
            }
            Err(_) => {
                if let ImportEditorEffect::Failure(message) = effect {
                    self.subscription_notice = Some(message);
                }
            }
        }
        cx.notify();
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn start_first_import(&mut self, path: PathBuf) {
        let Some(desktop) = self.desktop.as_ref() else {
            return;
        };
        let snapshot = desktop.snapshot();
        if self.profile.is_some()
            || snapshot.profile.is_some()
            || !matches!(snapshot.engine, meow_paw::app::EngineStatus::Stopped)
            || self.profile_apply_intent(&snapshot)
                != Some(ProfileApplyIntent::Cold(snapshot.probe_epoch))
        {
            return;
        }
        self.select_local_profile(path.clone());
        if self.profile.as_ref() == Some(&path) {
            self.start_profile(path.clone());
            if self.pending_start_epoch.is_some() {
                self.first_import_start = Some(path);
                self.subscription_notice = Some(Message::SubscriptionImportStarting);
            }
        }
    }

    // Recheck a known unreadable managed record without sending any provider request.
    fn check_saved_subscription(&mut self, id: SubscriptionId, cx: &mut Context<Self>) {
        self.run_subscription_task(
            Message::CheckingSavedSubscription,
            Message::SavedSubscriptionReadable,
            cx,
            move |store| {
                let metadata = store
                    .metadata(id)
                    .map_err(|_| Message::SubscriptionReadFailed)?;
                Ok((store.record_path(id), Some(metadata)))
            },
        );
    }

    fn refresh_subscription(&mut self, id: SubscriptionId, cx: &mut Context<Self>) {
        if self.subscription_busy || self.subscription_rename.is_some() {
            return;
        }
        let Some(dir) = self.preferences.subscription_dir() else {
            return;
        };
        let mut store = SubscriptionStore::new(dir);
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        let target = self
            .desktop
            .as_ref()
            .and_then(|desktop| desktop.subscription_refresh_target(&store.record_path(id)));
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        let was_active = self.desktop.as_ref().is_some_and(|desktop| {
            desktop.snapshot().profile.as_deref() == Some(store.record_path(id).as_path())
        });
        let proxy_port = self.subscription_proxy_port();
        self.subscription_busy = true;
        self.subscription_busy_message = Message::DownloadingSubscription;
        self.subscription_notice = None;
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { subscription_batch::refresh_saved(&mut store, id, proxy_port) })
                .await;
            let admission = weak.update(cx, |paw, cx| {
                let notice = match result {
                    Ok(saved) => {
                        let path = saved.path();
                        if !paw.subscription_paths.contains(&path) {
                            paw.subscription_paths.push(path.clone());
                        }
                        paw.subscription_metadata
                            .insert(path, Some(saved.metadata()));
                        let notice = Message::SubscriptionRefreshed;
                        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
                        let notice = if let Some(target) = target {
                            if let Some(pending) = paw.desktop.as_ref().and_then(|desktop| {
                                desktop.apply_refreshed_subscription(target, saved)
                            }) {
                                paw.subscription_busy_message =
                                    Message::ApplyingRefreshedSubscription;
                                cx.notify();
                                return Some(pending);
                            }
                            Message::SubscriptionRefreshedNotApplied
                        } else if was_active
                            || paw.desktop.as_ref().is_some_and(|desktop| {
                                desktop.snapshot().profile.as_deref()
                                    == Some(saved.path().as_path())
                            })
                        {
                            Message::SubscriptionRefreshedNotApplied
                        } else {
                            notice
                        };
                        notice
                    }
                    Err(notice) => notice,
                };
                paw.subscription_busy = false;
                paw.subscription_notice = Some(notice);
                cx.notify();
                #[cfg(any(target_os = "linux", target_os = "macos", windows))]
                {
                    None
                }
            });
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            if let Ok(Some(pending)) = admission {
                use meow_paw::app::SubscriptionRefreshOutcome;
                let notice = loop {
                    match pending.try_outcome() {
                        Some(SubscriptionRefreshOutcome::Applied) => {
                            break Message::SubscriptionRefreshedAndApplied;
                        }
                        Some(SubscriptionRefreshOutcome::NotApplied) => {
                            break Message::SubscriptionRefreshedNotApplied;
                        }
                        Some(SubscriptionRefreshOutcome::Unconfirmed) => {
                            break Message::SubscriptionRefreshedUnconfirmed;
                        }
                        None => {
                            cx.background_executor()
                                .timer(Duration::from_millis(50))
                                .await
                        }
                    }
                };
                let _ = weak.update(cx, |paw, cx| {
                    paw.subscription_busy = false;
                    paw.subscription_notice = Some(notice);
                    cx.notify();
                });
            }
            #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
            let _ = admission;
        })
        .detach();
    }

    fn run_subscription_task(
        &mut self,
        pending: Message,
        success: Message,
        cx: &mut Context<Self>,
        job: impl FnOnce(
            &mut SubscriptionStore,
        ) -> Result<(PathBuf, Option<SubscriptionMetadata>), Message>
        + Send
        + 'static,
    ) {
        let Some(dir) = self.preferences.subscription_dir() else {
            return;
        };
        if self.subscription_busy {
            return;
        }
        self.subscription_busy = true;
        self.subscription_busy_message = pending;
        self.subscription_notice = None;
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { job(&mut SubscriptionStore::new(dir)) })
                .await;
            let _ = weak.update(cx, |paw, cx| {
                paw.subscription_busy = false;
                match result {
                    Ok((path, metadata)) => {
                        if !paw.subscription_paths.contains(&path) {
                            paw.subscription_paths.push(path.clone());
                        }
                        paw.subscription_metadata.insert(path, metadata);
                        paw.subscription_notice = Some(success);
                    }
                    Err(notice) => paw.subscription_notice = Some(notice),
                }
                cx.notify();
            });
        })
        .detach();
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn profile_apply_intent(
        &self,
        snapshot: &meow_paw::app::Snapshot,
    ) -> Option<ProfileApplyIntent> {
        if !self.desktop_available()
            || self.binary.is_none()
            || self.quit_pending()
            || self.pending_start_epoch == Some(snapshot.probe_epoch)
            || snapshot.apply_pending()
        {
            return None;
        }
        use meow_paw::app::EngineStatus;
        match snapshot.engine {
            EngineStatus::Stopped
            | EngineStatus::Error(_)
            | EngineStatus::MixedPortInUse { .. } => {
                Some(ProfileApplyIntent::Cold(snapshot.probe_epoch))
            }
            EngineStatus::Running { .. } => Some(ProfileApplyIntent::Live(snapshot.probe_epoch)),
            EngineStatus::Starting | EngineStatus::Stopping => None,
        }
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn apply_local_profile(&mut self, path: PathBuf, intent: ProfileApplyIntent) {
        if self.page != Page::Profiles
            || (self.profile.as_ref() != Some(&path)
                && !self.preferences.profiles().contains(&path)
                && !self.subscription_paths.contains(&path))
        {
            return;
        }
        if self.subscription_for(&path).is_some()
            && self
                .subscription_metadata
                .get(&path)
                .is_some_and(Option::is_none)
        {
            return;
        }
        let Some(desktop) = &self.desktop else {
            return;
        };
        let snapshot = desktop.snapshot();
        if self.profile_apply_intent(&snapshot) != Some(intent) {
            return;
        }
        if matches!(intent, ProfileApplyIntent::Cold(_)) {
            self.start_profile(path);
            return;
        }
        let result = if let Some((store, id)) = self.subscription_for(&path) {
            desktop.apply_subscription(store, id)
        } else {
            desktop.apply_profile(path)
        };
        self.error = result.err().map(|error| error.to_string());
    }

    fn select_local_profile(&mut self, path: PathBuf) {
        if !path.is_file() {
            self.error = Some(self.locale.message(Message::ChooseExistingYaml).into());
            return;
        }
        let path = std::path::absolute(&path).unwrap_or(path);
        if let Some((mut store, id)) = self.subscription_for(&path) {
            let result = store.prepare_removal(id).and_then(|snapshot| {
                self.preferences
                    .remember_checked(false, &path, || store.check_unchanged(id, &snapshot))
            });
            if result.is_err() {
                self.error = Some(
                    self.locale
                        .message(Message::SubscriptionWriteConflict)
                        .into(),
                );
                return;
            }
        } else {
            self.remember_selection(false, &path);
        }
        #[cfg(any(target_os = "linux", windows))]
        if self.profile.as_ref() != Some(&path) {
            self.log_review.reset_pause();
        }
        self.profile = Some(path);
        self.error = None;
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn reconcile_connection_detail(&mut self, cx: &App) {
        if self.page != Page::Connections {
            self.connection_detail = None;
            self.connection_detail_return = None;
            return;
        }
        let Some(selection) = &self.connection_detail else {
            return;
        };
        let visible = self.page == Page::Connections
            && matches!(
                self.snapshot.engine,
                meow_paw::app::EngineStatus::Running { .. }
            )
            && self.snapshot.applying_profile.is_none()
            && detail_row_index(selection, &self.snapshot, self.closed_connections_open)
                .is_some_and(|index| {
                    let row = if self.closed_connections_open {
                        self.snapshot.connection_history.recent().nth(index)
                    } else {
                        self.snapshot
                            .connections
                            .as_ref()
                            .and_then(|rows| rows.get(index))
                    };
                    let value = self.connection_filter.read(cx).value();
                    let pattern = self.search_pattern(Page::Connections, &value);
                    row.is_some_and(|row| {
                        self.connection_protocol.matches(row) && matches_connection(row, &pattern)
                    })
                });
        if !visible {
            self.connection_detail = None;
            self.connection_detail_return = None;
        }
    }

    fn connections(&self, viewport: Pixels, tools: &mut PageTools, cx: &mut Context<Self>) -> Div {
        let palette = self.content_palette();
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if active_telemetry(&self.snapshot) {
            let active_label = self.locale.message(Message::ActiveTab);
            let active_label = self.snapshot.connections.as_ref().map_or_else(
                || active_label.to_owned(),
                |live| format!("{active_label} {}", live.len()),
            );
            let closed_count = self.snapshot.connection_history.recent().len();
            let active_tab = subscription_button(
                "connections-active-tab",
                active_label,
                !self.closed_connections_open,
                cx,
            )
            .toggled(!self.closed_connections_open)
            .track_focus(&self.active_connections_tab_focus)
            .on_click(cx.listener(|this, _, window, cx| {
                this.active_connections_tab_focus.focus(window, cx);
                if this.closed_connections_open {
                    this.connection_close_review = None;
                    this.connection_detail = None;
                    this.connection_detail_return = None;
                }
                this.closed_connections_open = false;
                cx.notify();
            }));
            let closed_tab = subscription_button(
                "connections-closed-tab",
                format!("{} {closed_count}", self.locale.message(Message::ClosedTab)),
                self.closed_connections_open,
                cx,
            )
            .toggled(self.closed_connections_open)
            .track_focus(&self.closed_connections_tab_focus)
            .on_click(cx.listener(|this, _, window, cx| {
                this.closed_connections_tab_focus.focus(window, cx);
                if !this.closed_connections_open {
                    this.connection_close_review = None;
                    this.connection_detail = None;
                    this.connection_detail_return = None;
                }
                this.closed_connections_open = true;
                if this.connection_order == ConnectionOrder::LiveRate {
                    this.connection_order = ConnectionOrder::TotalData;
                }
                cx.notify();
            }));
            let toolbar = div()
                .id("connections-toolbar")
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2();
            let tabs = div()
                .flex()
                .gap_2()
                .flex_shrink_0()
                .child(active_tab)
                .child(closed_tab);
            let page = div().flex().flex_col().gap_3();
            let rows: Vec<_> = if self.closed_connections_open {
                self.snapshot
                    .connection_history
                    .recent_keyed()
                    .map(|(key, row)| (Some(key), row))
                    .collect()
            } else if let Some(list) = &self.snapshot.connections {
                list.iter().map(|row| (None, row)).collect()
            } else {
                tools.toolbar = Some(toolbar.child(tabs).into_any_element());
                return page.child(empty_state::themed_panel(
                    palette,
                    EmptyArt::Unavailable,
                    self.locale.message(Message::LiveConnectionsUnavailable),
                    self.locale
                        .message(Message::LiveConnectionsUnavailableDetail),
                ));
            };
            let value = self.connection_filter.read(cx).value();
            let query = value.trim();
            let pattern = self.search_pattern(Page::Connections, &value);
            let mut results = matching_connections(
                rows.iter().map(|(_, row)| *row),
                &pattern,
                self.connection_order,
                self.connection_protocol,
            );
            if self.connection_order == ConnectionOrder::LiveRate && !self.closed_connections_open {
                connection_order::sort_live_rates(&mut results, &self.snapshot.connection_rates);
            }
            let filtered_count = (!query.is_empty()
                || self.connection_protocol != ConnectionProtocol::All)
                .then(|| {
                    if self.closed_connections_open {
                        self.locale
                            .closed_connection_count(results.len(), rows.len(), true)
                    } else {
                        self.locale
                            .connection_match_count(results.len(), rows.len())
                    }
                });
            let order = semantic_secondary_button(
                palette,
                "connection-order",
                self.locale.message(self.connection_order.message()),
            )
            .flex_shrink_0()
            .track_focus(&self.connection_order_focus)
            .on_click(cx.listener(|this, event, window, cx| {
                if matches!(event, ClickEvent::Keyboard(_)) {
                    cx.stop_propagation();
                }
                this.connection_order_focus.focus(window, cx);
                this.connection_order = this.connection_order.next(this.closed_connections_open);
                cx.notify();
            }));
            let protocol = semantic_secondary_button(
                palette,
                "connection-protocol",
                self.connection_protocol.label(self.locale),
            )
            .flex_shrink_0()
            .track_focus(&self.connection_protocol_focus)
            .on_click(cx.listener(|this, event, window, cx| {
                if matches!(event, ClickEvent::Keyboard(_)) {
                    cx.stop_propagation();
                }
                this.connection_protocol_focus.focus(window, cx);
                this.connection_protocol = this.connection_protocol.next();
                this.connection_close_review = None;
                cx.notify();
            }));
            let search_and_tabs = div()
                .flex()
                .flex_1()
                .min_w(px(328.))
                .items_center()
                .gap_2()
                .child(tabs)
                .child(page_shell::search_field(
                    "connections-filter-field",
                    &self.connection_filter,
                ))
                .child(page_search::options_menu(self, Page::Connections, cx));
            let filter_actions = div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap_2()
                .when_some(filtered_count, |toolbar, count| {
                    toolbar.child(chip(count, palette.accent, palette.accent_fill))
                })
                .child(protocol)
                .child(order);
            let toolbar = toolbar
                .child(search_and_tabs)
                .child(filter_actions)
                .when(
                    query.is_empty()
                        && self.connection_protocol != ConnectionProtocol::All
                        && !self.closed_connections_open,
                    |toolbar| {
                        toolbar.child(div().text_xs().text_color(rgb(palette.muted)).child(
                            match self.locale {
                                Locale::En => {
                                    "Enter a search to review closing matching connections."
                                }
                                Locale::ZhCn => "输入搜索内容后可查看并关闭匹配的连接。",
                            },
                        ))
                    },
                )
                .children(self.matching_close_action(query, &results, cx));
            let layout = connection_table::Layout::for_viewport(viewport).with_palette(palette);
            let selected_index = self.connection_detail.as_ref().and_then(|selection| {
                detail_row_index(selection, &self.snapshot, self.closed_connections_open)
            });
            let return_index = self
                .connection_detail_return
                .as_ref()
                .and_then(|selection| {
                    detail_row_index(selection, &self.snapshot, self.closed_connections_open)
                });
            let table = if matches!(pattern, page_search::Pattern::Invalid) {
                page_search::invalid_message(self.locale, palette)
            } else if results.is_empty() {
                let (title, detail) =
                    connection_empty_messages(self.closed_connections_open, rows.len());
                empty_state::themed_panel(
                    palette,
                    if rows.is_empty() {
                        EmptyArt::NoTelemetry
                    } else {
                        EmptyArt::NoMatches
                    },
                    self.locale.message(title),
                    self.locale.message(detail),
                )
            } else {
                themed_card(palette)
                    .p_0()
                    .children(layout.header(self.locale, self.closed_connections_open))
                    .children(results.into_iter().map(|row| {
                        let connection_order::ConnectionListRow { index, connection: c, destination, route } = row;
                        let selected = selected_index == Some(index);
                        let return_focus =
                            selected || (selected_index.is_none() && return_index == Some(index));
                        let selection = if let Some(closed_key) = rows[index].0 {
                            ConnectionDetailSelection::Closed(closed_key)
                        } else {
                            ConnectionDetailSelection::Active {
                                sample: self.snapshot.connections.as_ref().unwrap().clone(),
                                index,
                            }
                        };
                        let close_selection = selection.clone();
                        let details = small_connection_button(
                            ("connection-details", index),
                            self.locale.message(Message::ConnectionDetails),
                            cx,
                        )
                        .aria_expanded(selected)
                        .when(return_focus, |button| {
                            button.track_focus(&self.connection_detail_focus)
                        })
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                this.connection_detail_focus.focus(window, cx);
                                this.connection_detail_return = None;
                                this.connection_detail = Some(selection.clone());
                                cx.notify();
                            },
                        ));
                        let mut actions = div().flex().items_center().gap_1().child(details);
                        if !self.closed_connections_open {
                            let key = c.id.clone();
                            let button_key = key.clone();
                            let epoch = self.snapshot.probe_epoch;
                            let disabled = self.desktop.is_none()
                                || !self.snapshot.can_close_active_connection(epoch);
                            actions = actions.child(connection_close_button(
                                palette,
                                &button_key,
                                &destination,
                                self.locale,
                                disabled,
                                cx.listener(move |this, _, _, cx| {
                                    this.error = match this.desktop.as_ref() {
                                        Some(desktop) => desktop.close_connection(epoch, key.clone()).err().map(|error| error.to_string()),
                                        None => Some("Connection is no longer available or the session changed".into()),
                                    };
                                    cx.notify();
                                }),
                            ));
                        }
                        let row = layout.row(
                            [
                                connection_table::value(&destination).font_weight(FontWeight::MEDIUM),
                                connection_table::value(&route),
                                connection_table::value(&c.rule),
                                layout.transfers(
                                    index,
                                    c,
                                    (self.connection_order == ConnectionOrder::LiveRate).then(|| {
                                        self.snapshot.connection_rates.get(index).copied().flatten()
                                    }),
                                ),
                            ],
                            actions.into_any_element(),
                            self.closed_connections_open,
                            self.locale,
                        );
                        let mut item = div().child(row);
                        if selected {
                            let close = small_connection_button(
                                "connection-details-close",
                                self.locale.message(Message::CloseDetails),
                                cx,
                            )
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.connection_detail_return = Some(close_selection.clone());
                                    this.connection_detail = None;
                                    this.connection_detail_focus.focus(window, cx);
                                    cx.notify();
                                },
                            ));
                            item = item.child(connection_detail_area(palette,
                                c,
                                &destination,
                                &route,
                                self.closed_connections_open,
                                self.locale,
                                close,
                            ));
                        }
                        item
                    }))
            };
            tools.toolbar = Some(toolbar.into_any_element());
            return page
                .children(
                    self.matching_close_panel(cx)
                        .map(|panel| div().child(panel)),
                )
                .when(self.closed_connections_open, |page| {
                    page.child(div().text_sm().text_color(rgb(palette.muted)).child(
                        self.locale.closed_connection_history_detail(
                            meow_paw::app::CLOSED_CONNECTION_LIMIT,
                        ),
                    ))
                })
                .child(table);
        }
        let _ = (viewport, tools, cx);
        self.telemetry_placeholder(
            Message::NoActiveConnections,
            Message::StartToViewConnections,
        )
    }

    fn choose_binary(&mut self, path: PathBuf) {
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        {
            if !self.can_change_binary() {
                self.error = Some("Quit Paw before changing the engine in use.".into());
                return;
            }
            if !path.is_file() {
                self.error = Some("Select an existing local Meow executable.".into());
                return;
            }
            #[cfg(any(
                target_os = "linux",
                windows,
                all(target_os = "macos", feature = "macos-proxy-preview")
            ))]
            let desktop = meow_paw::app::Desktop::with_desktop_proxy(
                Some(path.clone()),
                self.preferences.mixed_port(),
                self.preferences.proxy_state_dir(),
            );
            #[cfg(all(target_os = "macos", not(feature = "macos-proxy-preview")))]
            let desktop = meow_paw::app::Desktop::with_mixed_port(
                path.clone(),
                self.preferences.mixed_port(),
            );
            match desktop {
                Ok(desktop) => {
                    self.desktop = Some(desktop);
                    self.remember_selection(true, &path);
                    self.binary = Some(path);
                    self.show_engine_path = false;
                    self.snapshot = Default::default();
                    #[cfg(any(target_os = "linux", windows))]
                    {
                        self.group_route_tools.clear();
                        self.restore_group_views(None);
                        self.log_review.reset_pause();
                    }
                    self.error = None;
                }
                Err(error) => {
                    self.error = Some(format!("Could not prepare the Meow worker: {error}"))
                }
            }
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        let _ = path;
    }

    fn remember_selection(&mut self, engine: bool, path: &std::path::Path) {
        if let Err(err) = self.preferences.remember(engine, path) {
            self.preference_warning = Some(format!(
                "Could not save this choice. It will be used for this run only: {err}"
            ));
        }
    }

    #[cfg(any(
        target_os = "linux",
        windows,
        all(target_os = "macos", feature = "macos-proxy-preview")
    ))]
    fn system_proxy_settings(&self, cx: &mut Context<Self>) -> Div {
        let palette = self.content_palette();
        use meow_paw::app::ProxyState;

        let state = self.visible_proxy_state();
        let status = match state {
            ProxyState::Checking => Message::SystemProxyChecking,
            ProxyState::Unavailable => Message::SystemProxyUnavailable,
            ProxyState::Off => Message::SystemProxyOff,
            ProxyState::On(_) => Message::SystemProxyOn,
            ProxyState::Recovery => Message::SystemProxyRecovery,
            ProxyState::Blocked => Message::SystemProxyBlocked,
        };
        let action = self.settings_proxy_action();
        let detail = actionable_proxy_error(state, self.snapshot.system_proxy_error.as_deref());
        div()
            .mx_4()
            .py_3()
            .border_t_1()
            .border_color(rgb(palette.line))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.locale.message(Message::SystemProxy)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(palette.muted))
                    .child(self.locale.message(Message::SystemProxyHelp)),
            )
            .child(div().text_sm().child(self.locale.message(status)))
            .when_some(
                match state {
                    ProxyState::On(port) => Some(port),
                    _ => None,
                },
                |row, port| row.child(div().text_xs().child(format!("127.0.0.1:{port}"))),
            )
            .when_some(action, |row, action| {
                row.child(
                    div().child(
                        subscription_button(
                            "managed-system-proxy-action",
                            self.locale.message(action.message()),
                            false,
                            cx,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.dispatch_system_proxy(action, Page::Settings, cx);
                        })),
                    ),
                )
            })
            .when_some(detail, |row, error| {
                row.child(
                    div()
                        .text_xs()
                        .text_color(rgb(palette.error))
                        .child(error.to_owned()),
                )
            })
    }

    fn can_change_binary(&self) -> bool {
        let phase = self.state().0;
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if self.quit_after_stop || self.pending_start_epoch.is_some() {
            return false;
        }
        cfg!(any(target_os = "linux", target_os = "macos", windows))
            && !matches!(phase, "Starting" | "Running" | "Stopping")
    }

    fn unlock(&self, cx: &mut Context<Self>) -> Div {
        let palette = self.content_palette();
        #[cfg(any(target_os = "linux", windows))]
        {
            use meow_paw::{
                app::EngineStatus,
                unlock::{Phase, ROUTE_LIMIT, Status},
            };

            let state = &self.snapshot.unlock;
            let running = matches!(self.snapshot.engine, EngineStatus::Running { .. });
            let active = running && state.phase == Phase::Checking;
            let show_cancel = active || running && state.phase == Phase::Cancelling;
            let inventory = self
                .snapshot
                .inventory
                .as_ref()
                .filter(|_| running && !self.snapshot.inventory_stale);
            let groups: Vec<_> = inventory
                .into_iter()
                .flat_map(|inventory| inventory.groups.iter())
                .filter_map(|(name, group)| (!group.hidden).then_some(name))
                .collect();
            let can_run = self.desktop.is_some()
                && self.snapshot.applying_profile.is_none()
                && !state.is_busy();
            let summary = match (&self.snapshot.engine, &state.phase) {
                (EngineStatus::Starting, _) => Some(Message::OverviewStarting),
                (EngineStatus::Stopping, _) => Some(Message::Stopping),
                (_, _) if !running => Some(Message::UnlockApplyProfile),
                (_, _) if self.snapshot.applying_profile.is_some() => Some(Message::Applying),
                (_, Phase::Idle) if state.is_busy() => Some(Message::UnlockCancelling),
                (_, Phase::Idle) if inventory.is_none() => Some(Message::OverviewRouteUnavailable),
                (_, Phase::Idle) if groups.is_empty() => Some(Message::NoProxyGroups),
                (_, Phase::Idle) => None,
                (_, Phase::Checking) => Some(Message::UnlockChecking),
                (_, Phase::Cancelling) => Some(Message::UnlockCancelling),
                (_, Phase::Unsupported) => Some(Message::UnlockUnsupportedCore),
                (_, Phase::NoRoutes) => Some(Message::UnlockNoRoutes),
                (_, Phase::Complete) => Some(Message::UnlockComplete),
                (_, Phase::Cancelled) => Some(Message::UnlockCancelled),
                (_, Phase::Unavailable) => Some(Message::UnlockUnavailableDetail),
            };
            let show_groups = !groups.is_empty() && !matches!(state.phase, Phase::Unsupported);
            let group_buttons = groups.into_iter().enumerate().map(|(index, name)| {
                let group = name.clone();
                let mut label = safe_rule_set_text(&group, "");
                if label.trim().is_empty() {
                    label = format!(
                        "{} {}",
                        self.locale.message(Message::UnlockGroup),
                        index + 1
                    );
                }
                SemanticButton::new(("unlock-group", index))
                    .accessibility_label(label.clone())
                    .disabled(!can_run)
                    .max_w(px(248.))
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .bg(rgb(if can_run {
                        palette.accent_fill
                    } else {
                        palette.canvas
                    }))
                    .text_color(rgb(if can_run {
                        palette.accent
                    } else {
                        palette.muted
                    }))
                    .child(div().truncate().child(label))
                    .when(can_run, |button| {
                        button
                            .cursor_pointer()
                            .hover(move |style| style.bg(rgb(palette.hover)))
                            .focus_visible(move |style| {
                                style.border_2().border_color(rgb(palette.accent))
                            })
                            .on_click(cx.listener(move |this, event, _, cx| {
                                if matches!(event, ClickEvent::Keyboard(_)) {
                                    cx.stop_propagation();
                                }
                                if let Some(desktop) = &this.desktop {
                                    this.error = desktop
                                        .run_unlock(this.snapshot.probe_epoch, &group)
                                        .err()
                                        .map(|_| {
                                            this.locale
                                                .message(Message::UnlockUnavailableDetail)
                                                .into()
                                        });
                                }
                                this.refresh();
                                cx.notify();
                            }))
                    })
            });
            let setup = themed_card(palette)
                .flex()
                .flex_col()
                .items_start()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap_2()
                        .text_sm()
                        .text_color(rgb(palette.muted))
                        .child(line_icon("icons/radio-tower.svg", palette.muted, 16.))
                        .child(self.locale.unlock_manual_detail(ROUTE_LIMIT)),
                )
                .when_some(summary, |panel, message| {
                    panel.child(
                        div()
                            .text_sm()
                            .text_color(rgb(palette.muted))
                            .child(self.locale.message(message)),
                    )
                })
                .when(show_cancel, |panel| {
                    panel.child(
                        subscription_button(
                            "unlock-cancel",
                            self.locale.message(Message::UnlockCancel),
                            false,
                            cx,
                        )
                        .disabled(!active)
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(desktop) = &this.desktop {
                                desktop.cancel_unlock();
                            }
                            this.refresh();
                            cx.notify();
                        })),
                    )
                })
                .when(show_groups, |panel| {
                    panel
                        .child(section_label(
                            palette,
                            self.locale.message(Message::UnlockChooseGroup),
                        ))
                        .child(div().flex().flex_wrap().gap_2().children(group_buttons))
                });
            let ranked = state.phase == Phase::Complete && state.rows.len() > 1;
            let message = |key| self.locale.message(key);
            let result_text = |status| match status {
                Status::Passed { elapsed_ms } => {
                    format!("{} · {elapsed_ms} ms", message(Message::UnlockPassed))
                }
                Status::Http(code) => format!("HTTP {code}"),
                Status::Pending => message(Message::UnlockPending).to_owned(),
                Status::NotRun => message(Message::UnlockNotRun).to_owned(),
                Status::TimedOut => message(Message::UnlockTimedOut).to_owned(),
                Status::Failed => message(Message::UnlockCheckFailed).to_owned(),
                Status::Cancelled => message(Message::UnlockCancelled).to_owned(),
            };
            let rows = state.rows.iter().enumerate().map(|(index, row)| {
                let label = safe_rule_set_text(&row.route, message(Message::RuleSetRedacted));
                let heading = if ranked {
                    format!("{}. {label}", index + 1)
                } else {
                    label
                };
                div()
                    .py_3()
                    .border_t_1()
                    .border_color(rgb(palette.line))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(heading))
                    .child(div().flex().flex_wrap().gap_3().children(
                        ["Google", "Cloudflare"].into_iter().zip(row.checks).map(
                            |(label, status)| {
                                let color = if matches!(status, Status::Passed { .. }) {
                                    palette.good
                                } else {
                                    palette.muted
                                };
                                div()
                                    .min_w(px(124.))
                                    .flex()
                                    .flex_col()
                                    .child(section_label(palette, label))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .text_sm()
                                            .text_color(rgb(color))
                                            .when(
                                                matches!(status, Status::Passed { .. }),
                                                |value| {
                                                    value.child(line_icon(
                                                        "icons/circle-check.svg",
                                                        color,
                                                        13.,
                                                    ))
                                                },
                                            )
                                            .child(result_text(status)),
                                    )
                            },
                        ),
                    ))
            });
            div().flex().flex_col().gap_3().child(setup).when(
                running && !state.rows.is_empty(),
                |page| {
                    page.child(
                        themed_card(palette)
                            .when(ranked, |results| {
                                results.child(
                                    div()
                                        .pb_3()
                                        .text_sm()
                                        .text_color(rgb(palette.muted))
                                        .child(message(Message::UnlockRankDetail)),
                                )
                            })
                            .children(rows),
                    )
                },
            )
        }
        #[cfg(not(any(target_os = "linux", windows)))]
        {
            let _ = cx;
            empty_state::themed_panel(
                palette,
                EmptyArt::Unsupported,
                self.locale.message(Message::Unavailable),
                self.locale.message(Message::UnlockPlatformUnavailable),
            )
        }
    }

    fn settings(&self, wide: bool, cx: &mut Context<Self>) -> Div {
        let palette = self.content_palette();
        let saved_language = self.preferences.language();
        let can_save_language = self.preferences.has_persistent_file();
        let language_name = |language| match language {
            LanguagePreference::System => self.locale.message(Message::LanguageSystem),
            LanguagePreference::En => "English",
            LanguagePreference::ZhCn => "简体中文",
        };
        let language = settings_card(
            palette,
            self.locale.message(Message::Language),
            "icons/globe.svg",
        )
        .child(
            div()
                .mx_4()
                .py_3()
                .border_t_1()
                .border_color(rgb(palette.line))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!(
                            "{}: {}",
                            self.locale.message(Message::SavedLanguage),
                            language_name(saved_language),
                        )),
                )
                .child(
                    div()
                        .id("language-options")
                        .role(Role::Group)
                        .aria_label(self.locale.message(Message::SavedLanguage))
                        .flex()
                        .flex_wrap()
                        .gap_1()
                        .p_1()
                        .rounded_lg()
                        .bg(rgb(palette.canvas))
                        .children(
                            [
                                LanguagePreference::System,
                                LanguagePreference::En,
                                LanguagePreference::ZhCn,
                            ]
                            .into_iter()
                            .enumerate()
                            .map(|(index, choice)| {
                                let selected = choice == saved_language;
                                subscription_button(
                                    ("language-choice", index),
                                    language_name(choice),
                                    selected && can_save_language,
                                    cx,
                                )
                                .px_3()
                                .py_1()
                                .track_focus(&self.language_choice_focus[index])
                                .selected(selected)
                                .toggled(selected)
                                .disabled(!can_save_language)
                                .on_click(cx.listener(
                                    move |this, _, window, cx| {
                                        this.language_choice_focus[index].focus(window, cx);
                                        if this.preferences.has_persistent_file()
                                            && this.preferences.language() != choice
                                        {
                                            this.language_save_failed =
                                                this.preferences.set_language(choice).is_err();
                                        }
                                        cx.notify();
                                    },
                                ))
                            }),
                        ),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(palette.muted))
                        .child(format!(
                            "{}: {}",
                            self.locale.message(Message::CurrentLanguage),
                            match self.locale {
                                Locale::En => "English",
                                Locale::ZhCn => "简体中文",
                            }
                        )),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(palette.muted))
                        .child(self.locale.message(Message::LanguageRestart)),
                )
                .when(!can_save_language, |el| {
                    el.child(
                        div()
                            .text_xs()
                            .text_color(rgb(palette.muted))
                            .child(self.locale.message(Message::LanguageUnavailable)),
                    )
                })
                .when(self.language_save_failed, |el| {
                    el.child(
                        div()
                            .text_sm()
                            .text_color(rgb(palette.error))
                            .child(self.locale.message(Message::LanguageSaveFailed)),
                    )
                }),
        );
        let binary = self.binary.as_ref().map_or_else(
            || self.locale.message(Message::NoExecutableSelected).into(),
            |p| p.display().to_string(),
        );
        let system = settings_card(
            palette,
            self.locale.message(Message::System),
            "icons/settings.svg",
        )
        .id("settings-system-card")
        .test_support()
        .child(form_row(
            palette,
            self.locale.message(Message::TunMode),
            self.locale.message(Message::TunDescription),
            chip(
                self.locale.message(Message::Unavailable),
                palette.muted,
                palette.canvas,
            ),
        ));
        #[cfg(any(
            target_os = "linux",
            windows,
            all(target_os = "macos", feature = "macos-proxy-preview")
        ))]
        let system = system.child(
            div()
                .id("settings-system-proxy")
                .test_support()
                // The system proxy review is still a light control group.
                .bg(rgb(palette.surface))
                .text_color(rgb(palette.text))
                .child(self.system_proxy_settings(cx)),
        );
        let system = system.child(form_row(
            palette,
            self.locale.message(Message::LocalListener),
            self.locale.message(Message::ListenerDescription),
            chip(
                self.locale.message(Message::Loopback),
                palette.muted,
                palette.canvas,
            ),
        ));
        let shown_path = binary.clone();
        let path_detail = div()
            .id("engine-path-preview")
            .min_w_0()
            .truncate()
            .child(shown_path.clone())
            .when(self.binary.is_some(), |detail| {
                detail.tooltip(move |window, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(shown_path.clone()).build(window, cx)
                })
            });
        let (phase, port) = self.state();
        let status = self
            .locale
            .message(session_affordance::phase_message(phase));
        let engine = settings_card(
            palette,
            self.locale.message(Message::MeowEngine),
            "icons/server.svg",
        )
        .child(settings_value_row(
            palette,
            self.locale.message(Message::EngineSession),
            session_affordance::status_chip(
                palette,
                status,
                session_affordance::phase_color(palette, phase),
                port.is_some(),
            ),
        ))
        .child(form_row_with_detail(
            palette,
            self.locale.message(Message::MeowExecutable),
            path_detail,
            if self.can_change_binary() || self.file_picker.waiting(file_picker::Kind::Engine) {
                subscription_button(
                    "select-binary",
                    self.file_picker_caption(file_picker::Kind::Engine, Message::Browse),
                    false,
                    cx,
                )
                .track_focus(&self.engine_browse_focus)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.engine_browse_focus.focus(window, cx);
                    this.choose_file(file_picker::Kind::Engine, cx);
                }))
                .into_any_element()
            } else {
                chip(
                    self.locale.message(Message::EngineLocked),
                    palette.muted,
                    palette.canvas,
                )
                .into_any_element()
            },
        ))
        .when_some(
            self.file_picker_status(file_picker::Kind::Engine),
            |engine, notice| engine.child(div().px_4().pb_3().child(notice)),
        )
        .when(self.binary.is_some(), |engine| {
            engine.child(
                div()
                    .mx_4()
                    .pb_3()
                    .child(
                        subscription_button(
                            "engine-path-reveal",
                            if self.show_engine_path {
                                self.locale.message(Message::HideFullPath)
                            } else {
                                self.locale.message(Message::ShowFullPath)
                            },
                            false,
                            cx,
                        )
                        .track_focus(&self.engine_reveal_focus)
                        .aria_expanded(self.show_engine_path)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.engine_reveal_focus.focus(window, cx);
                            this.show_engine_path = !this.show_engine_path;
                            cx.notify();
                        })),
                    )
                    .when(self.show_engine_path, |row| {
                        row.child(
                            div()
                                .mt_2()
                                .min_w_0()
                                .text_xs()
                                .text_color(rgb(palette.muted))
                                .child(binary.clone()),
                        )
                        .child(
                            subscription_button(
                                "engine-path-copy",
                                self.locale.message(Message::CopyPath),
                                false,
                                cx,
                            )
                            .track_focus(&self.engine_copy_focus)
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.engine_copy_focus.focus(window, cx);
                                    notice::copy(
                                        binary.clone(),
                                        this.locale,
                                        Message::EnginePathCopied,
                                        window,
                                        cx,
                                    );
                                },
                            )),
                        )
                    }),
            )
        });
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        let port_field = div()
            .id("settings-mixed-port")
            .test_support()
            .mx_4()
            .py_3()
            .border_t_1()
            .border_color(rgb(palette.line))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.locale.message(Message::MixedProxyPort)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(palette.muted))
                    .child(self.locale.message(Message::MixedProxyPortHelp)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().w(px(125.)).child(Input::new(&self.mixed_port_input)))
                    .child(
                        subscription_button(
                            "save-mixed-port",
                            self.locale.message(Message::MixedProxyPortSave),
                            false,
                            cx,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            let value = this.mixed_port_input.read(cx).value();
                            let result = match value.trim().parse::<std::num::NonZeroU16>() {
                                Err(_) => Err(Message::MixedProxyPortInvalid),
                                Ok(port) => match this.preferences.save_mixed_port(port) {
                                    Err(_) => Err(Message::MixedProxyPortSaveFailed),
                                    Ok(()) => {
                                        if !this.preferences.has_mixed_port_override()
                                            && let Some(desktop) = &this.desktop
                                        {
                                            desktop.set_next_mixed_port(port);
                                        }
                                        Ok(Message::MixedProxyPortSaved)
                                    }
                                },
                            };
                            this.mixed_port_notice = Some(notice::report(
                                "save-mixed-port",
                                this.locale,
                                result,
                                window,
                                cx,
                            ));
                            cx.notify();
                        })),
                    ),
            )
            .when(self.preferences.has_mixed_port_override(), |row| {
                row.child(
                    div()
                        .text_xs()
                        .text_color(rgb(palette.muted))
                        .child(self.locale.message(Message::MixedProxyPortCli)),
                )
            })
            .when_some(self.mixed_port_notice, |row, notice| {
                row.child(div().text_xs().child(self.locale.message(notice)))
            });
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        let (engine, port_shortcut) = if self.settings_port_shortcut {
            (engine, Some(port_field))
        } else {
            (engine.child(port_field), None)
        };
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        let port_shortcut: Option<Stateful<Div>> = None;
        let reduce_motion = self.preferences.reduce_motion();
        let (tray_status, tray_detail, tray_ready) =
            crate::tray::settings_messages(cx.try_global::<crate::tray::SettingsSignals>());
        let app = settings_card(palette, "Meow Paw", "icons/house.svg")
            .child(self.theme_settings(cx))
            .child(form_row(
                palette,
                self.locale.message(Message::ReduceMotion),
                self.locale.message(Message::ReduceMotionDescription),
                gpui_kit::component::switch::Switch::new("reduce-motion")
                    .accessibility_label(self.locale.message(Message::ReduceMotion))
                    .checked(reduce_motion)
                    .on_change(cx.listener(|this, next: &bool, _, cx| {
                        this.motion_save_failed =
                            this.preferences.set_reduce_motion(*next).is_err();
                        if !this.motion_save_failed {
                            theme::sync_motion(*next, cx);
                        }
                        cx.notify();
                    })),
            ))
            .when(self.motion_save_failed, |el| {
                el.child(
                    div()
                        .px_4()
                        .pb_3()
                        .text_sm()
                        .text_color(rgb(palette.error))
                        .child(self.locale.message(Message::ReduceMotionSaveFailed)),
                )
            })
            .child(form_row(
                palette,
                self.locale.message(Message::TrayBehavior),
                self.locale.message(tray_detail),
                chip(
                    self.locale.message(tray_status),
                    if tray_ready {
                        palette.accent
                    } else {
                        palette.muted
                    },
                    if tray_ready {
                        palette.accent_fill
                    } else {
                        palette.canvas
                    },
                ),
            ))
            .child(settings_value_row(
                palette,
                self.locale.message(Message::ApplicationVersion),
                chip(
                    format!("{} · {}", env!("CARGO_PKG_VERSION"), std::env::consts::OS),
                    palette.muted,
                    palette.canvas,
                ),
            ))
            .child(form_row(
                palette,
                self.locale.message(Message::QuitApplication),
                self.locale.message(Message::QuitDescription),
                subscription_button("quit-paw", self.locale.message(Message::QuitPaw), false, cx)
                    .on_click(cx.listener(|this, _, _, cx| this.request_quit(cx))),
            ));
        let query = self.settings_query.read(cx).value();
        let visible = settings_search::Visibility::from_query(self.locale, &query);
        let has_shortcut = port_shortcut.is_some();
        let engine = visible.engine.then(|| engine.into_any_element());
        let system = visible.system.then(|| system.into_any_element());
        let (first, second) = if has_shortcut {
            (engine, system)
        } else {
            (system, engine)
        };
        let left = has_shortcut || first.is_some() || second.is_some();
        let right = visible.language || visible.app;
        let columns = left && right && wide;
        let no_matches = !left && !right;

        div()
            .flex()
            .flex_col()
            .gap_3()
            .when(no_matches, |page| {
                page.child(
                    themed_card(palette)
                        .text_sm()
                        .text_color(rgb(palette.muted))
                        .child(self.locale.message(Message::NoMatchingSettings)),
                )
            })
            .when(!no_matches, |page| {
                page.child(
                    div()
                        .flex()
                        .gap_3()
                        .items_start()
                        .when(!columns, |layout| layout.flex_col())
                        .when(left, |layout| {
                            layout.child(
                                div()
                                    .min_w_0()
                                    .w_full()
                                    .when(columns, |col| col.flex_1())
                                    .flex()
                                    .flex_col()
                                    .gap_3()
                                    .children(port_shortcut.map(|field| {
                                        settings_card(
                                            palette,
                                            self.locale.message(Message::MixedProxyPort),
                                            "icons/server.svg",
                                        )
                                        .child(field)
                                    }))
                                    .children(first)
                                    .children(second),
                            )
                        })
                        .when(right, |layout| {
                            layout.child(
                                div()
                                    .min_w_0()
                                    .w_full()
                                    .when(columns, |col| col.flex_1())
                                    .flex()
                                    .flex_col()
                                    .gap_3()
                                    .children(visible.language.then_some(language))
                                    .children(visible.app.then_some(app)),
                            )
                        }),
                )
            })
    }
}

#[cfg(any(target_os = "linux", windows))]
const PROVIDER_PANEL_CONTEXT: &str = "PawProviderPanel";
#[cfg(any(target_os = "linux", windows))]
const HOME_ENGINE_ERROR_CONTEXT: &str = "PawHomeEngineError";

#[cfg(any(target_os = "linux", windows))]
struct ProviderPanelKeys;

#[cfg(any(target_os = "linux", windows))]
impl Global for ProviderPanelKeys {}

#[cfg(any(target_os = "linux", windows))]
fn install_provider_panel_keys(cx: &mut App) {
    if cx.try_global::<ProviderPanelKeys>().is_none() {
        // The dialog's default Enter confirms/dismisses before a focused
        // native Button can activate. Scope the unbinding to this panel;
        // Escape, the focus trap, and focus restoration remain toolkit-owned.
        cx.bind_keys([
            KeyBinding::new("enter", NoAction, Some(PROVIDER_PANEL_CONTEXT)),
            KeyBinding::new("enter", NoAction, Some(HOME_ENGINE_ERROR_CONTEXT)),
        ]);
        cx.set_global(ProviderPanelKeys);
    }
}

#[cfg(any(target_os = "linux", windows))]
struct ProviderPanel {
    owner: Entity<Paw>,
    close_focus: FocusHandle,
    bulk_focus: FocusHandle,
    refresh_focus: HashMap<String, FocusHandle>,
}

#[cfg(any(target_os = "linux", windows))]
impl Render for ProviderPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui_kit::base::{TestSupportExt, TestTextExt};

        let mut refocus_close = false;
        let inventory = self.owner.read(cx).snapshot.inventory.as_deref();
        self.refresh_focus.retain(|name, focus| {
            let keep = inventory
                .and_then(|inventory| inventory.providers.get(name))
                .is_some_and(|status| status.vehicle_type.eq_ignore_ascii_case("http"));
            refocus_close |= !keep && focus.is_focused(window);
            keep
        });
        if refocus_close {
            // A live replacement can remove the focused Refresh button.
            // Keep keyboard input (especially Escape) inside this dialog.
            self.close_focus.focus(window, cx);
        }
        let names: Vec<_> = self
            .owner
            .read(cx)
            .snapshot
            .inventory
            .iter()
            .flat_map(|inventory| {
                inventory
                    .providers
                    .iter()
                    .filter(|(_, status)| status.vehicle_type.eq_ignore_ascii_case("http"))
                    .map(|(name, _)| name.clone())
            })
            .collect();
        for name in names {
            self.refresh_focus
                .entry(name)
                .or_insert_with(|| cx.focus_handle());
        }
        let paw = self.owner.read(cx);
        let palette = paw.content_palette();
        let locale = paw.locale;
        let stale = paw.snapshot.inventory_stale;
        let inventory = paw.snapshot.inventory.as_deref();
        let unavailable = inventory.is_none_or(|inventory| inventory.provider_error.is_some());
        let batch = paw.snapshot.provider_batch.as_ref();
        let batch_active = batch.is_some_and(|job| job.active());
        let uncertain = paw.snapshot.provider_refresh_uncertain;
        let busy = paw.snapshot.refreshing_provider.is_some() || batch_active;
        let epoch = paw.snapshot.probe_epoch;
        let http_count = inventory.map_or(0, |inventory| {
            inventory
                .providers
                .values()
                .filter(|p| p.vehicle_type.eq_ignore_ascii_case("http"))
                .count()
        });
        let bulk_enabled = !busy
            && !uncertain
            && !stale
            && !unavailable
            && matches!(
                paw.snapshot.engine,
                meow_paw::app::EngineStatus::Running { .. }
            )
            && (1..=meow_paw::app::MAX_PROVIDER_REFRESH_BATCH).contains(&http_count);
        let now = std::time::UNIX_EPOCH
            .elapsed()
            .ok()
            .map(|time| time.as_secs());
        let mut counts = HashMap::new();
        if let Some(inventory) = inventory {
            for node in &inventory.nodes {
                if let meow_paw::engine::controller::Origin::Provider(origin) = &node.origin {
                    *counts.entry(origin.as_str()).or_insert(0_usize) += 1;
                }
            }
        }
        let mut content = div()
            .id("provider-panel-content")
            .test_support()
            .flex()
            .flex_col()
            .gap_3();
        let owner = self.owner.clone();
        let bulk_label = locale.message(if batch_active {
            Message::ProviderRefreshing
        } else {
            Message::ProviderRefreshAll
        });
        content = content.child(
            semantic_secondary_button(palette, "provider-refresh-all", bulk_label)
                .track_focus(&self.bulk_focus)
                .disabled(!bulk_enabled)
                .when(bulk_enabled, |button| {
                    button.on_click(move |event, _, cx| {
                        if matches!(event, ClickEvent::Keyboard(_)) {
                            cx.stop_propagation();
                        }
                        owner.update(cx, |paw, cx| {
                            paw.error = paw.desktop.as_ref().and_then(|desktop| {
                                desktop
                                    .refresh_all_http_providers(epoch)
                                    .err()
                                    .map(|e| e.to_string())
                            });
                            cx.notify();
                        });
                    })
                }),
        );
        if http_count > meow_paw::app::MAX_PROVIDER_REFRESH_BATCH {
            content = content.child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(locale.message(Message::ProviderRefreshBatchLimit)),
            );
        }
        if let Some(job) = batch {
            content = content.child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(format!(
                        "{}: {}/{}",
                        locale.message(Message::ProviderRefreshProgress),
                        job.results.len(),
                        job.total,
                    )),
            );
            for (name, outcome) in &job.results {
                use meow_paw::app::ProviderRefreshOutcome::*;
                let label = locale.message(match outcome {
                    Refreshed => Message::ProviderRefreshSucceeded,
                    Failed => Message::ProviderRefreshFailed,
                    Unknown => Message::ProviderRefreshUnknown,
                    NotAttempted => Message::ProviderRefreshNotAttempted,
                    Unavailable => Message::ProviderRefreshUnavailable,
                });
                content = content.child(
                    div()
                        .text_sm()
                        .text_color(rgb(palette.muted))
                        .child(format!("{name}: {label}")),
                );
            }
        }
        if uncertain {
            content = content.child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(locale.message(Message::ProviderRefreshRestartRequired)),
            );
        } else if let Some(error) = &paw.snapshot.provider_error {
            content = content.child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(error.clone()),
            );
        }
        if stale || unavailable {
            let warning = locale.message(if stale {
                Message::ProviderDataStale
            } else if inventory.is_some() {
                Message::ProviderReadRetrying
            } else {
                Message::ProviderDataUnavailable
            });
            content = content.child(
                div()
                    .id("provider-panel-warning")
                    .test_support()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(warning.test_text(warning)),
            );
        }
        if let Some(inventory) = inventory {
            if inventory.providers.is_empty() && !unavailable {
                content = content.child(
                    div()
                        .id("provider-panel-empty")
                        .test_support()
                        .text_sm()
                        .text_color(rgb(palette.muted))
                        .child(locale.message(Message::ProviderEmpty)),
                );
            }
            for (name, status) in &inventory.providers {
                let pending = paw.snapshot.refreshing_provider.as_deref() == Some(name.as_str());
                let count = counts.get(name.as_str()).copied().unwrap_or(0);
                let count_label = if unavailable {
                    locale.message(Message::ProviderCountUnavailable).to_owned()
                } else {
                    format!(
                        "{count} {}",
                        locale.message(if count == 1 {
                            Message::Node
                        } else {
                            Message::Nodes
                        })
                    )
                };
                let usage = status
                    .subscription_info
                    .as_ref()
                    .map(|usage| {
                        let mut text = format!(
                            "{}: {} · {}: {}",
                            locale.message(Message::Upload),
                            bytes(usage.upload),
                            locale.message(Message::Download),
                            bytes(usage.download)
                        );
                        text.push_str(&format!(
                            " · {}: {}",
                            locale.message(Message::ProviderQuota),
                            if usage.total > 0 {
                                bytes(usage.total)
                            } else {
                                locale.message(Message::ProviderQuotaUnknown).into()
                            }
                        ));
                        text
                    })
                    .unwrap_or_else(|| locale.message(Message::ProviderNoUsage).into());
                let quota = status.subscription_info.as_ref().and_then(|usage| {
                    provider_quota_fraction(usage.upload, usage.download, usage.total)
                });
                let expiry = (!stale && !unavailable)
                    .then_some(status.subscription_info.as_ref())
                    .flatten()
                    .and_then(|usage| provider_expiry_label(locale, usage.expire, now))
                    .map(SharedString::from);
                let updated = status
                    .updated_at
                    .clone()
                    .unwrap_or_else(|| locale.message(Message::ProviderAwaitingUpdate).into());
                let updated: SharedString =
                    format!("{}: {updated}", locale.message(Message::ProviderLastUpdate)).into();
                let usage = SharedString::from(usage);
                let label = name.clone();
                let owner = self.owner.clone();
                let disabled = busy || stale || unavailable || uncertain;
                let row = themed_card(palette)
                    .px_3()
                    .py_3()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2()
                                    .child(div().font_weight(FontWeight::BOLD).child(name.clone()))
                                    .child(compact_chip(
                                        if status.vehicle_type.is_empty() {
                                            locale.message(Message::ProviderTypeUnknown).to_owned()
                                        } else {
                                            status.vehicle_type.clone()
                                        },
                                        palette.accent,
                                        palette.accent_fill,
                                    ))
                                    .child(compact_chip(
                                        count_label,
                                        palette.muted,
                                        palette.canvas,
                                    )),
                            )
                            .child(
                                div()
                                    .mt_1()
                                    .text_xs()
                                    .text_color(rgb(palette.muted))
                                    .child(updated.clone().test_text(updated)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(palette.muted))
                                    .child(usage.clone().test_text(usage)),
                            )
                            .when_some(expiry, |details, label| {
                                details.child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(palette.muted))
                                        .child(label.clone().test_text(label)),
                                )
                            })
                            .when_some(quota, |details, fraction| {
                                details.child(
                                    div()
                                        .mt_2()
                                        .w_full()
                                        .h(px(4.))
                                        .overflow_hidden()
                                        .rounded_full()
                                        .bg(rgb(palette.accent_fill))
                                        .child(
                                            div()
                                                .h_full()
                                                .w(relative(fraction))
                                                .rounded_full()
                                                .bg(rgb(palette.accent)),
                                        ),
                                )
                            }),
                    );
                content = content.child(row.when(
                    status.vehicle_type.eq_ignore_ascii_case("http"),
                    |row| {
                        row.child(
                            provider_refresh_button(
                                palette,
                                locale,
                                &label,
                                pending,
                                busy,
                                stale || unavailable || uncertain,
                            )
                            .track_focus(&self.refresh_focus[name])
                            .when(!disabled, |button| {
                                button.on_click(move |event, _, cx| {
                                    if matches!(event, ClickEvent::Keyboard(_)) {
                                        cx.stop_propagation();
                                    }
                                    owner.update(cx, |paw, cx| {
                                        paw.error = paw.desktop.as_ref().and_then(|desktop| {
                                            desktop
                                                .refresh_provider(epoch, label.clone())
                                                .err()
                                                .map(|e| e.to_string())
                                        });
                                        cx.notify();
                                    });
                                })
                            }),
                        )
                    },
                ));
            }
        }
        div()
            .id("provider-panel-scroll")
            .key_context(PROVIDER_PANEL_CONTEXT)
            .max_h(window.viewport_size().height * 0.6)
            .overflow_y_scroll()
            .child(content)
    }
}

impl Render for Paw {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        self.reconcile_connection_detail(cx);
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        self.expire_matching_review(cx);
        #[cfg(any(
            target_os = "linux",
            windows,
            all(target_os = "macos", feature = "macos-proxy-preview")
        ))]
        self.expire_home_proxy_review();
        let chrome = self.chrome_palette();
        let content = self.content_palette();
        let sidebar = if self.preferences.sidebar_collapsed() {
            SidebarLayout::Icons
        } else {
            SidebarLayout::for_viewport(window.viewport_size().width)
        };
        // The Proxies jump rail has its own width requirement, independent of labels.
        let compact_proxy_layout = window.viewport_size().width < px(820.);
        #[cfg(any(target_os = "linux", windows))]
        if self.page != Page::Proxies {
            self.locate_route = None;
        }
        let mut proxy_navigator = None;
        let mut proxy_header_tools = None;
        let mut tools = PageTools::default();
        let body = match self.page {
            Page::Overview => self.overview(
                home_dashboard::Layout::from_viewport(window.viewport_size().width, sidebar),
                &mut tools,
                cx,
            ),
            Page::Proxies => self.proxies(
                window,
                cx,
                &mut proxy_navigator,
                &mut proxy_header_tools,
                &mut tools,
            ),
            Page::Profiles => self.profiles(
                profiles_layout::Layout::from_viewport(window.viewport_size().width, sidebar),
                &mut tools,
                cx,
            ),
            Page::Connections => self.connections(window.viewport_size().width, &mut tools, cx),
            Page::Rules => self.rules(window.viewport_size().width, &mut tools, cx),
            Page::Logs => self.logs(window.viewport_size().width, &mut tools, cx),
            Page::Unlock => self.unlock(cx),
            Page::Settings => {
                tools.actions = Some(
                    page_shell::search_field("settings-search", &self.settings_query)
                        .max_w(px(300.))
                        .into_any_element(),
                );
                self.settings(window.viewport_size().width >= px(960.), cx)
            }
        };
        let pane = div()
            .id(("paw-page", self.page as usize))
            .test_support()
            .bg(rgb(content.canvas))
            .text_color(rgb(content.text));
        if self.page == Page::Proxies {
            tools.actions = Some(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(self.proxy_header(cx))
                    .children(proxy_header_tools)
                    .into_any_element(),
            );
        }
        let scroll = self.active_page_scroll();
        let full_bleed = tools.body_mode == page_shell::BodyMode::FullBleed;
        let top_button = if full_bleed {
            tools.scroll_top
        } else {
            tools
                .scroll_top
                .or_else(|| page_shell::scroll_top(&scroll, self.locale, chrome, cx))
        };
        let dense = matches!(
            self.page,
            Page::Proxies | Page::Connections | Page::Rules | Page::Logs
        );
        let content_node = div()
            .id(("paw-dark-content", usize::from(content == DARK)))
            .test_support()
            .when(full_bleed, |node| node.flex_1().min_h_0().flex().flex_col())
            .child(body);
        let workspace_pane = pane
            .flex_1()
            .min_h_0()
            .min_w_0()
            .when(!full_bleed, |pane| {
                pane.track_scroll(&scroll).overflow_y_scroll()
            })
            .when(full_bleed, |pane| pane.flex().flex_col())
            .p_4()
            .when(dense, |pane| pane.p_2())
            .when(
                self.page == Page::Proxies && !compact_proxy_layout,
                |pane| {
                    // The 32 px jump rail already separates the card
                    // edge from its hit targets. Keep their full size.
                    pane.pl_3().pr(if proxy_navigator.is_some() {
                        px(4.)
                    } else {
                        px(12.)
                    })
                },
            )
            .children(self.page_issue_banner(cx))
            .when_some(self.preference_warning.as_ref(), |pane, warning| {
                pane.child(
                    div()
                        .p_3()
                        .mb_3()
                        .rounded_md()
                        .bg(rgb(content.warn_fill))
                        .text_color(rgb(content.warn))
                        .child(warning.clone()),
                )
            })
            .child(content_node);
        div()
            .id(("paw-dark-chrome", usize::from(chrome == DARK)))
            .test_support()
            .size_full()
            .flex()
            .bg(rgb(chrome.canvas))
            .text_color(rgb(chrome.text))
            .child(self.sidebar(sidebar, cx))
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(page_shell::header(
                        self.locale.message(self.page.message()),
                        chrome,
                        tools
                            .actions
                            .unwrap_or_else(|| self.session_header_status().into_any_element()),
                    ))
                    .children(
                        tools
                            .toolbar
                            .map(|toolbar| page_shell::toolbar(toolbar, content)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_h_0()
                            .min_w_0()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .relative()
                                    .flex()
                                    .child(workspace_pane)
                                    .children(top_button),
                            )
                            .children(proxy_navigator),
                    ),
            )
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
impl Paw {
    fn focus_page_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !page_filter_rendered(
            self.page,
            &self.snapshot,
            self.rule_sets_open,
            self.closed_connections_open,
        ) {
            return false;
        }
        // Leave keystrokes in active text inputs and their IME alone. The
        // registry can lag a focus change, so also check Paw's own handles.
        if window.has_active_dialog(cx)
            || window.has_active_sheet(cx)
            || window.has_focused_input(cx)
            || self
                .subscription_url
                .as_ref()
                .is_some_and(|input| input.focus_handle(cx).is_focused(window))
            || [
                &self.search,
                &self.profile_filter,
                &self.rule_filter,
                &self.connection_filter,
                &self.log_filter,
                &self.probe_url,
                &self.settings_query,
                &self.subscription_name,
            ]
            .iter()
            .any(|input| input.focus_handle(cx).is_focused(window))
        {
            return false;
        }
        #[cfg(any(target_os = "linux", windows))]
        if self.group_route_tools.values().any(|tools| {
            [tools.url.as_ref(), tools.filter.as_ref()]
                .into_iter()
                .flatten()
                .any(|field| field.input.focus_handle(cx).is_focused(window))
        }) {
            return false;
        }
        let input = match self.page {
            #[cfg(any(target_os = "linux", windows))]
            Page::Proxies => {
                self.open_proxy_search(window, cx);
                return true;
            }
            Page::Profiles => &self.profile_filter,
            Page::Settings => &self.settings_query,
            Page::Rules => &self.rule_filter,
            Page::Connections => &self.connection_filter,
            Page::Logs => &self.log_filter,
            _ => return false,
        };
        input.focus_handle(cx).focus(window, cx);
        true
    }
}

fn profile_card_border(
    palette: Palette,
    confirmed_running: bool,
    applying: bool,
    next_start: bool,
) -> u32 {
    if applying {
        palette.up
    } else if confirmed_running {
        palette.good
    } else if next_start {
        palette.accent
    } else {
        palette.line
    }
}

fn themed_card(palette: Palette) -> Div {
    div()
        .rounded_lg()
        .border_1()
        .border_color(rgb(palette.line))
        .text_color(rgb(palette.text))
        .bg(rgb(palette.surface))
        .p_4()
}

fn chip(label: impl Into<SharedString>, foreground: u32, background: u32) -> Div {
    div()
        .flex_shrink_0()
        .rounded_md()
        .px_2()
        .py_1()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(foreground))
        .bg(rgb(background))
        .child(label.into())
}

fn compact_chip(label: impl Into<SharedString>, foreground: u32, background: u32) -> Div {
    chip(label, foreground, background).px_2().py(px(1.))
}

fn settings_card(palette: Palette, title: &'static str, icon: &'static str) -> Div {
    div()
        .rounded_lg()
        .border_1()
        .border_color(rgb(palette.line))
        .bg(rgb(palette.surface))
        .child(
            div()
                .px_4()
                .py_3()
                .flex()
                .items_center()
                .gap_2()
                .child(line_icon(icon, palette.muted, 17.))
                .child(typography::card_title(palette, title)),
        )
}

fn settings_value_row(palette: Palette, label: &'static str, value: impl IntoElement) -> Div {
    div()
        .mx_4()
        .min_h(px(42.))
        .py_2()
        .border_t_1()
        .border_color(rgb(palette.line))
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            div()
                .min_w_0()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .child(label),
        )
        .child(div().flex_shrink_0().child(value))
}

fn form_row(
    palette: Palette,
    title: &'static str,
    detail: impl Into<SharedString>,
    control: impl IntoElement,
) -> Div {
    form_row_with_detail(palette, title, detail.into(), control)
}

fn form_row_with_detail(
    palette: Palette,
    title: &'static str,
    detail: impl IntoElement,
    control: impl IntoElement,
) -> Div {
    div()
        .mx_4()
        .min_h(px(60.))
        .py_3()
        .border_t_1()
        .border_color(rgb(palette.line))
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            div()
                .min_w_0()
                .flex_1()
                .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(title))
                .child(
                    div()
                        .mt_1()
                        .text_xs()
                        .text_color(rgb(palette.muted))
                        .child(detail),
                ),
        )
        .child(div().flex_shrink_0().child(control))
}

fn sidebar_rate(
    palette: Palette,
    icon: &'static str,
    label: &'static str,
    rate: String,
    color: u32,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap_1()
        .py_1()
        .text_color(rgb(palette.muted))
        .child(line_icon(icon, color, 13.))
        .child(label)
        .child(
            div()
                .flex_1()
                .text_right()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(palette.text))
                .child(rate),
        )
}

fn line_icon(path: &'static str, color: u32, side: f32) -> impl IntoElement {
    svg()
        .path(path)
        .size(px(side))
        .text_color(rgb(color))
        .flex_shrink_0()
}

fn subscription_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    primary: bool,
    cx: &App,
) -> Button {
    let palette = if gpui_kit::component::Theme::global(cx).is_dark() {
        DARK
    } else {
        LIGHT
    };
    let (background, foreground, hover, active): (Hsla, Hsla, Hsla, Hsla) = if primary {
        let accent = rgb(palette.accent);
        let text = rgb(palette.text);
        (
            accent.into(),
            rgb(palette.on_accent).into(),
            accent.blend(text.alpha(0.08)).into(),
            accent.blend(text.alpha(0.16)).into(),
        )
    } else {
        (
            rgb(palette.accent_fill).into(),
            rgb(palette.accent).into(),
            rgb(palette.hover).into(),
            rgb(palette.accent_fill).into(),
        )
    };
    Button::new(id)
        .label(label)
        .custom(
            ButtonCustomVariant::new(cx)
                .color(background)
                .foreground(foreground)
                .hover(hover)
                .active(active),
        )
        .bg(background)
        .border_1()
        .border_color(rgb(palette.line))
        .rounded_md()
        .font_weight(FontWeight::SEMIBOLD)
        .px_4()
        .py_2()
}

fn profile_action_button(
    palette: Palette,
    id: impl Into<ElementId>,
    label: &'static str,
    profile: &str,
) -> SemanticButton {
    semantic_secondary_button(palette, id, label)
        .accessibility_label(format!("{label}: {profile}"))
        .text_xs()
}

fn themed_secondary_button(
    palette: Palette,
    id: impl Into<ElementId>,
    caption: impl Into<SharedString>,
) -> SemanticButton {
    semantic_secondary_button(palette, id, caption)
}

fn semantic_secondary_button(
    palette: Palette,
    id: impl Into<ElementId>,
    caption: impl Into<SharedString>,
) -> SemanticButton {
    let caption = caption.into();
    SemanticButton::new(id)
        .accessibility_label(caption.clone())
        .rounded_md()
        .px_3()
        .py_1()
        .border_1()
        .border_color(rgb(palette.line))
        .bg(rgb(palette.accent_fill))
        .text_color(rgb(palette.accent))
        .cursor_pointer()
        .hover(move |style| style.bg(rgb(palette.hover)))
        .focus_visible(move |style| style.border_color(rgb(palette.accent)))
        .child(caption)
}

#[cfg(any(target_os = "linux", windows))]
fn provider_refresh_button(
    palette: Palette,
    locale: Locale,
    name: &str,
    pending: bool,
    busy: bool,
    unavailable: bool,
) -> SemanticButton {
    let disabled = busy || unavailable;
    let label = locale.message(if pending {
        Message::ProviderRefreshing
    } else if busy {
        Message::ProviderRefreshBusy
    } else if unavailable {
        Message::ProviderRefreshUnavailable
    } else {
        Message::Refresh
    });
    SemanticButton::new(SharedString::from(format!("provider-refresh:{name}")))
        .accessibility_label(format!("{label}: {name}"))
        .disabled(disabled)
        .rounded_md()
        .px_4()
        .py_2()
        .font_weight(FontWeight::SEMIBOLD)
        .border_1()
        .border_color(rgb(palette.line))
        .bg(rgb(if disabled {
            palette.canvas
        } else {
            palette.accent_fill
        }))
        .text_color(rgb(if disabled {
            palette.muted
        } else {
            palette.accent
        }))
        .child(label)
        .when(!disabled, |button| {
            button
                .cursor_pointer()
                .hover(move |style| style.bg(rgb(palette.hover)))
                .focus_visible(move |style| style.border_color(rgb(palette.accent)))
        })
}

fn secondary_button(
    palette: Palette,
    id: impl Into<ElementId>,
    label: &'static str,
) -> SemanticButton {
    semantic_secondary_button(palette, id, label)
        .font_weight(FontWeight::SEMIBOLD)
        .line_height(phi())
        .px_4()
        .py_2()
}

fn section_label(palette: Palette, label: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(palette.muted))
        .child(label.into())
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn active_telemetry(snapshot: &meow_paw::app::Snapshot) -> bool {
    // An apply can temporarily retain the previous controller's sample.
    // Do not show it as the status of the profile being applied.
    !snapshot.apply_pending()
        && matches!(snapshot.engine, meow_paw::app::EngineStatus::Running { .. })
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn entered_telemetry_session(old: &meow_paw::app::Snapshot, new: &meow_paw::app::Snapshot) -> bool {
    active_telemetry(new)
        && (!active_telemetry(old)
            || old.probe_epoch != new.probe_epoch
            || old.profile != new.profile)
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn telemetry_status_copy(snapshot: &meow_paw::app::Snapshot) -> Option<(Message, Message)> {
    use meow_paw::app::EngineStatus;
    let title = if snapshot.apply_pending() {
        Message::Applying
    } else {
        match snapshot.engine {
            EngineStatus::Starting => Message::OverviewStarting,
            EngineStatus::Stopping => Message::Stopping,
            EngineStatus::Error(_) | EngineStatus::MixedPortInUse { .. } => {
                return Some((
                    Message::OverviewEngineError,
                    Message::OverviewEngineErrorHint,
                ));
            }
            EngineStatus::Stopped | EngineStatus::Running { .. } => return None,
        }
    };
    Some((title, Message::TelemetryTransitionDetail))
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn rule_empty_copy(total: usize) -> (Message, Message) {
    if total == 0 {
        (Message::EmptyRuleSnapshot, Message::EmptyRuleSnapshotDetail)
    } else {
        (Message::NoMatchingRules, Message::RuleFilterDetail)
    }
}

fn telemetry_empty_state(palette: Palette, title: &'static str, detail: &'static str) -> Div {
    themed_card(palette)
        .flex()
        .flex_col()
        .gap_1()
        .px_3()
        .py_3()
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
        .child(div().text_sm().text_color(rgb(palette.muted)).child(detail))
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn session_phase(engine: &meow_paw::app::EngineStatus) -> (&'static str, Option<u16>) {
    use meow_paw::app::EngineStatus;
    match engine {
        EngineStatus::Running { mixed_port } => ("Running", Some(*mixed_port)),
        EngineStatus::Starting => ("Starting", None),
        EngineStatus::Stopping => ("Stopping", None),
        EngineStatus::Error(_) | EngineStatus::MixedPortInUse { .. } => ("Needs attention", None),
        EngineStatus::Stopped => ("Stopped", None),
    }
}

fn overview_missing_profile_message(phase: &str, running: bool) -> Message {
    if phase == "Starting" {
        Message::OverviewAwaitingProfile
    } else if phase == "Stopping" {
        Message::Stopping
    } else if phase == "Needs attention" {
        Message::OverviewUnknownProfile
    } else if running {
        Message::OverviewUnconfirmedProfile
    } else {
        Message::OverviewNoRunningProfile
    }
}

fn overview_missing_listener_message(phase: &str) -> Message {
    match phase {
        "Stopping" => Message::Stopping,
        "Needs attention" => Message::OverviewUnknownListener,
        _ => Message::OverviewNoListener,
    }
}

#[cfg(any(
    target_os = "linux",
    windows,
    all(target_os = "macos", feature = "macos-proxy-preview")
))]
fn actionable_proxy_error(state: meow_paw::app::ProxyState, error: Option<&str>) -> Option<&str> {
    error.filter(|text| {
        state != meow_paw::app::ProxyState::Unavailable
            || *text != meow_paw::system_proxy::ProxyError::Unsupported.to_string()
    })
}

#[cfg(any(
    target_os = "linux",
    windows,
    all(target_os = "macos", feature = "macos-proxy-preview")
))]
fn overview_proxy_status(
    state: meow_paw::app::ProxyState,
    error: Option<&str>,
) -> (Message, Option<Message>) {
    use meow_paw::app::ProxyState;
    let status = match state {
        ProxyState::Checking => Message::OverviewProxyChecking,
        ProxyState::Unavailable => Message::SystemProxyUnavailable,
        ProxyState::Off => Message::OverviewProxyOff,
        ProxyState::On(_) => Message::OverviewProxyOwned,
        ProxyState::Recovery => Message::OverviewProxyRecovery,
        ProxyState::Blocked => Message::OverviewProxyUnknown,
    };
    (
        status,
        actionable_proxy_error(state, error).map(|_| Message::OverviewProxyError),
    )
}

#[cfg(any(
    target_os = "linux",
    windows,
    all(target_os = "macos", feature = "macos-proxy-preview"),
    test
))]
fn overview_proxy_action(status: Message, error: Option<Message>) -> Option<Message> {
    if status == Message::OverviewProxyRecovery {
        Some(Message::OverviewProxyReviewRecovery)
    } else if error.is_some() {
        Some(Message::OverviewProxyReviewError)
    } else if status == Message::SystemProxyUnavailable {
        None
    } else {
        Some(Message::Settings)
    }
}

fn overview_current_profile(
    running: bool,
    applying: bool,
    active: Option<&std::path::Path>,
) -> Option<&std::path::Path> {
    if running && !applying { active } else { None }
}

fn overview_show_next_profile(current: Option<&Path>, next: Option<&Path>) -> bool {
    !matches!((current, next), (Some(current), Some(next)) if current.as_os_str() == next.as_os_str())
}

fn overview_refresh_path<'a>(
    current: Option<&'a std::path::Path>,
    known_subscriptions: &[PathBuf],
) -> Option<&'a std::path::Path> {
    current.filter(|path| {
        known_subscriptions
            .iter()
            .any(|known| known.as_path() == *path)
    })
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn mode_groups(
    inventory: &meow_paw::engine::controller::Inventory,
    mode: Option<meow_paw::engine::controller::RoutingMode>,
) -> Vec<(&String, &meow_paw::engine::controller::Proxy)> {
    use meow_paw::engine::controller::RoutingMode;
    let global = inventory.groups.get_key_value("GLOBAL");
    let mut visible: Vec<_> = inventory
        .groups
        .iter()
        .filter(|(name, group)| name.as_str() != "GLOBAL" && !group.hidden)
        .collect();
    if mode == Some(RoutingMode::Direct) {
        visible.clear();
    } else if mode == Some(RoutingMode::Global) {
        visible.clear();
        if let Some((key, group)) = global {
            visible.push((key, group));
            if let Some(active) = group.now.as_ref()
                && active != key
                && let Some(selected) = inventory.groups.get_key_value(active)
                && !selected.1.hidden
            {
                visible.push(selected);
            }
        }
    } else if visible.is_empty() {
        visible.extend(global);
    }
    visible
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn proxy_direct_active(snapshot: &meow_paw::app::Snapshot) -> bool {
    matches!(snapshot.engine, meow_paw::app::EngineStatus::Running { .. })
        && !snapshot.apply_pending()
        && !snapshot.inventory_stale
        && snapshot.mode == Some(meow_paw::engine::controller::RoutingMode::Direct)
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn proxy_missing_inventory_messages(
    snapshot: &meow_paw::app::Snapshot,
) -> Option<(Message, Message)> {
    use meow_paw::app::EngineStatus;
    if snapshot.inventory.is_some() {
        None
    } else if snapshot.inventory_stale {
        Some((Message::OverviewRouteUnavailable, Message::ProxyRoutesRetry))
    } else if matches!(
        snapshot.engine,
        EngineStatus::Starting | EngineStatus::Running { .. }
    ) {
        Some((
            Message::ProxyRoutesWaiting,
            Message::ProxyRoutesWaitingDetail,
        ))
    } else {
        None
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn proxy_apply_pending(palette: Palette, locale: Locale) -> Div {
    let message = match locale {
        Locale::En => "Profile apply pending. Waiting for current route information.",
        Locale::ZhCn => "配置应用尚未完成，正在等待当前路线信息。",
    };
    div().child(
        div()
            .id("proxy-apply-pending")
            .test_support()
            .role(Role::Label)
            .aria_label(message)
            .text_sm()
            .text_color(rgb(palette.muted))
            .child(message),
    )
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn direct_proxy_explanation(palette: Palette, locale: Locale) -> Div {
    let explanation = match locale {
        Locale::En => {
            "Direct mode sends traffic directly. Switch to Rule or Global to use proxy group selections."
        }
        Locale::ZhCn => "直连模式下流量直接连接。切换到规则或全局模式后，可使用代理分组选择。",
    };
    div().child(
        div()
            .id("proxy-direct-explanation")
            .test_support()
            .role(Role::Label)
            .aria_label(explanation)
            .text_sm()
            .text_color(rgb(palette.muted))
            .child(explanation),
    )
}

#[cfg(any(target_os = "linux", windows))]
#[derive(Clone, Copy, PartialEq, Eq)]
enum GroupRouteField {
    Url,
    Filter,
}

#[cfg(any(target_os = "linux", windows))]
impl GroupRouteField {
    fn label(self, locale: Locale) -> &'static str {
        match self {
            Self::Url => localized_proxy_tool(locale, "Group latency test URL", "分组测速网址"),
            Self::Filter => localized_proxy_tool(locale, "Filter this group", "筛选当前分组"),
        }
    }
}

#[cfg(any(target_os = "linux", windows))]
struct GroupRouteInput {
    input: Entity<InputState>,
    _changes: Subscription,
}

#[cfg(any(target_os = "linux", windows))]
impl GroupRouteInput {
    fn new(
        name: &str,
        field: GroupRouteField,
        value: SharedString,
        locale: Locale,
        window: &mut Window,
        cx: &mut Context<Paw>,
    ) -> Self {
        let placeholder = (field == GroupRouteField::Filter)
            .then(|| locale.message(Message::ProxyFilterPlaceholder));
        let input = cx.new(|cx| {
            let mut state = InputState::new(window, cx).default_value(value);
            if let Some(placeholder) = placeholder {
                state = state.placeholder(placeholder);
            }
            state
        });
        let group = name.to_owned();
        let changes = cx.subscribe(&input, move |paw, input, event, cx| {
            if matches!(event, InputEvent::Change) {
                if field == GroupRouteField::Filter {
                    paw.queue_group_filter(&group, input.read(cx).value());
                }
                if field == GroupRouteField::Url {
                    paw.queue_group_test_url(&group, input.read(cx).value());
                    if paw
                        .snapshot
                        .group_probe
                        .as_ref()
                        .is_some_and(|run| run.group == group)
                        && let Some(desktop) = &paw.desktop
                    {
                        desktop.invalidate_group_probe();
                    }
                }
                cx.notify();
            }
        });
        Self {
            input,
            _changes: changes,
        }
    }
}

#[cfg(any(target_os = "linux", windows))]
#[derive(Default)]
struct GroupRouteTools {
    open: Option<GroupRouteField>,
    url: Option<GroupRouteInput>,
    filter: Option<GroupRouteInput>,
    hide_details: bool,
}

#[cfg(any(target_os = "linux", windows))]
impl GroupRouteTools {
    fn input(&self, field: GroupRouteField) -> Option<&GroupRouteInput> {
        match field {
            GroupRouteField::Url => self.url.as_ref(),
            GroupRouteField::Filter => self.filter.as_ref(),
        }
    }
}

#[cfg(any(target_os = "linux", windows))]
fn localized_proxy_tool(locale: Locale, en: &'static str, zh: &'static str) -> &'static str {
    match locale {
        Locale::En => en,
        Locale::ZhCn => zh,
    }
}

#[cfg(any(target_os = "linux", windows))]
fn proxy_tool_button(
    palette: Palette,
    id: String,
    label: &str,
    icon: &'static str,
    active: bool,
) -> SemanticButton {
    SemanticButton::new(SharedString::from(id))
        .accessibility_label(label.to_owned())
        .styles(|styles| styles.disabled(|state| state.opacity(0.38)))
        .size(px(26.))
        .rounded_md()
        .border_1()
        .border_color(rgb(if active {
            palette.line
        } else {
            palette.surface
        }))
        .bg(rgb(if active {
            palette.accent_fill
        } else {
            palette.surface
        }))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |style| style.bg(rgb(palette.accent_fill)))
        .focus_visible(move |style| style.border_color(rgb(palette.accent)))
        .child(line_icon(
            icon,
            if active { palette.accent } else { palette.text },
            16.,
        ))
}

#[cfg(any(target_os = "linux", windows))]
fn proxy_tool_slot(
    kind: &'static str,
    name: &str,
    hint: &'static str,
    button: SemanticButton,
) -> impl IntoElement {
    proxy_tool_slot_with_tooltip(kind, name, button, move |window, cx| {
        gpui_kit::component::tooltip::Tooltip::new(hint).build(window, cx)
    })
}

#[cfg(any(target_os = "linux", windows))]
fn proxy_tool_slot_with_tooltip(
    kind: &'static str,
    name: &str,
    button: SemanticButton,
    tooltip: impl Fn(&mut Window, &mut App) -> AnyView + 'static,
) -> impl IntoElement {
    div()
        .id(SharedString::from(format!("tool-slot:{name}:{kind}")))
        .flex_shrink_0()
        .on_click(|_: &ClickEvent, _, cx| cx.stop_propagation())
        .tooltip(tooltip)
        .child(button)
}

#[cfg(any(target_os = "linux", windows))]
fn proxy_group_expand_label(locale: Locale, open: bool) -> &'static str {
    if open {
        localized_proxy_tool(locale, "Collapse group", "折叠分组")
    } else {
        localized_proxy_tool(locale, "Expand group", "展开分组")
    }
}

#[cfg(any(target_os = "linux", windows))]
fn proxy_group_expand_tooltip(
    paw: WeakEntity<Paw>,
    name: &str,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let name = name.to_owned();
    move |window, cx| {
        let paw = paw.clone();
        let name = name.clone();
        // GPUI keeps the tooltip view while the pointer remains on its trigger.
        // Read the group when that view paints, not while building its trigger
        // or only when the hover timer first fires.
        gpui_kit::component::tooltip::Tooltip::element(move |_, cx| {
            let label = paw.upgrade().map_or("", |paw| {
                let paw = paw.read(cx);
                let filtering = !paw.search.read(cx).value().trim().is_empty();
                proxy_group_expand_label(paw.locale, paw.proxy_group_is_open(&name, filtering))
            });
            gpui_kit::base::TestTextExt::test_text(SharedString::from(label), label)
        })
        .build(window, cx)
    }
}

#[cfg(any(target_os = "linux", windows))]
fn route_grid_track() -> Div {
    // Keep intrinsic text, controls and card border/padding out of the flex basis.
    // Empty tail tracks must use exactly the same outer geometry as the filled ones.
    div().flex_1().min_w_0()
}

#[cfg(any(target_os = "linux", windows))]
fn route_type_badge(palette: Palette, kind: &str) -> Div {
    div().flex().child(
        div()
            .min_w_0()
            .truncate()
            .rounded_sm()
            .border_1()
            .border_color(rgb(palette.line))
            .px_1()
            .text_size(px(10.))
            .line_height(px(14.))
            .text_color(rgb(palette.muted))
            .child(kind.to_owned()),
    )
}

#[cfg(any(target_os = "linux", windows))]
fn route_columns(width: Pixels) -> usize {
    if width > px(1920.) {
        5
    } else if width > px(1450.) {
        4
    } else if width > px(1024.) {
        3
    } else if width >= px(600.) {
        2
    } else {
        1
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn unique_route_members(names: &[String]) -> Vec<(usize, &str)> {
    let mut seen = std::collections::HashSet::new();
    names
        .iter()
        .map(String::as_str)
        .enumerate()
        .filter(|(_, name)| seen.insert(*name))
        .collect()
}

#[cfg(any(target_os = "linux", windows))]
impl ProxyOrder {
    fn next(self) -> Self {
        match self {
            Self::Configured => Self::Delay,
            Self::Delay => Self::Name,
            Self::Name => Self::Configured,
        }
    }

    fn message(self) -> Message {
        match self {
            Self::Configured => Message::SortDefault,
            Self::Delay => Message::SortLatency,
            Self::Name => Message::SortName,
        }
    }
}

#[cfg(any(target_os = "linux", windows))]
type RouteDelayMap<'a> = std::collections::HashMap<&'a str, Option<u32>>;

#[cfg(any(target_os = "linux", windows))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RouteDetails<'a> {
    kind: &'a str,
    udp: bool,
    tfo: bool,
    xudp: bool,
    mptcp: bool,
    smux: bool,
    current: Option<&'a str>,
}

#[cfg(any(target_os = "linux", windows))]
fn unambiguous_route_details(
    inventory: &meow_paw::engine::controller::Inventory,
) -> HashMap<&str, Option<RouteDetails<'_>>> {
    let mut kinds = HashMap::new();
    for (name, proxy) in inventory
        .groups
        .iter()
        .map(|(name, proxy)| (name.as_str(), proxy))
        .chain(
            inventory
                .nodes
                .iter()
                .map(|node| (node.name.as_str(), &node.proxy)),
        )
    {
        let kind = proxy.kind.trim();
        let valid = !kind.is_empty()
            && kind.len() <= 24
            && kind
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_+".contains(&b));
        kinds
            .entry(name)
            .and_modify(|kind| *kind = None)
            .or_insert(valid.then_some(RouteDetails {
                kind,
                udp: proxy.udp == Some(true),
                tfo: proxy.tfo,
                xudp: proxy.xudp,
                mptcp: proxy.mptcp,
                smux: proxy.smux,
                current: proxy.now.as_deref().filter(|name| !name.trim().is_empty()),
            }));
    }
    kinds
}

#[cfg(any(target_os = "linux", windows))]
fn unambiguous_route_delays(
    inventory: &meow_paw::engine::controller::Inventory,
) -> RouteDelayMap<'_> {
    let mut delays = std::collections::HashMap::new();
    let routes = inventory
        .groups
        .iter()
        .chain(inventory.nodes.iter().map(|node| (&node.name, &node.proxy)));
    for (name, proxy) in routes {
        delays
            .entry(name.as_str())
            .and_modify(|delay| *delay = None)
            .or_insert_with(|| proxy.latest_delay_ms().map(u32::from));
    }
    delays
}

#[cfg(any(target_os = "linux", windows))]
fn route_delays<'a>(
    order: ProxyOrder,
    history_delays: &'a RouteDelayMap<'a>,
    inventory: &meow_paw::engine::controller::Inventory,
    comparison: Option<&'a meow_paw::app::GroupProbeResults>,
) -> std::borrow::Cow<'a, RouteDelayMap<'a>> {
    if order == ProxyOrder::Delay
        && let Some(comparison) = comparison
    {
        // A comparison shares one URL and run; don't mix unrelated history.
        let mut delays = std::collections::HashMap::new();
        for (target, status) in comparison.rows() {
            if meow_paw::app::unique_proxy(inventory, &target.name).as_ref() == Some(&target.origin)
                && let Some(meow_paw::app::ProxyProbeStatus::Measured(ms)) = status
            {
                delays.insert(target.name.as_str(), Some(*ms));
            }
        }
        std::borrow::Cow::Owned(delays)
    } else {
        std::borrow::Cow::Borrowed(history_delays)
    }
}

#[cfg(any(target_os = "linux", windows))]
fn proxy_feedback_color(palette: Palette, measured_ms: Option<u32>) -> u32 {
    match measured_ms {
        Some(1..=249) => palette.good,
        Some(250..=399) => palette.accent,
        Some(400..) => palette.warn,
        None | Some(0) => palette.muted,
    }
}

#[cfg(any(target_os = "linux", windows))]
fn proxy_feedback_label(
    locale: Locale,
    source: Option<meow_paw::app::ProxyProbeSource>,
    text: &str,
    comparison_orders_rows: bool,
) -> String {
    use meow_paw::app::ProxyProbeSource::{Comparison, Single};
    let label = match (locale, source) {
        (Locale::En, Some(Single)) => "Single test",
        (Locale::En, Some(Comparison)) => "Group comparison",
        (Locale::En, None) => "Connection history",
        (Locale::ZhCn, Some(Single)) => "单节点测速",
        (Locale::ZhCn, Some(Comparison)) => "分组测速",
        (Locale::ZhCn, None) => "历史延迟",
    };
    let explanation = match (locale, comparison_orders_rows && source == Some(Single)) {
        (Locale::En, true) => " · Sorted by group comparison",
        (Locale::ZhCn, true) => " · 按分组测速结果排序",
        (_, false) => "",
    };
    format!("{label}: {text}{explanation}")
}

#[cfg(any(target_os = "linux", windows))]
fn route_delay(delays: &RouteDelayMap<'_>, name: &str) -> Option<u32> {
    delays.get(name).copied().flatten()
}

#[cfg(any(target_os = "linux", windows))]
fn sort_route_members(
    members: &mut [(usize, &str)],
    order: ProxyOrder,
    delays: &RouteDelayMap<'_>,
) {
    match order {
        ProxyOrder::Configured => {}
        ProxyOrder::Delay => {
            members.sort_by_key(|(index, name)| {
                let delay = route_delay(delays, name);
                (delay.is_none(), delay, *index)
            });
        }
        ProxyOrder::Name => {
            members.sort_by_cached_key(|(index, name)| (name.to_lowercase(), *index))
        }
    }
}

#[cfg(any(target_os = "linux", windows))]
fn route_matches(name: &str, normalized_query: &str) -> bool {
    normalized_query.is_empty() || name.to_lowercase().contains(normalized_query)
}

#[cfg(any(target_os = "linux", windows))]
fn route_matches_rich(
    name: &str,
    normalized_query: &str,
    delay_ms: Option<u32>,
    probe_failed: bool,
    details: Option<RouteDetails<'_>>,
) -> bool {
    if normalized_query.is_empty() {
        return true;
    }
    let lower = name.to_lowercase();
    normalized_query.split_whitespace().all(|token| {
        if let Some(rest) = token.strip_prefix("delay<=")
            && let Ok(limit) = rest.parse::<u32>()
        {
            return delay_ms.is_some_and(|ms| ms <= limit);
        }
        if let Some(rest) = token.strip_prefix("delay<")
            && let Ok(limit) = rest.parse::<u32>()
        {
            return delay_ms.is_some_and(|ms| ms < limit);
        }
        if let Some(rest) = token.strip_prefix("delay>=")
            && let Ok(limit) = rest.parse::<u32>()
        {
            return delay_ms.is_some_and(|ms| ms >= limit);
        }
        if let Some(rest) = token.strip_prefix("delay>")
            && let Ok(limit) = rest.parse::<u32>()
        {
            return delay_ms.is_some_and(|ms| ms > limit);
        }
        if let Some(rest) = token.strip_prefix("delay=") {
            return match rest {
                "timeout" | "error" => probe_failed,
                "untested" => delay_ms.is_none() && !probe_failed,
                _ => rest
                    .parse::<u32>()
                    .ok()
                    .is_some_and(|exact| delay_ms == Some(exact)),
            };
        }
        if let Some(proto) = token
            .strip_prefix("type=")
            .or_else(|| token.strip_prefix("proto="))
            .filter(|p| !p.is_empty())
        {
            return details.is_some_and(|d| d.kind.to_lowercase().contains(proto));
        }
        lower.contains(token)
    })
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn detail_row_index(
    selection: &ConnectionDetailSelection,
    snapshot: &meow_paw::app::Snapshot,
    closed: bool,
) -> Option<usize> {
    match selection {
        ConnectionDetailSelection::Closed(key) if closed => snapshot
            .connection_history
            .recent_keyed()
            .position(|(candidate, _)| candidate == *key),
        ConnectionDetailSelection::Active { sample, index } if !closed => {
            let captured = sample.get(*index)?;
            let current = snapshot.connections.as_ref()?;
            if std::sync::Arc::ptr_eq(sample, current) {
                return current.get(*index).map(|_| *index);
            }
            if captured.id.is_empty()
                || sample.iter().filter(|row| row.id == captured.id).count() != 1
            {
                return None;
            }
            let mut matches = current
                .iter()
                .enumerate()
                .filter(|(_, row)| row.id == captured.id);
            let (index, row) = matches.next()?;
            if matches.next().is_some() || !same_connection_identity(captured, row) {
                return None;
            }
            Some(index)
        }
        _ => None,
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn same_connection_identity(
    a: &meow_paw::engine::controller::Connection,
    b: &meow_paw::engine::controller::Connection,
) -> bool {
    a.id == b.id
        && a.metadata.host == b.metadata.host
        && a.metadata.destination_ip == b.metadata.destination_ip
        && a.metadata.destination_port == b.metadata.destination_port
        && a.metadata.network == b.metadata.network
        && a.chains == b.chains
        && a.rule == b.rule
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn connection_transport<'a>(network: Option<&'a str>, unknown: &'a str) -> &'a str {
    network
        .filter(|value| {
            !value.is_empty()
                && value.len() <= 64
                && value
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
        })
        .unwrap_or(unknown)
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn connection_total(value: Option<u64>, locale: Locale) -> String {
    value
        .map(bytes)
        .unwrap_or_else(|| locale.message(Message::UnknownValue).to_owned())
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn small_connection_button(id: impl Into<ElementId>, label: &'static str, cx: &App) -> Button {
    subscription_button(id, label, false, cx)
        .small()
        .px_2()
        .py_1()
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn connection_close_button(
    palette: Palette,
    id: &str,
    destination: &str,
    locale: Locale,
    disabled: bool,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> SemanticButton {
    semantic_secondary_button(
        palette,
        SharedString::from(format!("connection-close:{id}")),
        locale.message(Message::CloseConnection),
    )
    .accessibility_label(format!(
        "{}: {destination}",
        locale.message(Message::CloseConnectionAction)
    ))
    .disabled(disabled)
    .px_2()
    .text_xs()
    .on_click(move |event, window, cx| {
        if disabled {
            return;
        }
        if matches!(event, ClickEvent::Keyboard(_)) {
            cx.stop_propagation();
        }
        on_close(event, window, cx);
    })
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn connection_detail_area(
    palette: Palette,
    connection: &meow_paw::engine::controller::Connection,
    destination: &str,
    route: &str,
    closed: bool,
    locale: Locale,
    close: Button,
) -> Div {
    let unknown = locale.message(Message::UnknownValue);
    let field = |label: &'static str, value: String| {
        div()
            .flex()
            .gap_3()
            .items_start()
            .text_sm()
            .child(
                div()
                    .w(px(105.))
                    .flex_shrink_0()
                    .text_color(rgb(palette.muted))
                    .child(label),
            )
            .child(div().flex_1().min_w_0().child(value))
    };
    let value = |text: &str| {
        if text.is_empty() || text == "—" {
            unknown.to_owned()
        } else {
            text.to_owned()
        }
    };
    div()
        .px_4()
        .py_3()
        .border_b_1()
        .border_color(rgb(palette.line))
        .bg(rgb(palette.chrome))
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(locale.message(Message::ConnectionDetails)),
                )
                .child(close),
        )
        .child(field(
            locale.message(Message::DestinationColumn),
            value(destination),
        ))
        .child(field(locale.message(Message::RouteColumn), value(route)))
        .child(field(
            locale.message(Message::RuleColumn),
            value(&connection.rule),
        ))
        .child(field(
            locale.message(Message::Transport),
            connection_transport(connection.metadata.network.as_deref(), unknown).to_owned(),
        ))
        .child(
            div()
                .text_xs()
                .text_color(rgb(palette.muted))
                .child(locale.message(if closed {
                    Message::ClosedSampleTotals
                } else {
                    Message::CurrentSampleTotals
                })),
        )
        .child(field(
            locale.message(Message::Upload),
            connection_total(connection.upload, locale),
        ))
        .child(field(
            locale.message(Message::Download),
            connection_total(connection.download, locale),
        ))
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn connection_empty_messages(closed: bool, total: usize) -> (Message, Message) {
    if total == 0 {
        if closed {
            (
                Message::NoClosedConnections,
                Message::NoClosedConnectionsDetail,
            )
        } else {
            (
                Message::NoActiveConnections,
                Message::ListenerConnectionsDetail,
            )
        }
    } else {
        (
            Message::NoMatchingConnections,
            Message::ConnectionFilterDetail,
        )
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn rule_row(line: Div, kind: Div, payload: Div, policy: Div) -> Div {
    div()
        .flex()
        .gap_2()
        .px_3()
        .py_1()
        .items_center()
        .text_sm()
        .child(line.w(px(48.)).flex_shrink_0().text_right())
        .child(kind.w(px(140.)).min_w_0().flex_shrink(1.))
        .child(payload.flex_1().min_w_0())
        .child(policy.w(px(112.)).min_w_0().flex_shrink(1.))
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn destination_label(host: &str, port: &serde_json::Value) -> String {
    if host.is_empty() {
        return "—".into();
    }
    let port = port
        .as_u64()
        .and_then(|p| u16::try_from(p).ok())
        .or_else(|| port.as_str()?.parse::<u16>().ok())
        .filter(|&p| p != 0);
    match port {
        Some(p) if host.contains(':') => format!("[{host}]:{p}"),
        Some(p) => format!("{host}:{p}"),
        None => host.to_owned(),
    }
}

fn traffic_legend(palette: Palette, label: &'static str, color: u32) -> Div {
    div()
        .flex()
        .items_center()
        .gap_1()
        .text_xs()
        .text_color(rgb(palette.muted))
        .child(div().size(px(7.)).rounded_full().bg(rgb(color)))
        .child(label)
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos", windows)))]
type TrafficBars = Option<(u64, Vec<Option<(f32, f32)>>)>;

#[cfg(all(test, any(target_os = "linux", target_os = "macos", windows)))]
fn traffic_bars(samples: &[Option<meow_paw::app::TrafficRate>], height: f32) -> TrafficBars {
    let peak = samples.iter().flatten().map(|s| s.up.max(s.down)).max()?;
    let scale = |value: u64| {
        if peak == 0 || value == 0 {
            0.
        } else {
            (height * (value.min(peak) as f64 / peak as f64) as f32).max(1.)
        }
    };
    Some((
        peak,
        samples
            .iter()
            .map(|sample| sample.map(|s| (scale(s.up), scale(s.down))))
            .collect(),
    ))
}

#[cfg(any(target_os = "linux", windows))]
fn provider_expiry_label(locale: Locale, expiry: u64, now: Option<u64>) -> Option<String> {
    const DAY: u64 = 86_400;
    let label = if expiry == 0 {
        match locale {
            Locale::En => "No expiration",
            Locale::ZhCn => "无到期时间",
        }
        .into()
    } else {
        let remaining = expiry.saturating_sub(now?);
        match (remaining, locale) {
            (0, Locale::En) => "Expired".into(),
            (0, Locale::ZhCn) => "已到期".into(),
            (1..DAY, Locale::En) => "Expires in less than 24 h".into(),
            (1..DAY, Locale::ZhCn) => "不到 24 小时后到期".into(),
            (DAY.., Locale::En) if remaining / DAY == 1 => "Expires in 1 day".into(),
            (DAY.., Locale::En) => format!("Expires in {} days", remaining / DAY),
            (DAY.., Locale::ZhCn) => format!("{} 天后到期", remaining / DAY),
        }
    };
    Some(label)
}

#[cfg(any(target_os = "linux", windows))]
fn provider_quota_fraction(upload: u64, download: u64, total: u64) -> Option<f32> {
    (total > 0).then(|| upload.saturating_add(download).min(total) as f32 / total as f32)
}

fn bytes(value: u64) -> String {
    if value < 1024 {
        return format!("{value} B");
    }
    let mut amount = value as f64 / 1024.;
    for unit in ["KiB", "MiB", "GiB", "TiB"] {
        if amount < 1024. || unit == "TiB" {
            return format!("{amount:.1} {unit}");
        }
        amount /= 1024.;
    }
    unreachable!()
}

fn paw_badge(size: f32) -> Div {
    div()
        .size(px(size))
        .flex_shrink_0()
        .child(img(crate::brand::MARK).size_full())
}

#[cfg(test)]
mod tests {
    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn confirmed_profile_without_sample_waits_for_proxy_inventory() {
        use super::{Locale, Message, proxy_missing_inventory_messages};
        use meow_paw::app::{EngineStatus, Snapshot};
        let mut snapshot = Snapshot::default();
        assert!(proxy_missing_inventory_messages(&snapshot).is_none());
        snapshot.engine = EngineStatus::Starting;
        let waiting = Some((
            Message::ProxyRoutesWaiting,
            Message::ProxyRoutesWaitingDetail,
        ));
        assert_eq!(proxy_missing_inventory_messages(&snapshot), waiting);
        snapshot.engine = EngineStatus::Running { mixed_port: 7890 };
        snapshot.profile = Some("fixture-subscription".into());
        assert_eq!(proxy_missing_inventory_messages(&snapshot), waiting);
        snapshot.inventory_stale = true;
        assert!(
            proxy_missing_inventory_messages(&snapshot)
                == Some((Message::OverviewRouteUnavailable, Message::ProxyRoutesRetry))
        );
        snapshot.inventory = Some(std::sync::Arc::new(Default::default()));
        assert!(proxy_missing_inventory_messages(&snapshot).is_none());
        for locale in [Locale::En, Locale::ZhCn] {
            assert_ne!(
                locale.message(Message::ProxyRoutesWaiting),
                locale.message(Message::OverviewRouteUnavailable)
            );
        }
    }

    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn provider_expiry_distinguishes_perpetual_expired_and_remaining_time() {
        use super::{Locale, provider_expiry_label};
        let en = |expiry, now| provider_expiry_label(Locale::En, expiry, now);
        assert_eq!(en(0, None).as_deref(), Some("No expiration"));
        assert_eq!(en(10, None), None);
        assert_eq!(en(9, Some(10)).as_deref(), Some("Expired"));
        assert_eq!(en(10, Some(10)).as_deref(), Some("Expired"));
        assert_eq!(
            en(11, Some(10)).as_deref(),
            Some("Expires in less than 24 h")
        );
        assert_eq!(en(86_410, Some(10)).as_deref(), Some("Expires in 1 day"));
        assert_eq!(en(172_810, Some(10)).as_deref(), Some("Expires in 2 days"));
        assert_eq!(
            provider_expiry_label(Locale::ZhCn, 9, Some(10)).as_deref(),
            Some("已到期"),
        );
    }

    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn provider_quota_keeps_unknown_zero_and_overage_distinct() {
        assert_eq!(super::provider_quota_fraction(5, 8, 0), None);
        assert_eq!(super::provider_quota_fraction(0, 0, 20), Some(0.));
        assert_eq!(super::provider_quota_fraction(1, 4, 20), Some(0.25));
        assert_eq!(super::provider_quota_fraction(10, 15, 20), Some(1.));
        assert_eq!(
            super::provider_quota_fraction(u64::MAX, u64::MAX, 20),
            Some(1.)
        );
    }

    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn rule_set_text_hides_url_like_and_control_values() {
        use super::safe_rule_set_text;
        assert_eq!(safe_rule_set_text("work rules", "hidden"), "work rules");
        assert_eq!(
            safe_rule_set_text("2026-11-26T12:30:00Z", "hidden"),
            "2026-11-26T12:30:00Z"
        );
        for value in [
            "https://example.test/token",
            "name?token=secret",
            "user@host",
            "line\nbreak",
        ] {
            assert_eq!(safe_rule_set_text(value, "hidden"), "hidden");
        }
    }

    use super::Page;

    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn shortcut_filter_visibility_tracks_rendered_page_states() {
        use super::page_filter_rendered;
        use meow_paw::app::{EngineStatus, LogHistory, Snapshot};
        use meow_paw::engine::controller::Inventory;
        use std::sync::Arc;

        let mut snapshot = Snapshot::default();
        let visible = |page, snapshot: &Snapshot, sets, closed| {
            page_filter_rendered(page, snapshot, sets, closed)
        };
        for page in Page::ALL {
            assert_eq!(
                visible(page, &snapshot, false, false),
                matches!(page, Page::Profiles | Page::Settings)
            );
        }
        snapshot.inventory = Some(Arc::new(Inventory::default()));
        snapshot.logs = Some(LogHistory::default());
        snapshot.rules = Some(Arc::new(vec![]));
        snapshot.connections = Some(Arc::new(vec![]));
        assert!(visible(Page::Proxies, &snapshot, false, false));
        assert!(visible(Page::Logs, &snapshot, false, false));
        assert!(!visible(Page::Rules, &snapshot, false, false));
        assert!(!visible(Page::Connections, &snapshot, false, true));
        snapshot.engine = EngineStatus::Running { mixed_port: 7890 };
        assert!(visible(Page::Rules, &snapshot, false, false));
        assert!(!visible(Page::Rules, &snapshot, true, false));
        snapshot.rules = None;
        assert!(!visible(Page::Rules, &snapshot, false, false));
        assert!(visible(Page::Connections, &snapshot, false, false));
        snapshot.connections = None;
        assert!(!visible(Page::Connections, &snapshot, false, false));
        assert!(visible(Page::Connections, &snapshot, false, true));
        assert!(visible(Page::Profiles, &snapshot, false, false));
        for page in [Page::Overview, Page::Unlock] {
            assert!(!visible(page, &snapshot, false, false));
        }
    }

    #[test]
    fn subscription_expiry_only_renders_known_utc_dates() {
        assert_eq!(
            super::provider_date(1_800_000_000).as_deref(),
            Some("2027-01-15")
        );
        for value in [0, -1, i64::MAX] {
            assert!(super::provider_date(value).is_none());
        }
    }

    #[test]
    fn profile_card_border_distinguishes_pending_running_and_staged() {
        use super::{LIGHT, profile_card_border};

        assert_eq!(profile_card_border(LIGHT, false, false, false), LIGHT.line);
        assert_eq!(profile_card_border(LIGHT, false, false, true), LIGHT.accent);
        assert_eq!(profile_card_border(LIGHT, true, false, true), LIGHT.good);
        assert_eq!(profile_card_border(LIGHT, false, true, true), LIGHT.up);
    }

    #[test]
    fn profile_filter_uses_only_displayed_names_and_preserves_editors() {
        use super::{
            Locale, ProfileListState, SubscriptionMetadata, local_profile_display_name,
            page_search::Pattern, profile_card_visible, profile_list_state,
            subscription_display_name,
        };
        use std::path::Path;

        let id = "0123456789abcdef0123456789abcdef".parse().unwrap();
        let metadata = SubscriptionMetadata {
            name: Some("办公 Work".into()),
            interval: None,
            user_info: None,
            automatic_refresh_due_at: None,
        };
        let names = [
            local_profile_display_name(Path::new("/private/secret/Home.yaml")),
            local_profile_display_name(Path::new("/other/Home.yaml")),
            subscription_display_name(Locale::En, id, Some(&metadata)),
            subscription_display_name(Locale::En, id, None),
        ];
        let count = |query| {
            names
                .iter()
                .filter(|name| Pattern::plain(query).matches(name))
                .count()
        };
        assert_eq!(count(""), 4);
        assert_eq!(count("  "), 4);
        assert_eq!(count(" HOME "), 2);
        assert_eq!(count("办公"), 1);
        assert_eq!(count("work"), 1);
        assert_eq!(count("01234567"), 1);
        for hidden in [
            "private",
            "secret",
            "/other/",
            "https://example.test/token",
            "contents",
        ] {
            assert_eq!(count(hidden), 0);
        }
        assert_eq!(profile_list_state(0, 0), ProfileListState::Empty);
        assert_eq!(
            profile_list_state(names.len(), 0),
            ProfileListState::NoMatches
        );
        assert_eq!(
            profile_list_state(names.len(), count("home")),
            ProfileListState::Matches
        );
        assert!(profile_card_visible(false, true));
        assert!(!profile_card_visible(false, false));
    }

    #[test]
    fn subscription_path_enumeration_does_not_read_records() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("0123456789abcdef0123456789abcdef.json");
        // This is deliberately not a valid subscription record.
        std::fs::write(&path, b"invalid").unwrap();
        assert_eq!(
            super::subscription_paths(dir.path().into()).unwrap(),
            vec![path]
        );
    }

    #[test]
    fn removal_preserves_selected_remembered_running_and_applying_profiles() {
        use super::removal_has_profile_reference;
        use std::path::{Path, PathBuf};
        let path = Path::new("subscription.json");
        let other = Path::new("other.json");
        assert!(!removal_has_profile_reference(
            path,
            Some(other),
            &[PathBuf::from(other)],
            Some(other),
            Some(other)
        ));
        assert!(removal_has_profile_reference(
            path,
            Some(path),
            &[],
            None,
            None
        ));
        assert!(removal_has_profile_reference(
            path,
            None,
            &[path.to_path_buf()],
            None,
            None
        ));
        assert!(removal_has_profile_reference(
            path,
            None,
            &[],
            Some(path),
            None
        ));
        assert!(removal_has_profile_reference(
            path,
            None,
            &[],
            None,
            Some(path)
        ));
    }

    #[test]
    fn older_metadata_batches_cannot_replace_manual_results() {
        use super::{DisplayInterval, SubscriptionMetadata, merge_subscription_metadata};
        use std::{collections::HashMap, path::PathBuf};

        let refreshed = PathBuf::from("refreshed.json");
        let failed = PathBuf::from("failed.json");
        let untouched = PathBuf::from("untouched.json");
        let removed = PathBuf::from("removed.json");
        let old = Some(SubscriptionMetadata {
            name: None,
            interval: Some(DisplayInterval::Provider(60)),
            user_info: None,
            automatic_refresh_due_at: None,
        });
        let new = Some(SubscriptionMetadata {
            name: Some("New name".into()),
            interval: Some(DisplayInterval::Provider(120)),
            user_info: None,
            automatic_refresh_due_at: None,
        });
        let mut current = HashMap::from([(refreshed.clone(), new.clone()), (failed.clone(), None)]);
        merge_subscription_metadata(
            &mut current,
            &[refreshed.clone(), failed.clone(), untouched.clone()],
            vec![
                (refreshed.clone(), old.clone()),
                (failed.clone(), old.clone()),
                (untouched.clone(), old.clone()),
                (removed.clone(), old.clone()),
            ],
        );
        assert_eq!(current[&refreshed], new);
        assert_eq!(current[&failed], None);
        assert_eq!(current[&untouched], old);
        assert!(!current.contains_key(&removed));
    }

    #[test]
    fn subscription_name_falls_back_to_opaque_id_when_cleared() {
        let id = "0123456789abcdef0123456789abcdef".parse().unwrap();
        let mut metadata = super::SubscriptionMetadata {
            name: Some("Home".into()),
            interval: None,
            user_info: None,
            automatic_refresh_due_at: None,
        };
        assert_eq!(
            super::subscription_display_name(super::Locale::En, id, Some(&metadata)),
            "Home"
        );
        metadata.name = None;
        assert_eq!(
            super::subscription_display_name(super::Locale::En, id, Some(&metadata)),
            "Subscription 01234567"
        );
        assert_eq!(
            super::subscription_display_name(super::Locale::ZhCn, id, None),
            "订阅 01234567"
        );
    }

    #[test]
    fn overview_missing_profile_is_truthful_across_engine_states() {
        use super::{
            Message, overview_current_profile, overview_missing_listener_message,
            overview_missing_profile_message,
        };
        for (phase, running, expected) in [
            ("Starting", false, Message::OverviewAwaitingProfile),
            ("Running", true, Message::OverviewUnconfirmedProfile),
            ("Stopped", false, Message::OverviewNoRunningProfile),
            ("Stopping", false, Message::Stopping),
            ("Needs attention", false, Message::OverviewUnknownProfile),
        ] {
            assert_eq!(overview_current_profile(running, false, None), None);
            assert_eq!(overview_missing_profile_message(phase, running), expected);
        }
        assert_eq!(
            overview_missing_listener_message("Stopping"),
            Message::Stopping
        );
        assert_eq!(
            overview_missing_listener_message("Needs attention"),
            Message::OverviewUnknownListener
        );
        assert_eq!(
            overview_missing_listener_message("Stopped"),
            Message::OverviewNoListener
        );
    }

    #[test]
    fn home_proxy_settings_are_not_offered_for_an_unsupported_session() {
        use super::{Message, overview_proxy_action};

        assert_eq!(
            overview_proxy_action(Message::SystemProxyUnavailable, None),
            None
        );
        assert_eq!(
            overview_proxy_action(
                Message::SystemProxyUnavailable,
                Some(Message::OverviewProxyError)
            ),
            Some(Message::OverviewProxyReviewError),
        );
    }

    #[cfg(any(target_os = "linux", windows))]
    #[test]
    fn overview_proxy_status_preserves_ownership_and_errors() {
        use super::{Message, overview_proxy_action, overview_proxy_status};
        use meow_paw::app::{EngineStatus, ProxyState, Snapshot};
        use meow_paw::system_proxy::ProxyError;
        use std::num::NonZeroU16;
        for (state, expected) in [
            (ProxyState::Checking, Message::OverviewProxyChecking),
            (ProxyState::Unavailable, Message::SystemProxyUnavailable),
            (ProxyState::Off, Message::OverviewProxyOff),
            (
                ProxyState::On(NonZeroU16::new(7890).unwrap()),
                Message::OverviewProxyOwned,
            ),
            (ProxyState::Recovery, Message::OverviewProxyRecovery),
            (ProxyState::Blocked, Message::OverviewProxyUnknown),
        ] {
            assert_eq!(overview_proxy_status(state, None), (expected, None));
            assert_eq!(
                overview_proxy_status(state, Some("Actual failure")),
                (expected, Some(Message::OverviewProxyError))
            );
        }

        let mut unsupported = Snapshot::default();
        unsupported.system_proxy = ProxyState::Unavailable;
        unsupported.system_proxy_error = Some(ProxyError::Unsupported.to_string());
        let mut failure = Snapshot::default();
        failure.system_proxy = ProxyState::Unavailable;
        failure.system_proxy_error = Some("Actual failure".into());
        let mut stopping = Snapshot::default();
        stopping.engine = EngineStatus::Stopping;
        stopping.system_proxy = ProxyState::Recovery;
        stopping.profile = Some("active.yaml".into());
        let mut stopping_owned = stopping.clone();
        stopping_owned.system_proxy = ProxyState::On(NonZeroU16::new(7890).unwrap());
        let fixtures = [
            (unsupported, (Message::SystemProxyUnavailable, None), None),
            (
                failure,
                (
                    Message::SystemProxyUnavailable,
                    Some(Message::OverviewProxyError),
                ),
                Some(Message::OverviewProxyReviewError),
            ),
            (
                stopping,
                (Message::OverviewProxyRecovery, None),
                Some(Message::OverviewProxyReviewRecovery),
            ),
            (
                stopping_owned,
                (Message::OverviewProxyOwned, None),
                Some(Message::Settings),
            ),
        ];
        for (fixture, expected, action) in fixtures {
            let status =
                overview_proxy_status(fixture.system_proxy, fixture.system_proxy_error.as_deref());
            assert_eq!(status, expected);
            assert_eq!(overview_proxy_action(status.0, status.1), action);
            if matches!(fixture.engine, EngineStatus::Stopping) {
                assert_eq!(
                    super::overview_current_profile(false, false, fixture.profile.as_deref()),
                    None
                );
                assert_eq!(
                    super::overview_missing_profile_message("Stopping", false),
                    Message::Stopping
                );
                assert_eq!(
                    super::overview_missing_listener_message("Stopping"),
                    Message::Stopping
                );
            }
        }
    }

    #[test]
    fn overview_current_profile_requires_a_confirmed_running_identity() {
        use super::overview_current_profile;
        use std::path::Path;
        let active = Some(Path::new("active"));
        assert_eq!(overview_current_profile(true, false, active), active);
        assert_eq!(overview_current_profile(false, false, active), None);
        assert_eq!(overview_current_profile(true, true, active), None);
        assert_eq!(overview_current_profile(true, false, None), None);
    }

    #[test]
    fn profile_running_badge_tracks_confirmed_identity_during_live_apply() {
        use super::overview_current_profile;
        use std::path::Path;

        let previous = Path::new("previous");
        let candidate = Path::new("candidate");

        // Selecting a candidate does not change the confirmed running profile.
        assert_eq!(
            overview_current_profile(true, false, Some(previous)),
            Some(previous)
        );
        assert_ne!(
            overview_current_profile(true, false, Some(previous)),
            Some(candidate)
        );
        // An apply may already have changed Meow before its result is known.
        assert_eq!(overview_current_profile(true, true, Some(previous)), None);
        assert_eq!(
            overview_current_profile(true, false, Some(candidate)),
            Some(candidate)
        );
        // A rejected apply retains the previous identity; an unconfirmed one does not.
        assert_eq!(
            overview_current_profile(true, false, Some(previous)),
            Some(previous)
        );
        assert_eq!(overview_current_profile(true, false, None), None);
    }

    #[test]
    fn overview_next_profile_is_hidden_only_for_the_exact_confirmed_path() {
        use super::{overview_current_profile, overview_show_next_profile};
        use std::path::Path;

        let current = Path::new("/profiles/home.yaml");
        assert!(!overview_show_next_profile(Some(current), Some(current)));
        assert!(overview_show_next_profile(
            Some(current),
            Some(Path::new("/other/home.yaml"))
        ));
        assert!(overview_show_next_profile(
            Some(current),
            Some(Path::new("/profiles/./home.yaml"))
        ));
        assert!(overview_show_next_profile(Some(current), None));
        assert!(overview_show_next_profile(None, Some(current)));
        assert!(overview_show_next_profile(
            overview_current_profile(true, true, Some(current)),
            Some(current)
        ));
    }

    #[test]
    fn overview_refresh_requires_the_confirmed_profile_to_be_a_known_subscription() {
        use super::{overview_current_profile, overview_refresh_path};
        use std::path::{Path, PathBuf};
        let active = Path::new("active");
        let next = PathBuf::from("next");
        let known = vec![next];
        assert_eq!(overview_refresh_path(Some(active), &known), None);
        assert_eq!(overview_refresh_path(None, &known), None);
        assert_eq!(
            overview_refresh_path(Some(Path::new("next")), &known),
            Some(Path::new("next"))
        );
        assert_eq!(
            overview_refresh_path(
                overview_current_profile(true, true, Some(Path::new("next"))),
                &known
            ),
            None
        );
    }

    #[test]
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn overview_routes_report_mode_and_group_selections_without_guessing() {
        use super::home_routes::{Selection, overview_route_summary};
        use meow_paw::engine::controller::{Inventory, Proxy, RoutingMode};
        use meow_paw::i18n::Message;
        let mut inventory = Inventory::default();
        inventory.groups.insert(
            "GLOBAL".into(),
            Proxy {
                now: Some("chosen".into()),
                ..Proxy::default()
            },
        );
        inventory.groups.insert(
            "work".into(),
            Proxy {
                now: Some("node".into()),
                ..Proxy::default()
            },
        );
        inventory.groups.insert(
            "hidden".into(),
            Proxy {
                now: Some("secret".into()),
                hidden: true,
                ..Proxy::default()
            },
        );
        assert_eq!(
            overview_route_summary(None, Some(&inventory)),
            (Message::OverviewRouteUnavailable, vec![], 0)
        );
        assert_eq!(
            overview_route_summary(Some(RoutingMode::Direct), Some(&inventory)),
            (Message::OverviewDirectRoute, vec![], 0)
        );
        assert_eq!(
            overview_route_summary(Some(RoutingMode::Global), Some(&inventory)),
            (
                Message::OverviewGlobalSelection,
                vec![Selection::new("GLOBAL", "chosen")],
                0
            )
        );
        assert_eq!(
            overview_route_summary(Some(RoutingMode::Rule), Some(&inventory)),
            (
                Message::OverviewRouteSelections,
                vec![Selection::new("work", "node")],
                0
            )
        );
        assert_eq!(
            overview_route_summary(Some(RoutingMode::Rule), None),
            (Message::OverviewRouteUnavailable, vec![], 0)
        );
    }

    #[test]
    #[cfg(any(target_os = "linux", windows))]
    fn overview_rule_preview_is_bounded_sorted_and_counts_only_available_groups() {
        use super::home_routes::{Selection, overview_route_summary};
        use meow_paw::engine::controller::{Inventory, Proxy, RoutingMode};
        use meow_paw::i18n::Message;

        let mut inventory = Inventory::default();
        for index in (0..30).rev() {
            inventory.groups.insert(
                format!("group-{index:02}"),
                Proxy {
                    now: Some(format!("node-{index:02}")),
                    ..Proxy::default()
                },
            );
        }
        inventory.groups.insert(
            "00-hidden".into(),
            Proxy {
                now: Some("secret".into()),
                hidden: true,
                ..Proxy::default()
            },
        );
        inventory
            .groups
            .insert("01-missing".into(), Proxy::default());
        inventory.groups.insert(
            "02-empty".into(),
            Proxy {
                now: Some("  ".into()),
                ..Proxy::default()
            },
        );
        assert_eq!(
            overview_route_summary(Some(RoutingMode::Rule), Some(&inventory)),
            (
                Message::OverviewRouteSelections,
                vec![
                    Selection::new("group-00", "node-00"),
                    Selection::new("group-01", "node-01"),
                    Selection::new("group-02", "node-02")
                ],
                27,
            )
        );
        inventory
            .groups
            .retain(|name, _| name == "group-00" || name == "group-01");
        assert_eq!(
            overview_route_summary(Some(RoutingMode::Rule), Some(&inventory)),
            (
                Message::OverviewRouteSelections,
                vec![
                    Selection::new("group-00", "node-00"),
                    Selection::new("group-01", "node-01")
                ],
                0,
            )
        );
        inventory.groups.clear();
        assert_eq!(
            overview_route_summary(Some(RoutingMode::Rule), Some(&inventory)),
            (Message::OverviewRouteUnavailable, vec![], 0)
        );
    }

    #[test]
    #[cfg(any(target_os = "linux", windows))]
    fn overview_global_reports_only_visible_global_selection() {
        use super::home_routes::{Selection, overview_route_summary};
        use meow_paw::engine::controller::{Inventory, Proxy, RoutingMode};
        use meow_paw::i18n::Message;

        let mut inventory = Inventory::default();
        inventory.groups.insert(
            "GLOBAL".into(),
            Proxy {
                now: Some("work".into()),
                ..Proxy::default()
            },
        );
        inventory.groups.insert(
            "work".into(),
            Proxy {
                now: Some("node".into()),
                ..Proxy::default()
            },
        );
        assert_eq!(
            overview_route_summary(Some(RoutingMode::Global), Some(&inventory)),
            (
                Message::OverviewGlobalSelection,
                vec![Selection::new("GLOBAL", "work")],
                0
            )
        );
        inventory.groups.get_mut("GLOBAL").unwrap().hidden = true;
        assert_eq!(
            overview_route_summary(Some(RoutingMode::Global), Some(&inventory)),
            (Message::OverviewRouteUnavailable, vec![], 0)
        );
        inventory.groups.remove("work");
        assert_eq!(
            overview_route_summary(Some(RoutingMode::Rule), Some(&inventory)),
            (Message::OverviewRouteUnavailable, vec![], 0)
        );
    }

    #[test]
    fn import_results_respect_edits_and_cancel() {
        use super::{ImportEditorEffect, Message, import_editor_effect};

        // Exercise the same result decision used by the editor, with synthetic input.
        let submitted = "https://example.invalid/feed?token=synthetic";
        let newer = "https://example.invalid/other?token=new";
        let failure = Message::SubscriptionDownloadFailed;
        let mut input = submitted.to_owned();
        let mut notice = None;
        let start = 10;
        if let ImportEditorEffect::Failure(message) =
            import_editor_effect(start, start, true, Some(failure))
        {
            notice = Some(message);
        }
        assert_eq!(input, submitted);
        assert_eq!(notice, Some(failure));

        if import_editor_effect(start, start, true, None) == ImportEditorEffect::Clear {
            input.clear();
        }
        assert!(input.is_empty());

        input = newer.to_owned();
        // Editing, including changing back to the submitted value, invalidates the result.
        for result in [None, Some(failure)] {
            assert_eq!(
                import_editor_effect(start, 12, true, result),
                ImportEditorEffect::Unchanged,
            );
            assert_eq!(
                import_editor_effect(start, 11, false, result),
                ImportEditorEffect::Unchanged,
            );
            // Cancel followed by reopening is also a different entry.
            assert_eq!(
                import_editor_effect(start, 11, true, result),
                ImportEditorEffect::Unchanged,
            );
        }
        assert_eq!(input, newer);
    }

    #[test]
    fn subscription_download_feedback_is_localized_and_does_not_expose_input() {
        use super::{Locale, Message, subscription_download_feedback};
        use meow_paw::{profile::ProfileError, subscription::DownloadError};

        let secret = "https://example.invalid/profile?token=synthetic-secret";
        let message = subscription_download_feedback(DownloadError::InvalidProfile(
            ProfileError::UnsupportedField(secret.to_owned()),
        ));
        assert_eq!(message, Message::SubscriptionInvalidProfile);
        for locale in [Locale::En, Locale::ZhCn] {
            assert!(!locale.message(message).contains(secret));
        }
        for (error, expected) in [
            (DownloadError::Request, Message::SubscriptionDownloadFailed),
            (DownloadError::TooLarge, Message::SubscriptionTooLarge),
            (DownloadError::InvalidText, Message::SubscriptionInvalidText),
            (DownloadError::NoProxies, Message::SubscriptionNoProxies),
            (DownloadError::InvalidUrl, Message::InvalidSubscriptionUrl),
        ] {
            assert_eq!(subscription_download_feedback(error), expected);
        }
    }

    #[test]
    fn subscription_write_feedback_is_retryable_and_provider_safe() {
        use super::{Locale, Message, subscription_write_feedback};
        use std::io::{Error, ErrorKind};

        let secret = "https://example.invalid/feed?token=synthetic-secret";
        for fallback in [
            Message::SubscriptionSaveFailed,
            Message::SubscriptionNameSaveFailed,
            Message::SubscriptionRefreshSaveFailed,
        ] {
            let message =
                subscription_write_feedback(Error::new(ErrorKind::WouldBlock, secret), fallback);
            assert_eq!(message, Message::SubscriptionWriteConflict);
            for locale in [Locale::En, Locale::ZhCn] {
                assert!(!locale.message(message).contains(secret));
            }
            assert_eq!(
                subscription_write_feedback(Error::other(secret), fallback),
                fallback
            );
        }
    }

    #[test]
    fn subscription_url_preflight_matches_downloader_policy() {
        use super::valid_subscription_url;
        for url in [
            "",
            "http://example.invalid/?token=secret",
            "https://user:secret@example.invalid/",
            "https://example.invalid/#secret",
            "not a url",
        ] {
            assert!(!valid_subscription_url(url));
        }
        assert!(valid_subscription_url(
            " https://example.invalid/feed?token=secret "
        ));
    }

    #[test]
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn telemetry_empty_copy_and_reload_follow_the_owned_session() {
        use super::{Message, entered_telemetry_session, rule_empty_copy, telemetry_status_copy};
        use meow_paw::app::{EngineStatus, Snapshot};

        let stopped = Snapshot::default();
        let mut snapshot = Snapshot::default();
        snapshot.engine = EngineStatus::Starting;
        assert_eq!(
            telemetry_status_copy(&snapshot).unwrap().0,
            Message::OverviewStarting
        );
        assert!(!entered_telemetry_session(&stopped, &snapshot));
        snapshot.engine = EngineStatus::Running { mixed_port: 17890 };
        assert_eq!(telemetry_status_copy(&snapshot), None);
        assert!(entered_telemetry_session(&stopped, &snapshot));
        assert!(!entered_telemetry_session(&snapshot, &snapshot));
        let mut applying = snapshot.clone();
        applying.applying_profile = Some("changed.yaml".into());
        assert_eq!(
            telemetry_status_copy(&applying).unwrap().0,
            Message::Applying
        );
        assert!(!entered_telemetry_session(&snapshot, &applying));
        assert!(entered_telemetry_session(&applying, &snapshot));
        assert_eq!(rule_empty_copy(0).0, Message::EmptyRuleSnapshot);
        assert_eq!(rule_empty_copy(2).0, Message::NoMatchingRules);
    }

    #[test]
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn telemetry_requires_an_owned_running_engine_with_no_pending_apply() {
        use super::active_telemetry;
        use meow_paw::app::{EngineStatus, Snapshot};

        let mut snapshot = Snapshot::default();
        assert!(!active_telemetry(&snapshot));
        snapshot.engine = EngineStatus::Running { mixed_port: 17890 };
        assert!(active_telemetry(&snapshot));
        snapshot.applying_profile = Some("new-profile.yaml".into());
        assert!(!active_telemetry(&snapshot));
        snapshot.applying_profile = None;
        snapshot.engine = EngineStatus::Stopping;
        assert!(!active_telemetry(&snapshot));
    }

    #[test]
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn traffic_chart_keeps_unknown_and_zero_samples_distinct() {
        use super::traffic_bars;
        use meow_paw::app::TrafficRate;

        assert_eq!(traffic_bars(&[], 28.), None);
        assert_eq!(traffic_bars(&[None, None], 28.), None);
        assert_eq!(
            traffic_bars(&[None, Some(TrafficRate { up: 0, down: 0 })], 28.),
            Some((0, vec![None, Some((0., 0.))]))
        );
        assert_eq!(
            traffic_bars(
                &[
                    Some(TrafficRate { up: 5, down: 10 }),
                    None,
                    Some(TrafficRate { up: 0, down: 1 })
                ],
                60.,
            ),
            Some((10, vec![Some((30., 60.)), None, Some((0., 6.))]))
        );
    }

    #[test]
    #[cfg(any(target_os = "linux", windows))]
    fn connection_empty_state_distinguishes_no_traffic_from_no_matches() {
        use super::{Message, connection_empty_messages};
        assert_eq!(
            connection_empty_messages(false, 0),
            (
                Message::NoActiveConnections,
                Message::ListenerConnectionsDetail
            )
        );
        assert_eq!(
            connection_empty_messages(true, 0),
            (
                Message::NoClosedConnections,
                Message::NoClosedConnectionsDetail
            )
        );
        assert_eq!(
            connection_empty_messages(true, 3),
            (
                Message::NoMatchingConnections,
                Message::ConnectionFilterDetail
            )
        );
        assert_eq!(
            connection_empty_messages(false, 3),
            (
                Message::NoMatchingConnections,
                Message::ConnectionFilterDetail
            )
        );
    }

    #[test]
    #[cfg(any(target_os = "linux", windows))]
    fn connection_filter_matches_destination_route_rule_and_transport_for_any_pane() {
        use super::page_search::Pattern;
        use super::{
            ConnectionOrder, ConnectionProtocol, matches_connection, matching_connections,
        };
        use meow_paw::engine::controller::{Connection, Metadata};
        use serde_json::json;

        let rows = [
            Connection {
                metadata: Metadata {
                    host: "Example.Test".into(),
                    destination_ip: "192.0.2.1".into(),
                    destination_port: json!(443),
                    network: Some("TCP".into()),
                    ..Default::default()
                },
                chains: vec!["Proxy".into(), "出口".into()],
                rule: "Domain-Suffix".into(),
                ..Default::default()
            },
            Connection {
                metadata: Metadata {
                    destination_ip: "2001:db8::1".into(),
                    destination_port: json!(80),
                    network: Some("UDP".into()),
                    ..Default::default()
                },
                ..Default::default()
            },
        ];
        let search = |query| {
            matching_connections(
                rows.iter(),
                &Pattern::plain(query),
                ConnectionOrder::Original,
                ConnectionProtocol::All,
            )
        };
        for query in ["example.test:443", "proxy / 出口", "domain-suffix", "tcp"] {
            let results = search(query);
            assert_eq!(results.len(), 1);
            assert_eq!(results[0].index, 0);
            assert!(matches_connection(&rows[0], &Pattern::plain(query)));
        }
        for query in ["[2001:db8::1]:80", "udp"] {
            assert_eq!(search(query)[0].index, 1);
            assert!(matches_connection(&rows[1], &Pattern::plain(query)));
        }
        assert!(search("192.0.2.1").is_empty());
        assert!(search("missing").is_empty());
        assert_eq!(search("").len(), 2);
        let mut invalid = rows[1].clone();
        invalid.metadata.network = Some("UDP\nsecret".into());
        assert!(!matches_connection(&invalid, &Pattern::plain("udp")));
        invalid.metadata.network = None;
        assert!(!matches_connection(&invalid, &Pattern::plain("unknown")));
    }

    #[test]
    #[cfg(any(target_os = "linux", windows))]
    fn connection_details_keep_unknown_and_zero_distinct() {
        use super::{connection_total, connection_transport};
        use meow_paw::i18n::Locale;
        assert_eq!(connection_total(Some(0), Locale::En), "0 B");
        assert_eq!(connection_total(None, Locale::En), "Unknown");
        assert_eq!(connection_total(None, Locale::ZhCn), "未知");
        assert_eq!(connection_transport(Some("tcp"), "Unknown"), "tcp");
        assert_eq!(
            connection_transport(Some("tcp\nsecret"), "Unknown"),
            "Unknown"
        );
        assert_eq!(connection_transport(None, "Unknown"), "Unknown");
    }

    #[test]
    #[cfg(any(target_os = "linux", windows))]
    fn active_detail_tracks_only_an_unambiguous_unchanged_identity() {
        use super::{ConnectionDetailSelection, detail_row_index};
        use meow_paw::{app::Snapshot, engine::controller::Connection};
        use std::sync::Arc;
        let first = Connection {
            id: "one".into(),
            upload: Some(0),
            ..Default::default()
        };
        let sample = Arc::new(vec![first.clone()]);
        let selected = ConnectionDetailSelection::Active {
            sample: sample.clone(),
            index: 0,
        };
        let mut snapshot = Snapshot::default();
        snapshot.connections = Some(sample);
        assert_eq!(detail_row_index(&selected, &snapshot, false), Some(0));
        let mut updated = first.clone();
        updated.upload = Some(10);
        snapshot.connections = Some(Arc::new(vec![updated.clone()]));
        assert_eq!(detail_row_index(&selected, &snapshot, false), Some(0));
        snapshot.connections = Some(Arc::new(vec![updated.clone(), updated.clone()]));
        assert_eq!(detail_row_index(&selected, &snapshot, false), None);
        updated.metadata.host = "different".into();
        snapshot.connections = Some(Arc::new(vec![updated]));
        assert_eq!(detail_row_index(&selected, &snapshot, false), None);
        snapshot.connections = Some(Arc::new(vec![]));
        assert_eq!(detail_row_index(&selected, &snapshot, false), None);
        assert_eq!(detail_row_index(&selected, &snapshot, true), None);
    }

    #[test]
    #[cfg(any(target_os = "linux", windows))]
    fn connection_destinations_keep_ports_and_disambiguate_ipv6() {
        use super::destination_label;
        use serde_json::json;
        assert_eq!(
            destination_label("test.local", &json!("443")),
            "test.local:443"
        );
        assert_eq!(destination_label("::1", &json!(80)), "[::1]:80");
        assert_eq!(destination_label("127.0.0.1", &json!(null)), "127.0.0.1");
        assert_eq!(destination_label("", &json!(123)), "—");
    }
    #[test]
    #[cfg(any(target_os = "linux", windows))]
    fn route_names_support_non_ascii_and_case_insensitive_filters() {
        use super::route_matches;
        assert!(route_matches("南京 A-01", "南京"));
        assert!(route_matches("Oberland DIRECT", "direct"));
        assert!(route_matches("ÉTÉ", "été"));
        assert!(route_matches("名称", ""));
        assert!(!route_matches("上海", "南京"));
    }

    #[test]
    #[cfg(any(target_os = "linux", windows))]
    fn route_rich_filter_supports_delay_protocol_and_name_predicates() {
        use super::{RouteDetails, route_matches_rich};
        let vmess = Some(RouteDetails {
            kind: "VMess",
            udp: true,
            tfo: false,
            xudp: false,
            mptcp: false,
            smux: false,
            current: None,
        });
        assert!(route_matches_rich(
            "香港 01",
            "delay<200 type=vmess 香港",
            Some(120),
            false,
            vmess
        ));
        assert!(!route_matches_rich(
            "香港 01",
            "delay<100",
            Some(120),
            false,
            vmess
        ));
        assert!(route_matches_rich(
            "香港 01",
            "delay=timeout",
            None,
            true,
            vmess
        ));
        assert!(!route_matches_rich(
            "香港 01",
            "delay=timeout",
            None,
            false,
            vmess
        ));
        assert!(route_matches_rich(
            "香港 01",
            "delay=untested proto=vmess",
            None,
            false,
            vmess
        ));
        assert!(!route_matches_rich(
            "香港 01",
            "type=trojan",
            Some(50),
            false,
            vmess
        ));
    }

    #[test]
    #[cfg(any(target_os = "linux", windows))]
    fn duplicate_candidates_keep_first_index_and_exact_identity() {
        use super::unique_route_members;

        let names = ["DIRECT", "南京", "DIRECT", "direct", "南京", "Reading"].map(str::to_owned);
        assert_eq!(
            unique_route_members(&names),
            [(0, "DIRECT"), (1, "南京"), (3, "direct"), (5, "Reading")]
        );
        assert!(unique_route_members(&[]).is_empty());
    }

    #[test]
    #[cfg(any(target_os = "linux", windows))]
    fn proxy_order_keeps_stable_route_ids_and_does_not_guess_duplicate_delays() {
        use super::{
            ProxyOrder, sort_route_members, unambiguous_route_delays, unique_route_members,
        };
        use meow_paw::engine::controller::{Inventory, Node, Origin, Proxy};
        let proxy = |samples: &[u16]| -> Proxy {
            let history: Vec<_> = samples
                .iter()
                .map(|ms| serde_json::json!({"delay":ms}))
                .collect();
            serde_json::from_value(serde_json::json!({"history": history})).unwrap()
        };
        let nodes = [
            ("Zulu", Origin::Local, proxy(&[5, 20])),
            ("alpha", Origin::Provider("feed".into()), proxy(&[10])),
            ("Bravo", Origin::Local, proxy(&[1, 0])),
            ("zulu", Origin::Local, proxy(&[20])),
            ("Ambiguous", Origin::Local, proxy(&[1])),
            ("Ambiguous", Origin::Provider("feed".into()), proxy(&[2])),
        ];
        let inventory = Inventory {
            nodes: nodes
                .into_iter()
                .map(|(name, origin, proxy)| Node {
                    name: name.into(),
                    origin,
                    proxy,
                })
                .collect(),
            ..Default::default()
        };
        let delays = unambiguous_route_delays(&inventory);
        assert_eq!(delays["Zulu"], Some(20));
        assert_eq!(delays["Bravo"], None);
        assert_eq!(delays["Ambiguous"], None);
        let names = ["Zulu", "Bravo", "alpha", "zulu", "Ambiguous", "Unknown"].map(str::to_owned);
        let order = |mode| {
            let mut visible = unique_route_members(&names);
            sort_route_members(&mut visible, mode, &delays);
            visible
        };
        let default = ProxyOrder::default();
        assert_eq!(
            order(default),
            [
                (0, "Zulu"),
                (1, "Bravo"),
                (2, "alpha"),
                (3, "zulu"),
                (4, "Ambiguous"),
                (5, "Unknown")
            ]
        );
        assert_eq!(
            order(default.next()),
            [
                (2, "alpha"),
                (0, "Zulu"),
                (3, "zulu"),
                (1, "Bravo"),
                (4, "Ambiguous"),
                (5, "Unknown")
            ]
        );
        assert_eq!(
            order(default.next().next()),
            [
                (2, "alpha"),
                (4, "Ambiguous"),
                (1, "Bravo"),
                (5, "Unknown"),
                (0, "Zulu"),
                (3, "zulu")
            ]
        );
        assert_eq!(default.next().next().next(), default);
    }

    #[test]
    #[cfg(any(target_os = "linux", windows))]
    fn proxy_order_uses_only_current_comparable_direct_nodes() {
        use super::{
            ProxyOrder, route_delays, sort_route_members, unambiguous_route_delays,
            unique_route_members,
        };
        use meow_paw::app::{GroupProbeResults, ProxyProbeStatus, ProxyProbeTarget};
        use meow_paw::engine::controller::{Inventory, Node, Origin, Proxy};
        let proxy: Proxy =
            serde_json::from_value(serde_json::json!({"history": [{"delay": 1}]})).unwrap();
        let nodes = [
            ("A", Origin::Local),
            ("B", Origin::Provider("feed".into())),
            ("Tie", Origin::Local),
            ("Changed", Origin::Local),
            ("Ambiguous", Origin::Local),
            ("Ambiguous", Origin::Provider("feed".into())),
        ];
        let inventory = Inventory {
            nodes: nodes
                .into_iter()
                .map(|(name, origin)| Node {
                    name: name.into(),
                    origin,
                    proxy: proxy.clone(),
                })
                .collect(),
            groups: [("Nested".into(), proxy)].into(),
            ..Default::default()
        };
        let targets: Vec<_> = [
            ("A", Origin::Local, 100),
            ("B", Origin::Provider("feed".into()), 10),
            ("Tie", Origin::Local, 10),
            ("Changed", Origin::Provider("feed".into()), 1),
            ("Ambiguous", Origin::Local, 1),
            ("Nested", Origin::Local, 1),
        ]
        .into_iter()
        .map(|(name, origin, ms)| {
            (
                ProxyProbeTarget {
                    name: name.into(),
                    origin,
                },
                ms,
            )
        })
        .collect();
        let mut results = GroupProbeResults::new(
            7,
            1,
            url::Url::parse("https://example.com/").unwrap(),
            targets.iter().map(|(target, _)| target.clone()).collect(),
        )
        .unwrap();
        for (index, (target, ms)) in targets.iter().enumerate() {
            assert!(results.begin(index));
            assert!(results.finish(7, 1, index, target, ProxyProbeStatus::Measured(*ms)));
        }
        let names =
            ["A", "Unknown", "B", "Tie", "Changed", "Ambiguous", "Nested"].map(str::to_owned);
        let history_delays = unambiguous_route_delays(&inventory);
        let sorted = |order, comparison| {
            let mut members = unique_route_members(&names);
            let delays = route_delays(order, &history_delays, &inventory, comparison);
            sort_route_members(&mut members, order, &delays);
            members
                .into_iter()
                .map(|(_, name)| name)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            sorted(ProxyOrder::Delay, Some(&results)),
            ["B", "Tie", "A", "Unknown", "Changed", "Ambiguous", "Nested"]
        );
        assert_eq!(
            sorted(ProxyOrder::Delay, None),
            ["A", "B", "Tie", "Changed", "Nested", "Unknown", "Ambiguous"]
        );
        assert_eq!(
            sorted(ProxyOrder::Configured, Some(&results)),
            ["A", "Unknown", "B", "Tie", "Changed", "Ambiguous", "Nested"]
        );
        assert_eq!(
            sorted(ProxyOrder::Name, Some(&results)),
            ["A", "Ambiguous", "B", "Changed", "Nested", "Tie", "Unknown"]
        );
    }

    #[test]
    #[cfg(any(target_os = "linux", windows))]
    fn measured_proxy_feedback_uses_proxy_list_latency_bands() {
        for palette in [super::LIGHT, super::DARK] {
            for (ms, color) in [
                (None, palette.muted),
                (Some(0), palette.muted),
                (Some(1), palette.good),
                (Some(249), palette.good),
                (Some(250), palette.accent),
                (Some(399), palette.accent),
                (Some(400), palette.warn),
            ] {
                assert_eq!(super::proxy_feedback_color(palette, ms), color, "{ms:?}");
            }
        }
    }

    #[test]
    #[cfg(any(target_os = "linux", windows))]
    fn latency_cards_and_order_share_the_selected_delay_source() {
        use super::{
            ProxyOrder, route_delay, route_delays, sort_route_members, unambiguous_route_delays,
            unique_route_members,
        };
        use meow_paw::app::{GroupProbeResults, ProxyProbeStatus, ProxyProbeTarget};
        use meow_paw::engine::controller::{Inventory, Node, Origin};

        let nodes = [("A", 5), ("B", 90), ("C", 30)];
        let inventory = Inventory {
            nodes: nodes
                .into_iter()
                .map(|(name, delay)| Node {
                    name: name.into(),
                    origin: Origin::Local,
                    proxy: serde_json::from_value(serde_json::json!({
                        "history": [{"delay": delay}]
                    }))
                    .unwrap(),
                })
                .collect(),
            ..Default::default()
        };
        let targets: Vec<_> = ["A", "B", "C"]
            .into_iter()
            .map(|name| ProxyProbeTarget {
                name: name.into(),
                origin: Origin::Local,
            })
            .collect();
        let mut comparison = GroupProbeResults::new(
            7,
            1,
            url::Url::parse("https://example.com/").unwrap(),
            targets.clone(),
        )
        .unwrap();
        for (index, status) in [
            ProxyProbeStatus::Measured(70),
            ProxyProbeStatus::Measured(10),
            ProxyProbeStatus::Unavailable,
        ]
        .into_iter()
        .enumerate()
        {
            assert!(comparison.begin(index));
            assert!(comparison.finish(7, 1, index, &targets[index], status));
        }

        let history = unambiguous_route_delays(&inventory);
        let names = ["A", "B", "C"].map(str::to_owned);
        let check = |order, comparison, expected| {
            let delays = route_delays(order, &history, &inventory, comparison);
            let mut members = unique_route_members(&names);
            sort_route_members(&mut members, order, &delays);
            let cards: Vec<_> = members
                .iter()
                .map(|(_, name)| (*name, route_delay(&delays, name)))
                .collect();
            assert_eq!(cards, expected);
        };
        check(
            ProxyOrder::Delay,
            Some(&comparison),
            vec![("B", Some(10)), ("A", Some(70)), ("C", None)],
        );
        check(
            ProxyOrder::Delay,
            None,
            vec![("A", Some(5)), ("C", Some(30)), ("B", Some(90))],
        );
        check(
            ProxyOrder::Configured,
            Some(&comparison),
            vec![("A", Some(5)), ("B", Some(90)), ("C", Some(30))],
        );
        check(
            ProxyOrder::Name,
            Some(&comparison),
            vec![("A", Some(5)), ("B", Some(90)), ("C", Some(30))],
        );
    }

    #[test]
    #[cfg(any(target_os = "linux", windows))]
    fn route_grid_adapts_at_desktop_breakpoints() {
        for (width, columns) in [
            (599., 1),
            (600., 2),
            (1024., 2),
            (1025., 3),
            (1450., 3),
            (1451., 4),
            (1920., 4),
            (1921., 5),
        ] {
            assert_eq!(super::route_columns(super::px(width)), columns);
        }
    }

    #[test]
    #[cfg(any(target_os = "linux", windows))]
    fn route_details_require_a_unique_known_controller_entry() {
        use meow_paw::engine::controller::{Inventory, Node, Origin, Proxy};
        let proxy = |kind: &str| Proxy {
            kind: kind.into(),
            ..Proxy::default()
        };
        let node = |name: &str, kind: &str| Node {
            name: name.into(),
            origin: Origin::Local,
            proxy: proxy(kind),
        };
        let inventory = Inventory {
            groups: [
                ("Group".into(), proxy("Selector")),
                ("Collision".into(), proxy("Selector")),
            ]
            .into(),
            nodes: vec![
                node("Tokyo", "Socks5"),
                node("Collision", "Socks5"),
                node("Duplicate", "Direct"),
                node("Duplicate", "Direct"),
                node("Bad", "TCP\ninvalid"),
                node("Empty", "   "),
            ],
            ..Inventory::default()
        };
        let kinds = super::unambiguous_route_details(&inventory);
        assert_eq!(kinds["Tokyo"].unwrap().kind, "Socks5");
        assert!(!kinds["Tokyo"].unwrap().udp);
        assert_eq!(kinds["Group"].unwrap().kind, "Selector");

        let direct: Proxy = serde_json::from_str(r#"{"type":"Direct","udp":true}"#).unwrap();
        let explicit_no: Proxy = serde_json::from_str(r#"{"type":"Socks5","udp":false}"#).unwrap();
        let inventory = Inventory {
            nodes: vec![
                Node {
                    name: "DIRECT".into(),
                    origin: Origin::Local,
                    proxy: direct,
                },
                Node {
                    name: "No UDP".into(),
                    origin: Origin::Local,
                    proxy: explicit_no,
                },
            ],
            groups: [(
                "Group".into(),
                Proxy {
                    now: Some("DIRECT".into()),
                    ..proxy("Selector")
                },
            )]
            .into(),
            ..Inventory::default()
        };
        let details = super::unambiguous_route_details(&inventory);
        assert!(details["DIRECT"].unwrap().udp);
        assert!(!details["No UDP"].unwrap().udp);
        assert_eq!(details["Group"].unwrap().current, Some("DIRECT"));
        for name in ["Collision", "Duplicate", "Bad", "Empty", "Missing"] {
            assert_eq!(kinds.get(name).copied().flatten(), None, "{name}");
        }
    }

    #[test]
    #[cfg(any(target_os = "linux", windows))]
    fn proxy_groups_follow_the_current_mode() {
        use meow_paw::engine::controller::{Inventory, Proxy, RoutingMode};
        let mut inventory = Inventory::default();
        inventory.groups.insert("Default".into(), Proxy::default());
        inventory.groups.insert("Roaming".into(), Proxy::default());
        inventory.groups.insert(
            "GLOBAL".into(),
            Proxy {
                now: Some("Roaming".into()),
                ..Default::default()
            },
        );
        let names = |mode| {
            super::mode_groups(&inventory, Some(mode))
                .into_iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(RoutingMode::Rule), ["Default", "Roaming"]);
        assert_eq!(names(RoutingMode::Global), ["GLOBAL", "Roaming"]);
    }

    #[test]
    fn every_nav_and_workspace_icon_is_embedded() {
        use gpui_kit::AssetSource;

        let assets = crate::brand::PawAssets;
        let paths = Page::ALL.into_iter().map(Page::icon).chain([
            "icons/arrow-up-right.svg",
            "icons/arrow-down-left.svg",
            "icons/chevron-down.svg",
            "icons/chevron-right.svg",
            "icons/circle-check.svg",
            "icons/circle-x.svg",
            "icons/close.svg",
            "icons/target.svg",
            "icons/gauge.svg",
            "icons/square.svg",
            "icons/list-filter.svg",
            "icons/clock.svg",
            "icons/arrow-down-a-z.svg",
            "icons/radio-tower.svg",
            "icons/wifi-off.svg",
            "icons/eye.svg",
            "icons/eye-off.svg",
            "icons/search.svg",
            "icons/search-x.svg",
        ]);
        for path in paths {
            assert!(assets.load(path).unwrap().is_some(), "missing SVG: {path}");
        }
    }

    #[test]
    fn startup_pages_match_the_nav() {
        assert_eq!(Page::ALL.len(), 8);
        assert!(Page::from_name("Overview") == Some(Page::Overview));
        assert!(Page::from_name("route-diagnostics") == Some(Page::Unlock));
        assert!(Page::from_name("unlock") == Some(Page::Unlock));
        for expected in Page::ALL {
            assert!(Page::from_name(expected.cli_name()) == Some(expected));
        }
        assert!(Page::from_name("首页").is_none());
        assert!(Page::from_name("not-a-page").is_none());
    }
    #[test]
    #[cfg(any(target_os = "linux", windows))]
    fn log_filters_are_local_combined_and_preserve_order() {
        use super::{LogLevelFilter as Level, filter_logs};
        use meow_paw::engine::controller::LogEntry;
        let entries = vec![
            LogEntry {
                time: "12:03".into(),
                level: "INFO".into(),
                message: "Connected Alpha".into(),
            },
            LogEntry {
                time: "12:02".into(),
                level: "warning".into(),
                message: "Alpha retry".into(),
            },
            LogEntry {
                time: "12:01".into(),
                level: "error".into(),
                message: "Beta failed".into(),
            },
        ];
        let original = entries.clone();
        assert_eq!(
            filter_logs(&entries, "", Level::All),
            entries.iter().collect::<Vec<_>>()
        );
        assert_eq!(filter_logs(&entries, "  ALPHA  ", Level::All).len(), 2);
        assert_eq!(
            filter_logs(&entries, "12:02", Level::All)[0].message,
            "Alpha retry"
        );
        assert_eq!(
            filter_logs(&entries, "info", Level::All)[0].message,
            "Connected Alpha"
        );
        assert_eq!(filter_logs(&entries, "alpha", Level::Warn)[0].time, "12:02");
        assert_eq!(
            filter_logs(&entries, "", Level::Error)[0].message,
            "Beta failed"
        );
        assert!(filter_logs(&entries, "", Level::Debug).is_empty());
        assert!(filter_logs(&entries, "beta", Level::Info).is_empty());
        assert!(Level::Error.matches("ERR"));
        assert!(Level::Warn.matches("warn"));
        assert!(!Level::Info.matches("information"));
        assert!(filter_logs(&[], "", Level::All).is_empty());
        assert_eq!(entries, original);
    }

    #[test]
    #[cfg(any(target_os = "linux", windows))]
    fn log_highlights_follow_filter_matching_and_source_boundaries() {
        use super::{LogLevelFilter, filter_logs, log_match_ranges};
        use meow_paw::engine::controller::LogEntry;

        let entry = LogEntry {
            time: "12:30".into(),
            level: "INFO".into(),
            message: "Alpha α İİ ΣΟΣ".into(),
        };
        let cases = [
            ("  ALPHA  ", [None, None, Some(0..5)]),
            ("12:30 info", [Some(0..5), Some(0..4), None]),
            ("α", [None, None, Some(6..8)]),
            ("i", [None, Some(0..1), Some(9..13)]),
            ("\u{307}", [None, None, Some(9..13)]),
            ("σος", [None, None, Some(14..20)]),
            ("missing", [None, None, None]),
            ("  ", [None, None, None]),
        ];
        for (query, expected) in cases {
            let folded = query.trim().to_lowercase();
            let expected = expected.map(|range| range.into_iter().collect::<Vec<_>>());
            assert_eq!(log_match_ranges(&entry, &folded), expected, "{query:?}");
            let matches = filter_logs(std::slice::from_ref(&entry), query, LogLevelFilter::All);
            assert_eq!(
                !matches.is_empty(),
                query.trim().is_empty() || query != "missing"
            );
            for (field, ranges) in [&entry.time, &entry.level, &entry.message]
                .into_iter()
                .zip(log_match_ranges(&entry, &folded))
            {
                for range in ranges {
                    assert!(field.get(range).is_some(), "{query:?}");
                }
            }
        }
    }

    #[test]
    #[cfg(any(target_os = "linux", windows))]
    fn log_highlights_bound_fragmented_rows_without_limiting_filtering() {
        use super::{LOG_MATCH_HIGHLIGHT_LIMIT, LogLevelFilter, filter_logs, log_match_ranges};
        use meow_paw::engine::controller::LogEntry;

        let mut entry = LogEntry {
            time: "x x".into(),
            level: "x x".into(),
            message: "x ".repeat(8 * 1024),
        };
        let tail_start = entry.message.len();
        entry.message.push_str("xyz-tail");
        let ranges = log_match_ranges(&entry, "x");
        assert_eq!(
            ranges.iter().map(Vec::len).sum::<usize>(),
            LOG_MATCH_HIGHLIGHT_LIMIT
        );
        assert_eq!(ranges[0].len() + ranges[1].len(), 4);
        assert!(
            ranges[2]
                .iter()
                .all(|range| entry.message.get(range.clone()) == Some("x"))
        );
        assert!(ranges[2].iter().all(|range| range.end <= tail_start));
        let visible = filter_logs(
            std::slice::from_ref(&entry),
            "XYZ-tail",
            LogLevelFilter::All,
        );
        assert_eq!(visible.len(), 1);
        assert_eq!(&visible[0].message[tail_start..], "xyz-tail");
        assert_eq!(
            log_match_ranges(&entry, "xyz-tail")[2].as_slice(),
            std::slice::from_ref(&(tail_start..entry.message.len()))
        );
    }

    #[test]
    #[cfg(any(target_os = "linux", windows))]
    fn log_entry_layout_switches_at_the_viewport_boundary() {
        use super::stack_log_entry_metadata;
        use gpui_kit::px;

        assert!(stack_log_entry_metadata(px(899.)));
        assert!(!stack_log_entry_metadata(px(900.)));
    }

    #[test]
    #[cfg(any(target_os = "linux", windows))]
    fn log_stream_guidance_distinguishes_health_in_both_locales() {
        use meow_paw::app::LogStreamState::*;
        for locale in [super::Locale::En, super::Locale::ZhCn] {
            assert!(super::log_stream_guidance(Connected, locale).is_none());
            let connecting = super::log_stream_guidance(Connecting, locale).unwrap();
            let reconnecting = super::log_stream_guidance(Reconnecting, locale).unwrap();
            let unsupported = super::log_stream_guidance(Unsupported, locale).unwrap();
            let unavailable = super::log_stream_guidance(Unavailable, locale).unwrap();
            assert_ne!(connecting, reconnecting);
            assert_ne!(unsupported, unavailable);
        }
    }
    #[test]
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn log_review_freezes_filters_orders_and_catches_up() {
        use super::{LogLevelFilter as Level, LogOrder, LogReview};
        use meow_paw::engine::controller::LogEntry;

        let entry = |message: &str, level: &str| LogEntry {
            time: "same time".into(),
            level: level.into(),
            message: message.into(),
        };
        let mut live = vec![entry("new alpha", "info"), entry("old alpha", "warn")];
        let mut review = LogReview::default();
        assert_eq!(review.order, LogOrder::NewestFirst);
        review.toggle_pause(|| live.clone());
        live.clear();
        assert_eq!(review.entries(|| live.clone()).len(), 2);
        live = vec![entry("newest alpha", "warn"), entry("new alpha", "info")];
        let frozen = review.entries(|| panic!("paused view must not read live history"));
        assert_eq!(frozen[0].message, "new alpha");
        assert_eq!(
            review.visible(&frozen, "alpha", Level::Warn)[0].message,
            "old alpha"
        );
        review.order.toggle();
        let ordered = review.visible(&frozen, "alpha", Level::All);
        assert_eq!(
            ordered
                .iter()
                .map(|e| e.message.as_str())
                .collect::<Vec<_>>(),
            ["old alpha", "new alpha"]
        );
        assert_eq!(frozen[0].message, "new alpha");
        review.toggle_pause(|| panic!("resume must not capture"));
        assert_eq!(review.entries(|| live.clone()), live);
        assert_eq!(
            review.visible(&live, "alpha", Level::All)[0].message,
            "new alpha"
        );
        review.order.toggle();
        assert_eq!(review.order, LogOrder::NewestFirst);

        review.toggle_pause(Vec::new);
        assert!(review.paused.is_some());
        assert!(review.entries(|| live.clone()).is_empty());
        review.reset_pause();
        assert_eq!(review.entries(|| live.clone()), live);
    }

    #[test]
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn log_review_resets_on_session_and_profile_transitions() {
        use super::log_review_context_changed;
        use meow_paw::app::{EngineStatus, LogHistory, Snapshot};
        use std::path::PathBuf;

        let mut current = Snapshot::default();
        current.engine = EngineStatus::Running { mixed_port: 7890 };
        current.profile = Some(PathBuf::from("profile-a"));
        current.probe_epoch = 7;
        current.logs = Some(LogHistory::default());
        let mut next = current.clone();
        next.revision += 1;
        assert!(!log_review_context_changed(&current, &next));
        next.probe_epoch += 1;
        assert!(log_review_context_changed(&current, &next));
        next = current.clone();
        next.profile = Some(PathBuf::from("profile-b"));
        assert!(log_review_context_changed(&current, &next));
        next = current.clone();
        next.applying_profile = Some(PathBuf::from("profile-a"));
        assert!(log_review_context_changed(&current, &next));
        next = current.clone();
        next.engine = EngineStatus::Starting;
        assert!(log_review_context_changed(&current, &next));
        next = current.clone();
        next.logs = None;
        assert!(log_review_context_changed(&current, &next));
    }
}

#[cfg(all(test, feature = "visual-test", target_os = "linux"))]
mod routing_tests;

#[cfg(all(test, feature = "visual-test", target_os = "linux"))]
mod connection_action_tests;

#[cfg(all(test, feature = "visual-test", target_os = "linux"))]
mod home_engine_error_tests;

#[cfg(all(test, feature = "visual-test", target_os = "linux"))]
mod profile_action_ui_tests;
