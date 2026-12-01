//! AppKit status item, created only when GPUI's event loop is already running.
use super::{Destination, MenuAction, Signals};
use gpui_kit::{App, Global};
use meow_paw::i18n::Locale;
use std::sync::{Arc, atomic::Ordering};
use tray_icon::{
    Icon, TrayIcon, TrayIconBuilder,
    menu::{Menu, MenuEvent, MenuItem},
};

struct NativeTray {
    // App owns this global on its main thread, so the icon survives closing
    // the last window and is destroyed only during application teardown.
    _icon: TrayIcon,
    show: MenuItem,
    proxies: MenuItem,
    settings: MenuItem,
    quit: MenuItem,
}

impl Global for NativeTray {}

impl NativeTray {
    fn create(locale: Locale) -> Option<Self> {
        let (show, proxies, settings, quit) = match locale {
            Locale::En => ("Show Paw", "Proxies", "Settings", "Quit"),
            Locale::ZhCn => ("显示 Paw", "代理", "设置", "退出"),
        };
        let show = MenuItem::new(show, true, None);
        let proxies = MenuItem::new(proxies, true, None);
        let settings = MenuItem::new(settings, true, None);
        let quit = MenuItem::new(quit, true, None);
        let menu = Menu::new();
        for item in [&show, &proxies, &settings, &quit] {
            menu.append(item).ok()?;
        }
        let icon = Icon::from_rgba(
            include_bytes!("../../assets/paw-mark-32.rgba").to_vec(),
            32,
            32,
        )
        .ok()?;
        Some(Self {
            _icon: TrayIconBuilder::new()
                .with_tooltip("Meow Paw")
                .with_icon(icon)
                .with_menu(Box::new(menu))
                .build()
                .ok()?,
            show,
            proxies,
            settings,
            quit,
        })
    }
}

pub(super) fn poll(cx: &mut App, signals: &Arc<Signals>, locale: Locale) {
    if !signals.native_started.swap(true, Ordering::AcqRel)
        && let Some(tray) = NativeTray::create(locale)
    {
        cx.set_global(tray);
        signals.ready.store(true, Ordering::Release);
    }
    let Some(tray) = cx.try_global::<NativeTray>() else {
        return;
    };
    // Keep the event loop responsive even if other native menus produce work.
    for event in MenuEvent::receiver().try_iter().take(16) {
        let id = event.id();
        let action = if id == tray.show.id() {
            MenuAction::Show
        } else if id == tray.proxies.id() {
            MenuAction::Navigate(Destination::Proxies)
        } else if id == tray.settings.id() {
            MenuAction::Navigate(Destination::Settings)
        } else if id == tray.quit.id() {
            MenuAction::Quit
        } else {
            continue;
        };
        signals.menu_action(action);
    }
}
