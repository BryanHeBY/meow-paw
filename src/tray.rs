//! Only a confirmed native reopen control is allowed to hold the app open.
use meow_paw::{engine::controller::RoutingMode, i18n::Locale};
#[cfg(windows)]
use std::sync::atomic::AtomicIsize;
#[cfg(target_os = "linux")]
use std::sync::atomic::AtomicU32;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU8, Ordering},
};

fn encode_locale(locale: Locale) -> u8 {
    match locale {
        Locale::En => 0,
        Locale::ZhCn => 1,
    }
}

fn decode_locale(value: u8) -> Locale {
    match value {
        1 => Locale::ZhCn,
        _ => Locale::En,
    }
}

/// Identifies the running controller and the selection that the tray click observed.
/// A newly chosen executable can start a different worker with the same numeric epoch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ModeReceipt {
    pub started_at: std::time::Instant,
    pub epoch: u64,
    pub selector_revision: u64,
    pub mode: RoutingMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ModeRequest {
    pub expected: ModeReceipt,
    pub target: RoutingMode,
}

#[derive(Default)]
struct ModeMailbox {
    displayed: Option<RoutingMode>,
    confirmed: Option<ModeReceipt>,
    pending: Option<ModeRequest>,
}

impl ModeMailbox {
    fn request(&mut self, expected: Option<ModeReceipt>, target: RoutingMode) {
        if expected == self.confirmed {
            self.pending = expected
                .filter(|receipt| receipt.mode != target)
                .map(|expected| ModeRequest { expected, target });
        }
    }
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrayCommand {
    CopyProxyEnv,
    OpenConfigDir,
    RestartEngine,
}

#[allow(dead_code)]
fn encode_command(command: TrayCommand) -> u8 {
    match command {
        TrayCommand::CopyProxyEnv => 1,
        TrayCommand::OpenConfigDir => 2,
        TrayCommand::RestartEngine => 3,
    }
}

#[allow(dead_code)]
fn decode_command(value: u8) -> Option<TrayCommand> {
    match value {
        1 => Some(TrayCommand::CopyProxyEnv),
        2 => Some(TrayCommand::OpenConfigDir),
        3 => Some(TrayCommand::RestartEngine),
        _ => None,
    }
}

pub struct Signals {
    ready: AtomicBool,
    show: AtomicBool,
    #[cfg(target_os = "macos")]
    native_started: AtomicBool,
    page: AtomicU8,
    quit: AtomicBool,
    locale: AtomicU8,
    modes: Mutex<ModeMailbox>,
    command: AtomicU8,
    #[cfg(target_os = "linux")]
    menu_revision: AtomicU32,
    #[cfg(windows)]
    hwnd: AtomicIsize,
    #[cfg(windows)]
    shutdown_done: AtomicBool,
}

impl Default for Signals {
    fn default() -> Self {
        Self::with_locale(Locale::En)
    }
}

impl Signals {
    pub fn with_locale(locale: Locale) -> Self {
        Self {
            ready: AtomicBool::new(false),
            show: AtomicBool::new(false),
            #[cfg(target_os = "macos")]
            native_started: AtomicBool::new(false),
            page: AtomicU8::new(0),
            quit: AtomicBool::new(false),
            locale: AtomicU8::new(encode_locale(locale)),
            modes: Mutex::default(),
            command: AtomicU8::new(0),
            #[cfg(target_os = "linux")]
            menu_revision: AtomicU32::new(1),
            #[cfg(windows)]
            hwnd: AtomicIsize::new(0),
            #[cfg(windows)]
            shutdown_done: AtomicBool::new(false),
        }
    }

    pub fn ready(&self) -> bool {
        self.ready.load(Ordering::Acquire)
    }

    pub fn take_quit(&self) -> bool {
        self.quit.swap(false, Ordering::AcqRel)
    }

    pub fn take_show(&self) -> bool {
        self.show.swap(false, Ordering::AcqRel)
    }

    #[allow(dead_code)]
    pub fn locale(&self) -> Locale {
        decode_locale(self.locale.load(Ordering::Acquire))
    }

    #[allow(dead_code)]
    #[cfg(any(test, target_os = "linux", target_os = "macos", windows))]
    pub fn set_locale(&self, locale: Locale) {
        let encoded = encode_locale(locale);
        let changed = self.locale.swap(encoded, Ordering::AcqRel) != encoded;
        #[cfg(target_os = "linux")]
        if changed {
            self.menu_revision.fetch_add(1, Ordering::AcqRel);
        }
        #[cfg(not(target_os = "linux"))]
        let _ = changed;
    }

    #[allow(dead_code)]
    pub fn active_mode(&self) -> Option<RoutingMode> {
        self.modes.lock().expect("tray mode state").displayed
    }

    #[allow(dead_code)]
    pub(crate) fn publish_mode(
        &self,
        displayed: Option<RoutingMode>,
        receipt: Option<ModeReceipt>,
    ) {
        let mut modes = self.modes.lock().expect("tray mode state");
        #[cfg(target_os = "linux")]
        if modes.displayed != displayed {
            self.menu_revision.fetch_add(1, Ordering::AcqRel);
        }
        modes.displayed = displayed;
        if modes.confirmed != receipt {
            modes.confirmed = receipt;
            modes.pending = None;
        }
    }

    #[cfg(any(test, windows))]
    fn mode_receipt(&self) -> Option<ModeReceipt> {
        self.modes.lock().expect("tray mode state").confirmed
    }

    #[cfg(any(test, target_os = "linux", target_os = "macos"))]
    fn request_mode(&self, target: RoutingMode) {
        let mut modes = self.modes.lock().expect("tray mode state");
        let expected = modes.confirmed;
        modes.request(expected, target);
    }

    #[cfg(any(test, windows))]
    fn request_mode_from_menu(&self, expected: Option<ModeReceipt>, target: RoutingMode) {
        self.modes
            .lock()
            .expect("tray mode state")
            .request(expected, target);
    }

    #[allow(dead_code)]
    pub(crate) fn take_mode_request(&self) -> Option<ModeRequest> {
        self.modes.lock().expect("tray mode state").pending.take()
    }

    #[allow(dead_code)]
    #[cfg(any(test, target_os = "linux", target_os = "macos", windows))]
    pub fn request_command(&self, command: TrayCommand) {
        self.command
            .store(encode_command(command), Ordering::Release);
    }

    #[allow(dead_code)]
    pub fn take_command(&self) -> Option<TrayCommand> {
        decode_command(self.command.swap(0, Ordering::AcqRel))
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn menu_revision(&self) -> u32 {
        self.menu_revision.load(Ordering::Acquire)
    }
}

/// Navigation requests are bounded to the latest requested page. Show has a
/// separate bit so it cannot overwrite a pending navigation request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Destination {
    Proxies,
    Settings,
    Profiles,
}

impl Signals {
    #[cfg(any(test, target_os = "linux", target_os = "macos", windows))]
    fn navigate(&self, destination: Destination) {
        self.page.store(
            match destination {
                Destination::Proxies => 1,
                Destination::Settings => 2,
                Destination::Profiles => 3,
            },
            Ordering::Release,
        );
    }

    pub fn take_destination(&self) -> Option<Destination> {
        match self.page.swap(0, Ordering::AcqRel) {
            1 => Some(Destination::Proxies),
            2 => Some(Destination::Settings),
            3 => Some(Destination::Profiles),
            _ => None,
        }
    }
}

#[cfg(any(test, target_os = "macos"))]
#[derive(Clone, Copy)]
enum MenuAction {
    Show,
    Navigate(Destination),
    SetMode(RoutingMode),
    Command(TrayCommand),
    Quit,
}

#[cfg(any(test, target_os = "macos"))]
impl Signals {
    fn menu_action(&self, action: MenuAction) {
        match action {
            MenuAction::Show => self.show.store(true, Ordering::Release),
            MenuAction::Navigate(page) => self.navigate(page),
            MenuAction::SetMode(mode) => self.request_mode(mode),
            MenuAction::Command(command) => self.request_command(command),
            MenuAction::Quit => self.quit.store(true, Ordering::Release),
        }
    }
}

/// Read-only presentation of the same native readiness used by the close guard.
pub(crate) struct SettingsSignals(pub Arc<Signals>);

impl gpui_kit::Global for SettingsSignals {}

pub(crate) fn settings_messages(
    signals: Option<&SettingsSignals>,
) -> (meow_paw::i18n::Message, meow_paw::i18n::Message, bool) {
    use meow_paw::i18n::Message;
    match signals {
        Some(signals) if signals.0.ready() => {
            (Message::KeepRunning, Message::TrayDescription, true)
        }
        Some(_) => (
            Message::TrayUnavailable,
            Message::TrayQuitDescription,
            false,
        ),
        None => (Message::TrayDisabled, Message::TrayQuitDescription, false),
    }
}

pub fn start(locale: meow_paw::i18n::Locale) -> Arc<Signals> {
    let signals = Arc::new(Signals::with_locale(locale));
    #[cfg(target_os = "linux")]
    linux::start(signals.clone());
    #[cfg(windows)]
    windows::start(signals.clone());
    signals
}

#[cfg(any(target_os = "linux", windows))]
use crate::brand::tray_pixel as paw_pixel;

#[cfg(target_os = "macos")]
#[path = "tray/macos.rs"]
mod macos;

pub(crate) fn poll_native(
    cx: &mut gpui_kit::App,
    signals: &Arc<Signals>,
    locale: meow_paw::i18n::Locale,
) {
    #[cfg(target_os = "macos")]
    macos::poll(cx, signals, locale);
    #[cfg(not(target_os = "macos"))]
    let _ = (cx, signals, locale);
}

#[allow(dead_code)]
pub(crate) fn shutdown(signals: &Signals) {
    #[cfg(windows)]
    windows::shutdown(signals);
    #[cfg(not(windows))]
    let _ = signals;
}

#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::time::Duration;
    mod menu;
    use zbus::{
        blocking::{Proxy, connection::Builder},
        zvariant::OwnedValue,
    };

    const WATCHER: &str = "org.kde.StatusNotifierWatcher";
    const WATCHER_PATH: &str = "/StatusNotifierWatcher";
    const ITEM_PATH: &str = "/StatusNotifierItem";
    const MENU_PATH: &str = "/MenuBar";

    struct Item(Arc<Signals>);

    #[zbus::interface(name = "org.kde.StatusNotifierItem")]
    impl Item {
        #[zbus(property)]
        fn category(&self) -> &'static str {
            "ApplicationStatus"
        }

        #[zbus(property)]
        fn id(&self) -> &'static str {
            "meow-paw"
        }

        #[zbus(property)]
        fn title(&self) -> &'static str {
            "Meow Paw"
        }

        #[zbus(property)]
        fn status(&self) -> &'static str {
            "Active"
        }

        #[zbus(property)]
        fn item_is_menu(&self) -> bool {
            false
        }

        #[zbus(property)]
        fn menu(&self) -> zbus::zvariant::ObjectPath<'static> {
            zbus::zvariant::ObjectPath::try_from(MENU_PATH).unwrap()
        }

        #[zbus(property)]
        fn icon_name(&self) -> &'static str {
            ""
        }

        #[zbus(property)]
        fn icon_pixmap(&self) -> Vec<(i32, i32, Vec<u8>)> {
            [16_i32, 24, 32]
                .into_iter()
                .map(|size| {
                    let mut bytes = Vec::new();
                    for y in 0..size {
                        for x in 0..size {
                            let color = paw_pixel(x, y, size);
                            bytes.extend(color);
                        }
                    }
                    (size, size, bytes)
                })
                .collect()
        }

        fn activate(&self, _x: i32, _y: i32) {
            self.0.show.store(true, Ordering::Release);
        }

        fn secondary_activate(&self, x: i32, y: i32) {
            self.activate(x, y);
        }

        fn context_menu(&self, _x: i32, _y: i32) {}
    }

    pub(super) fn start(signals: Arc<Signals>) {
        let _ = std::thread::Builder::new()
            .name("paw-status-notifier".into())
            .spawn(move || {
                let _ = run(&signals);
                signals.ready.store(false, Ordering::Release);
            });
    }

    fn run(signals: &Arc<Signals>) -> zbus::Result<()> {
        let name = format!("org.kde.StatusNotifierItem-{}-1", std::process::id());
        let bus = Builder::session()?
            .method_timeout(Duration::from_millis(800))
            .name(name.as_str())?
            .serve_at(ITEM_PATH, Item(signals.clone()))?
            .serve_at(MENU_PATH, menu::Menu::new(signals.clone()))?
            .build()?;
        let dbus = Proxy::new(
            &bus,
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
        )?;
        let mut previous = None;
        let mut last_menu_rev = signals.menu_revision();
        loop {
            let current_menu_rev = signals.menu_revision();
            if current_menu_rev != last_menu_rev {
                last_menu_rev = current_menu_rev;
                if let Ok(iface) = bus.object_server().interface::<_, menu::Menu>(MENU_PATH) {
                    let _ = zbus::block_on(menu::Menu::layout_updated(
                        iface.signal_emitter(),
                        current_menu_rev,
                        0,
                    ));
                }
            }
            // Query by owner to detect host/watcher disappearance or restart,
            // without a stale proxy property cache. Re-register after a restart.
            let owner = dbus.call::<_, _, String>("GetNameOwner", &(WATCHER,)).ok();
            if owner != previous {
                signals.ready.store(false, Ordering::Release);
                previous = match owner {
                    Some(owner) => {
                        let watcher = Proxy::new(&bus, owner.as_str(), WATCHER_PATH, WATCHER)?;
                        watcher
                            .call::<_, _, ()>("RegisterStatusNotifierItem", &(name.as_str(),))
                            .ok()
                            .map(|_| owner.clone())
                    }
                    None => None,
                };
            }
            let host = previous
                .as_deref()
                .and_then(|owner| {
                    let props =
                        Proxy::new(&bus, owner, WATCHER_PATH, "org.freedesktop.DBus.Properties")
                            .ok()?;
                    let value: OwnedValue = props
                        .call("Get", &(WATCHER, "IsStatusNotifierHostRegistered"))
                        .ok()?;
                    bool::try_from(value).ok()
                })
                .unwrap_or(false);
            signals.ready.store(host, Ordering::Release);
            std::thread::sleep(Duration::from_millis(800));
        }
    }
}

#[cfg(test)]
mod settings_tests {
    use super::*;
    use meow_paw::i18n::Message;

    #[test]
    fn navigation_is_bounded_show_does_not_replace_it_and_quit_is_independent() {
        let signals = Signals::default();
        signals.navigate(Destination::Proxies);
        signals.show.store(true, Ordering::Release);
        signals.quit.store(true, Ordering::Release);
        assert!(signals.take_show());
        assert_eq!(signals.take_destination(), Some(Destination::Proxies));
        assert!(signals.take_quit());
        signals.navigate(Destination::Proxies);
        signals.navigate(Destination::Settings);
        signals.navigate(Destination::Settings);
        assert_eq!(signals.take_destination(), Some(Destination::Settings));
        assert_eq!(signals.take_destination(), None);
    }

    #[test]
    fn tray_badge_follows_current_native_readiness() {
        let signals = SettingsSignals(Arc::new(Signals::default()));
        assert_eq!(
            settings_messages(None),
            (Message::TrayDisabled, Message::TrayQuitDescription, false)
        );
        assert_eq!(
            settings_messages(Some(&signals)),
            (
                Message::TrayUnavailable,
                Message::TrayQuitDescription,
                false
            )
        );
        signals.0.ready.store(true, Ordering::Release);
        assert_eq!(
            settings_messages(Some(&signals)),
            (Message::KeepRunning, Message::TrayDescription, true)
        );
        signals.0.ready.store(false, Ordering::Release);
        assert_eq!(
            settings_messages(Some(&signals)),
            (
                Message::TrayUnavailable,
                Message::TrayQuitDescription,
                false
            )
        );
    }
}

#[cfg(test)]
#[test]
fn native_menu_reopen_navigation_and_quit_are_delivered_independently() {
    let signals = Signals::default();
    let receipt = test_mode_receipt();
    signals.publish_mode(Some(receipt.mode), Some(receipt));
    signals.menu_action(MenuAction::Navigate(Destination::Settings));
    signals.menu_action(MenuAction::SetMode(RoutingMode::Global));
    signals.menu_action(MenuAction::Command(TrayCommand::CopyProxyEnv));
    signals.menu_action(MenuAction::Show);
    signals.menu_action(MenuAction::Quit);
    assert!(
        !signals.ready(),
        "a queued event does not prove native tray creation"
    );
    assert!(signals.take_quit());
    assert!(signals.take_show());
    assert_eq!(signals.take_destination(), Some(Destination::Settings));
    assert_eq!(
        signals.take_mode_request(),
        Some(ModeRequest {
            expected: receipt,
            target: RoutingMode::Global
        })
    );
    assert_eq!(signals.take_command(), Some(TrayCommand::CopyProxyEnv));
    assert!(!signals.take_quit());
    assert!(!signals.take_show());
    assert_eq!(signals.take_destination(), None);
    assert_eq!(signals.take_mode_request(), None);
    assert_eq!(signals.take_command(), None);
}

#[cfg(test)]
fn test_mode_receipt() -> ModeReceipt {
    ModeReceipt {
        epoch: 3,
        selector_revision: 8,
        mode: RoutingMode::Rule,
        started_at: std::time::Instant::now(),
    }
}

#[cfg(test)]
#[test]
fn mode_click_keeps_its_session_and_selector_revision() {
    let signals = Signals::default();
    let first = test_mode_receipt();
    for newer in [
        ModeReceipt {
            epoch: first.epoch + 1,
            ..first
        },
        ModeReceipt {
            selector_revision: first.selector_revision + 1,
            ..first
        },
        ModeReceipt {
            started_at: first.started_at + std::time::Duration::from_secs(1),
            ..first
        },
    ] {
        signals.publish_mode(Some(first.mode), Some(first));
        let opened = signals.mode_receipt();
        signals.request_mode(RoutingMode::Global);
        signals.publish_mode(Some(newer.mode), Some(newer));
        assert_eq!(signals.take_mode_request(), None);
        signals.request_mode_from_menu(opened, RoutingMode::Global);
        assert_eq!(signals.take_mode_request(), None);
        signals.request_mode(RoutingMode::Direct);
        assert_eq!(
            signals.take_mode_request(),
            Some(ModeRequest {
                expected: newer,
                target: RoutingMode::Direct
            })
        );
    }
    signals.publish_mode(Some(first.mode), None);
    signals.request_mode(RoutingMode::Direct);
    assert_eq!(signals.take_mode_request(), None);
}
