//! AppKit status item, created only when GPUI's event loop is already running.
use super::{Destination, MenuAction, RoutingMode, Signals};
use gpui_kit::{App, Global};
use meow_paw::i18n::Locale;
use std::sync::{Arc, atomic::Ordering};
use tray_icon::{
    Icon, TrayIcon, TrayIconBuilder,
    menu::{Menu, MenuEvent, MenuItem},
};

struct TrayLabels {
    show: &'static str,
    proxies: &'static str,
    profiles: &'static str,
    settings: &'static str,
    mode_rule: String,
    mode_global: String,
    mode_direct: String,
    quit: &'static str,
}

fn labels_for(locale: Locale, active: Option<RoutingMode>) -> TrayLabels {
    let mark = |mode: RoutingMode, text: &'static str| {
        if active == Some(mode) {
            format!("✓ {text}")
        } else {
            text.to_owned()
        }
    };
    match locale {
        Locale::En => TrayLabels {
            show: "Show Paw",
            proxies: "Proxies",
            profiles: "Profiles",
            settings: "Settings",
            mode_rule: mark(RoutingMode::Rule, "Mode: Rule"),
            mode_global: mark(RoutingMode::Global, "Mode: Global"),
            mode_direct: mark(RoutingMode::Direct, "Mode: Direct"),
            quit: "Quit",
        },
        Locale::ZhCn => TrayLabels {
            show: "显示 Paw",
            proxies: "代理",
            profiles: "配置",
            settings: "设置",
            mode_rule: mark(RoutingMode::Rule, "模式：规则"),
            mode_global: mark(RoutingMode::Global, "模式：全局"),
            mode_direct: mark(RoutingMode::Direct, "模式：直连"),
            quit: "退出",
        },
    }
}

struct NativeTray {
    // App owns this global on its main thread, so the icon survives closing
    // the last window and is destroyed only during application teardown.
    _icon: TrayIcon,
    applied_locale: Locale,
    applied_mode: Option<RoutingMode>,
    show: MenuItem,
    proxies: MenuItem,
    profiles: MenuItem,
    settings: MenuItem,
    mode_rule: MenuItem,
    mode_global: MenuItem,
    mode_direct: MenuItem,
    quit: MenuItem,
}

impl Global for NativeTray {}

impl NativeTray {
    fn create(locale: Locale, active_mode: Option<RoutingMode>) -> Option<Self> {
        let labels = labels_for(locale, active_mode);
        let show = MenuItem::new(labels.show, true, None);
        let proxies = MenuItem::new(labels.proxies, true, None);
        let profiles = MenuItem::new(labels.profiles, true, None);
        let settings = MenuItem::new(labels.settings, true, None);
        let mode_rule = MenuItem::new(&labels.mode_rule, true, None);
        let mode_global = MenuItem::new(&labels.mode_global, true, None);
        let mode_direct = MenuItem::new(&labels.mode_direct, true, None);
        let quit = MenuItem::new(labels.quit, true, None);
        let menu = Menu::new();
        for item in [
            &show,
            &proxies,
            &profiles,
            &settings,
            &mode_rule,
            &mode_global,
            &mode_direct,
            &quit,
        ] {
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
            applied_locale: locale,
            applied_mode: active_mode,
            show,
            proxies,
            profiles,
            settings,
            mode_rule,
            mode_global,
            mode_direct,
            quit,
        })
    }

    fn sync_labels(&mut self, locale: Locale, active_mode: Option<RoutingMode>) {
        if self.applied_locale == locale && self.applied_mode == active_mode {
            return;
        }
        let labels = labels_for(locale, active_mode);
        self.show.set_text(labels.show);
        self.proxies.set_text(labels.proxies);
        self.profiles.set_text(labels.profiles);
        self.settings.set_text(labels.settings);
        self.mode_rule.set_text(&labels.mode_rule);
        self.mode_global.set_text(&labels.mode_global);
        self.mode_direct.set_text(&labels.mode_direct);
        self.quit.set_text(labels.quit);
        self.applied_locale = locale;
        self.applied_mode = active_mode;
    }
}

pub(super) fn poll(cx: &mut App, signals: &Arc<Signals>, _fallback_locale: Locale) {
    let locale = signals.locale();
    let active_mode = signals.active_mode();
    if !signals.native_started.swap(true, Ordering::AcqRel)
        && let Some(tray) = NativeTray::create(locale, active_mode)
    {
        cx.set_global(tray);
        signals.ready.store(true, Ordering::Release);
    }
    if cx.try_global::<NativeTray>().is_none() {
        return;
    }
    cx.update_global::<NativeTray, _>(|tray, _| {
        tray.sync_labels(locale, active_mode);
    });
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
        } else if id == tray.profiles.id() {
            MenuAction::Navigate(Destination::Profiles)
        } else if id == tray.settings.id() {
            MenuAction::Navigate(Destination::Settings)
        } else if id == tray.mode_rule.id() {
            MenuAction::SetMode(RoutingMode::Rule)
        } else if id == tray.mode_global.id() {
            MenuAction::SetMode(RoutingMode::Global)
        } else if id == tray.mode_direct.id() {
            MenuAction::SetMode(RoutingMode::Direct)
        } else if id == tray.quit.id() {
            MenuAction::Quit
        } else {
            continue;
        };
        signals.menu_action(action);
    }
}
