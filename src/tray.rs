//! Only a confirmed native reopen control is allowed to hold the app open.
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU8, Ordering},
};

#[derive(Default)]
pub struct Signals {
    ready: AtomicBool,
    show: AtomicBool,
    #[cfg(target_os = "macos")]
    native_started: AtomicBool,
    page: AtomicU8,
    quit: AtomicBool,
}

impl Signals {
    pub fn ready(&self) -> bool {
        self.ready.load(Ordering::Acquire)
    }

    pub fn take_quit(&self) -> bool {
        self.quit.swap(false, Ordering::AcqRel)
    }

    pub fn take_show(&self) -> bool {
        self.show.swap(false, Ordering::AcqRel)
    }
}

/// Navigation requests are bounded to the latest requested page. Show has a
/// separate bit so it cannot overwrite a pending navigation request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Destination {
    Proxies,
    Settings,
}

impl Signals {
    #[cfg(any(test, target_os = "linux", target_os = "macos", windows))]
    fn navigate(&self, destination: Destination) {
        self.page.store(
            match destination {
                Destination::Proxies => 1,
                Destination::Settings => 2,
            },
            Ordering::Release,
        );
    }

    pub fn take_destination(&self) -> Option<Destination> {
        match self.page.swap(0, Ordering::AcqRel) {
            1 => Some(Destination::Proxies),
            2 => Some(Destination::Settings),
            _ => None,
        }
    }
}

#[cfg(any(test, target_os = "macos"))]
#[derive(Clone, Copy)]
enum MenuAction {
    Show,
    Navigate(Destination),
    Quit,
}

#[cfg(any(test, target_os = "macos"))]
impl Signals {
    fn menu_action(&self, action: MenuAction) {
        match action {
            MenuAction::Show => self.show.store(true, Ordering::Release),
            MenuAction::Navigate(page) => self.navigate(page),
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
    let signals = Arc::new(Signals::default());
    #[cfg(target_os = "linux")]
    linux::start(signals.clone(), locale);
    #[cfg(windows)]
    windows::start(signals.clone(), locale);
    #[cfg(not(any(target_os = "linux", windows)))]
    let _ = locale;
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

#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use meow_paw::i18n::Locale;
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

    pub(super) fn start(signals: Arc<Signals>, locale: Locale) {
        let _ = std::thread::Builder::new()
            .name("paw-status-notifier".into())
            .spawn(move || {
                let _ = run(&signals, locale);
                signals.ready.store(false, Ordering::Release);
            });
    }

    fn run(signals: &Arc<Signals>, locale: Locale) -> zbus::Result<()> {
        let name = format!("org.kde.StatusNotifierItem-{}-1", std::process::id());
        let bus = Builder::session()?
            .method_timeout(Duration::from_millis(800))
            .name(name.as_str())?
            .serve_at(ITEM_PATH, Item(signals.clone()))?
            .serve_at(MENU_PATH, menu::Menu::new(signals.clone(), locale))?
            .build()?;
        let dbus = Proxy::new(
            &bus,
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
        )?;
        let mut previous = None;
        loop {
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
    signals.menu_action(MenuAction::Navigate(Destination::Settings));
    signals.menu_action(MenuAction::Show);
    signals.menu_action(MenuAction::Quit);
    assert!(
        !signals.ready(),
        "a queued event does not prove native tray creation"
    );
    assert!(signals.take_quit());
    assert!(signals.take_show());
    assert_eq!(signals.take_destination(), Some(Destination::Settings));
    assert!(!signals.take_quit());
    assert!(!signals.take_show());
    assert_eq!(signals.take_destination(), None);
}
