//! A live DBusMenu tree. Hosts render the menu using the item's Menu path.
use super::{Destination, Locale, RoutingMode, Signals, TrayCommand};
use std::{
    collections::HashMap,
    sync::{Arc, atomic::Ordering},
};
use zbus::zvariant::Value;

// Preserve IDs 1..=8 for compatibility with tray-smoke.py and existing hosts.
const SHOW: i32 = 1;
const QUIT: i32 = 2;
const PROXIES: i32 = 3;
const SETTINGS: i32 = 4;
const PROFILES: i32 = 5;
const MODE_RULE: i32 = 6;
const MODE_GLOBAL: i32 = 7;
const MODE_DIRECT: i32 = 8;
const COPY_PROXY_ENV: i32 = 9;
const OPEN_CONFIG_DIR: i32 = 10;
const RESTART_ENGINE: i32 = 11;

const ALL_ITEMS: [i32; 11] = [
    SHOW,
    PROXIES,
    PROFILES,
    SETTINGS,
    MODE_RULE,
    MODE_GLOBAL,
    MODE_DIRECT,
    COPY_PROXY_ENV,
    OPEN_CONFIG_DIR,
    RESTART_ENGINE,
    QUIT,
];

type Properties = HashMap<&'static str, Value<'static>>;
type Layout = (i32, Properties, Vec<Value<'static>>);

fn is_valid_id(id: i32) -> bool {
    id == 0 || ALL_ITEMS.contains(&id)
}

pub(super) struct Menu {
    signals: Arc<Signals>,
}

impl Menu {
    pub(super) fn new(signals: Arc<Signals>) -> Self {
        Self { signals }
    }

    fn properties(&self, id: i32, names: &[String]) -> Properties {
        let locale = self.signals.locale();
        let label = match (id, locale) {
            (SHOW, Locale::En) => Some("Show"),
            (SHOW, Locale::ZhCn) => Some("显示"),
            (PROXIES, Locale::En) => Some("Proxies"),
            (PROXIES, Locale::ZhCn) => Some("代理"),
            (PROFILES, Locale::En) => Some("Profiles"),
            (PROFILES, Locale::ZhCn) => Some("配置"),
            (SETTINGS, Locale::En) => Some("Settings"),
            (SETTINGS, Locale::ZhCn) => Some("设置"),
            (MODE_RULE, Locale::En) => Some("Mode: Rule"),
            (MODE_RULE, Locale::ZhCn) => Some("模式：规则"),
            (MODE_GLOBAL, Locale::En) => Some("Mode: Global"),
            (MODE_GLOBAL, Locale::ZhCn) => Some("模式：全局"),
            (MODE_DIRECT, Locale::En) => Some("Mode: Direct"),
            (MODE_DIRECT, Locale::ZhCn) => Some("模式：直连"),
            (COPY_PROXY_ENV, Locale::En) => Some("Copy Proxy Env"),
            (COPY_PROXY_ENV, Locale::ZhCn) => Some("复制代理环境变量"),
            (OPEN_CONFIG_DIR, Locale::En) => Some("Open Config Dir"),
            (OPEN_CONFIG_DIR, Locale::ZhCn) => Some("打开配置目录"),
            (RESTART_ENGINE, Locale::En) => Some("Restart Engine"),
            (RESTART_ENGINE, Locale::ZhCn) => Some("重启内核"),
            (QUIT, Locale::En) => Some("Quit"),
            (QUIT, Locale::ZhCn) => Some("退出"),
            _ => None,
        };
        let mut props = HashMap::new();
        if let Some(label) = label
            && (names.is_empty() || names.iter().any(|name| name == "label"))
        {
            props.insert("label", Value::from(label));
        }
        let active = self.signals.active_mode();
        let running = active.is_some();
        let mode_target = match id {
            MODE_RULE => Some(RoutingMode::Rule),
            MODE_GLOBAL => Some(RoutingMode::Global),
            MODE_DIRECT => Some(RoutingMode::Direct),
            _ => None,
        };
        if let Some(target) = mode_target {
            if names.is_empty() || names.iter().any(|name| name == "enabled") {
                props.insert("enabled", Value::from(running));
            }
            if names.is_empty() || names.iter().any(|name| name == "toggle-type") {
                props.insert("toggle-type", Value::from("radio"));
            }
            if names.is_empty() || names.iter().any(|name| name == "toggle-state") {
                let checked = i32::from(active == Some(target));
                props.insert("toggle-state", Value::from(checked));
            }
        } else if id == RESTART_ENGINE
            && (names.is_empty() || names.iter().any(|name| name == "enabled"))
        {
            props.insert("enabled", Value::from(running));
        }
        if id == 0 && (names.is_empty() || names.iter().any(|name| name == "children-display")) {
            props.insert("children-display", Value::from("submenu"));
        }
        props
    }

    fn layout(&self, id: i32, depth: i32, names: &[String]) -> Layout {
        let children = if id == 0 && depth != 0 {
            ALL_ITEMS
                .into_iter()
                .map(|child| {
                    Value::new((
                        child,
                        self.properties(child, names),
                        Vec::<Value<'static>>::new(),
                    ))
                })
                .collect()
        } else {
            Vec::new()
        };
        (id, self.properties(id, names), children)
    }

    fn dispatch(&self, id: i32, event: &str) -> bool {
        if !is_valid_id(id) {
            return false;
        }
        if event == "clicked" {
            match id {
                SHOW => self.signals.show.store(true, Ordering::Release),
                PROXIES => self.signals.navigate(Destination::Proxies),
                PROFILES => self.signals.navigate(Destination::Profiles),
                SETTINGS => self.signals.navigate(Destination::Settings),
                MODE_RULE => self.signals.request_mode(RoutingMode::Rule),
                MODE_GLOBAL => self.signals.request_mode(RoutingMode::Global),
                MODE_DIRECT => self.signals.request_mode(RoutingMode::Direct),
                COPY_PROXY_ENV => self.signals.request_command(TrayCommand::CopyProxyEnv),
                OPEN_CONFIG_DIR => self.signals.request_command(TrayCommand::OpenConfigDir),
                RESTART_ENGINE => self.signals.request_command(TrayCommand::RestartEngine),
                QUIT => self.signals.quit.store(true, Ordering::Release),
                _ => (),
            }
        }
        true
    }
}

#[zbus::interface(name = "com.canonical.dbusmenu")]
impl Menu {
    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }
    #[zbus(property)]
    fn text_direction(&self) -> &str {
        "ltr"
    }
    #[zbus(property)]
    fn status(&self) -> &str {
        "normal"
    }
    #[zbus(property)]
    fn icon_theme_path(&self) -> Vec<String> {
        vec![]
    }

    fn get_layout(
        &self,
        parent_id: i32,
        recursion_depth: i32,
        property_names: Vec<String>,
    ) -> zbus::fdo::Result<(u32, Layout)> {
        if !is_valid_id(parent_id) {
            return Err(zbus::fdo::Error::InvalidArgs("Unknown menu item".into()));
        }
        Ok((
            self.signals.menu_revision(),
            self.layout(parent_id, recursion_depth, &property_names),
        ))
    }
    fn get_group_properties(
        &self,
        ids: Vec<i32>,
        property_names: Vec<String>,
    ) -> Vec<(i32, Properties)> {
        let ids = if ids.is_empty() {
            let mut all = vec![0];
            all.extend(ALL_ITEMS);
            all
        } else {
            ids
        };
        ids.into_iter()
            .filter(|id| is_valid_id(*id))
            .map(|id| (id, self.properties(id, &property_names)))
            .collect()
    }
    fn get_property(&self, id: i32, name: &str) -> zbus::fdo::Result<Value<'static>> {
        self.properties(id, &[name.to_owned()])
            .remove(name)
            .ok_or_else(|| zbus::fdo::Error::InvalidArgs("Unknown menu property".into()))
    }
    fn event(
        &self,
        id: i32,
        event_id: &str,
        _data: Value<'_>,
        _timestamp: u32,
    ) -> zbus::fdo::Result<()> {
        if self.dispatch(id, event_id) {
            Ok(())
        } else {
            Err(zbus::fdo::Error::InvalidArgs("Unknown menu item".into()))
        }
    }
    fn event_group(&self, events: Vec<(i32, String, Value<'_>, u32)>) -> Vec<i32> {
        events
            .into_iter()
            .filter_map(|(id, event, _, _)| (!self.dispatch(id, &event)).then_some(id))
            .collect()
    }
    fn about_to_show(&self, id: i32) -> zbus::fdo::Result<bool> {
        if is_valid_id(id) {
            Ok(id == 0)
        } else {
            Err(zbus::fdo::Error::InvalidArgs("Unknown menu item".into()))
        }
    }
    #[zbus(signal)]
    pub(in crate::tray) async fn layout_updated(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        revision: u32,
        parent: i32,
    ) -> zbus::Result<()>;
    fn about_to_show_group(&self, ids: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
        (
            ids.iter().copied().filter(|id| *id == 0).collect(),
            ids.into_iter().filter(|id| !is_valid_id(*id)).collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::{LE, OwnedValue, Type, serialized::Context, to_bytes};

    #[test]
    fn menu_labels_and_ids_are_localized_and_follow_live_locale() {
        let signals = Arc::new(Signals::with_locale(Locale::En));
        let menu = Menu::new(signals.clone());
        for (locale, labels) in [
            (
                Locale::En,
                [
                    "Show",
                    "Proxies",
                    "Profiles",
                    "Settings",
                    "Mode: Rule",
                    "Mode: Global",
                    "Mode: Direct",
                    "Copy Proxy Env",
                    "Open Config Dir",
                    "Restart Engine",
                    "Quit",
                ],
            ),
            (
                Locale::ZhCn,
                [
                    "显示",
                    "代理",
                    "配置",
                    "设置",
                    "模式：规则",
                    "模式：全局",
                    "模式：直连",
                    "复制代理环境变量",
                    "打开配置目录",
                    "重启内核",
                    "退出",
                ],
            ),
        ] {
            signals.set_locale(locale);
            for (id, label) in ALL_ITEMS.into_iter().zip(labels) {
                assert_eq!(
                    menu.properties(id, &[]).get("label"),
                    Some(&Value::from(label))
                );
            }
        }
    }

    #[test]
    fn grouped_events_dispatch_only_valid_clicks() {
        let signals = Arc::new(Signals::with_locale(Locale::En));
        let menu = Menu::new(signals.clone());
        let receipt = crate::tray::test_mode_receipt();
        signals.publish_mode(Some(receipt.mode), Some(receipt));
        let errors = menu.event_group(vec![
            (PROXIES, "clicked".into(), Value::from(0), 0),
            (SHOW, "clicked".into(), Value::from(0), 0),
            (SETTINGS, "hovered".into(), Value::from(0), 0),
            (MODE_GLOBAL, "clicked".into(), Value::from(0), 0),
            (QUIT, "clicked".into(), Value::from(0), 0),
            (99, "clicked".into(), Value::from(0), 0),
        ]);
        assert_eq!(errors, vec![99]);
        assert!(signals.take_show());
        assert_eq!(signals.take_destination(), Some(Destination::Proxies));
        assert_eq!(
            signals.take_mode_request(),
            Some(crate::tray::ModeRequest {
                expected: receipt,
                target: RoutingMode::Global
            })
        );
        assert!(signals.take_quit());
    }

    #[test]
    fn layout_serializes_to_protocol_shape_and_actions_are_scoped() {
        assert_eq!(Layout::SIGNATURE.to_string(), "(ia{sv}av)");
        let signals = Arc::new(Signals::with_locale(Locale::ZhCn));
        let receipt = crate::tray::test_mode_receipt();
        signals.publish_mode(Some(receipt.mode), Some(receipt));
        let menu = Menu::new(signals.clone());
        let layout = menu.layout(0, -1, &[]);
        let bytes = to_bytes(Context::new_dbus(LE, 0), &layout).unwrap();
        let (decoded, _): ((i32, HashMap<String, OwnedValue>, Vec<OwnedValue>), _) =
            bytes.deserialize().unwrap();
        assert_eq!(decoded.2.len(), ALL_ITEMS.len());
        assert_eq!(decoded.2[0].value_signature().to_string(), "(ia{sv}av)");
        assert_eq!(
            menu.properties(MODE_RULE, &[]).get("toggle-state"),
            Some(&Value::from(1_i32))
        );
        assert_eq!(
            menu.properties(MODE_GLOBAL, &[]).get("toggle-state"),
            Some(&Value::from(0_i32))
        );
        assert!(menu.dispatch(SHOW, "hovered"));
        assert!(!signals.take_show());
        assert!(menu.dispatch(SHOW, "clicked"));
        assert!(signals.take_show());
        assert!(menu.dispatch(PROXIES, "hovered"));
        assert_eq!(signals.take_destination(), None);
        assert!(menu.dispatch(PROXIES, "clicked"));
        assert!(menu.dispatch(SHOW, "clicked"));
        assert_eq!(signals.take_destination(), Some(Destination::Proxies));
        assert!(signals.take_show());
        assert!(menu.dispatch(PROFILES, "clicked"));
        assert_eq!(signals.take_destination(), Some(Destination::Profiles));
        assert!(menu.dispatch(SETTINGS, "clicked"));
        assert_eq!(signals.take_destination(), Some(Destination::Settings));
        assert!(menu.dispatch(MODE_DIRECT, "clicked"));
        assert_eq!(
            signals.take_mode_request(),
            Some(crate::tray::ModeRequest {
                expected: receipt,
                target: RoutingMode::Direct
            })
        );
        assert!(menu.dispatch(QUIT, "clicked"));
        assert!(signals.take_quit());
        assert!(!menu.dispatch(99, "clicked"));
        assert!(menu.layout(0, 0, &[]).2.is_empty());
    }
}
