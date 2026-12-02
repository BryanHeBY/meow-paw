//! AppKit status item, created only when GPUI's event loop is already running.
use super::{Destination, MenuAction, RoutingMode, Signals, TrayCommand};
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
    copy_proxy_env: &'static str,
    open_config_dir: &'static str,
    restart_engine: &'static str,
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
            copy_proxy_env: "Copy Proxy Env",
            open_config_dir: "Open Config Dir",
            restart_engine: "Restart Engine",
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
            copy_proxy_env: "复制代理环境变量",
            open_config_dir: "打开配置目录",
            restart_engine: "重启内核",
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
    copy_proxy_env: MenuItem,
    open_config_dir: MenuItem,
    restart_engine: MenuItem,
    quit: MenuItem,
}

impl Global for NativeTray {}

impl NativeTray {
    fn create(locale: Locale, active_mode: Option<RoutingMode>) -> Option<Self> {
        let labels = labels_for(locale, active_mode);
        let running = active_mode.is_some();
        let show = MenuItem::new(labels.show, true, None);
        let proxies = MenuItem::new(labels.proxies, true, None);
        let profiles = MenuItem::new(labels.profiles, true, None);
        let settings = MenuItem::new(labels.settings, true, None);
        let mode_rule = MenuItem::new(labels.mode_rule, running, None);
        let mode_global = MenuItem::new(labels.mode_global, running, None);
        let mode_direct = MenuItem::new(labels.mode_direct, running, None);
        let copy_proxy_env = MenuItem::new(labels.copy_proxy_env, true, None);
        let open_config_dir = MenuItem::new(labels.open_config_dir, true, None);
        let restart_engine = MenuItem::new(labels.restart_engine, running, None);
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
            &copy_proxy_env,
            &open_config_dir,
            &restart_engine,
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
            copy_proxy_env,
            open_config_dir,
            restart_engine,
            quit,
        })
    }

    fn bind_actions(&self, signals: Arc<Signals>) {
        // Capture the session at AppKit event dispatch, before the next GPUI tick.
        let actions = [
            (&self.show, MenuAction::Show),
            (&self.proxies, MenuAction::Navigate(Destination::Proxies)),
            (&self.profiles, MenuAction::Navigate(Destination::Profiles)),
            (&self.settings, MenuAction::Navigate(Destination::Settings)),
            (&self.mode_rule, MenuAction::SetMode(RoutingMode::Rule)),
            (&self.mode_global, MenuAction::SetMode(RoutingMode::Global)),
            (&self.mode_direct, MenuAction::SetMode(RoutingMode::Direct)),
            (
                &self.copy_proxy_env,
                MenuAction::Command(TrayCommand::CopyProxyEnv),
            ),
            (
                &self.open_config_dir,
                MenuAction::Command(TrayCommand::OpenConfigDir),
            ),
            (
                &self.restart_engine,
                MenuAction::Command(TrayCommand::RestartEngine),
            ),
            (&self.quit, MenuAction::Quit),
        ]
        .map(|(item, action)| (item.id().clone(), action));
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            if let Some((_, action)) = actions.iter().find(|(id, _)| id == event.id()) {
                signals.menu_action(*action);
            }
        }));
    }

    fn sync_labels(&mut self, locale: Locale, active_mode: Option<RoutingMode>) {
        if self.applied_locale == locale && self.applied_mode == active_mode {
            return;
        }
        let labels = labels_for(locale, active_mode);
        let running = active_mode.is_some();
        self.show.set_text(labels.show);
        self.proxies.set_text(labels.proxies);
        self.profiles.set_text(labels.profiles);
        self.settings.set_text(labels.settings);
        self.mode_rule.set_text(labels.mode_rule);
        self.mode_rule.set_enabled(running);
        self.mode_global.set_text(labels.mode_global);
        self.mode_global.set_enabled(running);
        self.mode_direct.set_text(labels.mode_direct);
        self.mode_direct.set_enabled(running);
        self.copy_proxy_env.set_text(labels.copy_proxy_env);
        self.open_config_dir.set_text(labels.open_config_dir);
        self.restart_engine.set_text(labels.restart_engine);
        self.restart_engine.set_enabled(running);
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
        tray.bind_actions(signals.clone());
        cx.set_global(tray);
        signals.ready.store(true, Ordering::Release);
    }
    if cx.try_global::<NativeTray>().is_none() {
        return;
    }
    cx.global_mut::<NativeTray>()
        .sync_labels(locale, active_mode);
}
