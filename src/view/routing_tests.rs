//! Headless routing controls, backed only by a test-owned fake controller.
use super::{Page, Paw, open, provider_refresh_button};
use crate::preferences::Preferences;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Context, Entity, Focusable, InteractiveElement, IntoElement, ParentElement, Render,
    Styled, TestAppContext, Window, div,
};
use meow_paw::{
    app::{Desktop, EngineStatus},
    engine::controller::RoutingMode,
    i18n::{Locale, Message},
};
use std::{
    cell::RefCell,
    fs::{self, OpenOptions},
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

extern crate gpui_kit as gpui;

struct Header(Entity<Paw>);
impl Render for Header {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let header = self.0.update(cx, |paw, cx| paw.proxy_header(cx));
        div().size_full().tab_group().child(header)
    }
}

struct Connections(Entity<Paw>);
impl Render for Connections {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.0.update(cx, |paw, cx| {
            let mut tools = super::PageTools::default();
            let body = paw.connections(window.viewport_size().width, window, &mut tools, cx);
            div()
                .size_full()
                .flex()
                .flex_col()
                .children(tools.toolbar)
                .child(body)
        });
        div().size_full().tab_group().child(rows)
    }
}

struct ProviderControls(Rc<RefCell<usize>>);

impl Render for ProviderControls {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let activations = self.0.clone();
        div()
            .size_full()
            .tab_group()
            .child(
                provider_refresh_button(
                    crate::view::LIGHT,
                    Locale::En,
                    "ready",
                    false,
                    false,
                    false,
                )
                .on_click(move |_, _, _| *activations.borrow_mut() += 1),
            )
            .child(provider_refresh_button(
                crate::view::LIGHT,
                Locale::ZhCn,
                "current",
                true,
                true,
                false,
            ))
            .child(provider_refresh_button(
                crate::view::LIGHT,
                Locale::ZhCn,
                "queued",
                false,
                true,
                false,
            ))
    }
}

#[gpui_kit::test]
fn provider_refresh_exposes_keyboard_action_and_busy_labels(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let activations = Rc::new(RefCell::new(0));
    let counter = activations.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let controls = cx.new(|_| ProviderControls(counter));
        gpui_kit::base::Root::new(controls, window, cx)
    });
    ui.update(|window, _| window.activate_window());
    ui.update(|window, cx| {
        window.render_frame(cx);
        for (name, locale, message) in [
            ("ready", Locale::En, Message::Refresh),
            ("current", Locale::ZhCn, Message::ProviderRefreshing),
            ("queued", Locale::ZhCn, Message::ProviderRefreshBusy),
        ] {
            let id = gpui_kit::SharedString::from(format!("provider-refresh:{name}"));
            let button = window.find(id);
            assert_eq!(button.role(), Some(gpui_kit::Role::Button));
            assert_eq!(
                button.label().unwrap(),
                format!("{}: {name}", locale.message(message))
            );
        }
        window.press("tab", cx);
        let focus = window
            .focused(cx)
            .expect("refresh button can receive focus");
        window.press("enter", cx);
        window.press("tab", cx);
        assert_eq!(window.focused(cx).as_ref(), Some(&focus));
        window.press("space", cx);
    });
    assert_eq!(*activations.borrow(), 2);
}

#[gpui_kit::test]
fn proxy_panel_preserves_settings_and_does_not_refresh_or_probe(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(true);
    });
    let holder = Rc::new(RefCell::new(None));
    let holder2 = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Proxies, Locale::En),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        super::seed_proxy_fixture(&paw, cx);
        paw.update(cx, |paw, _| paw.error = Some("unchanged".into()));
        *holder2.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        let test_settings = "proxy-probe-settings-toggle";
        assert_eq!(
            window.find(test_settings).label().unwrap(),
            "Latency test settings"
        );
        assert!(!paw.read(cx).proxy_probe_settings_open);
        window.click(test_settings, cx);
        window.render_frame(cx);
        assert!(paw.read(cx).proxy_probe_settings_open);
        assert_eq!(
            window.find(test_settings).label().unwrap(),
            "Hide latency test settings"
        );
        let target = "https://example.invalid/check";
        let input = paw.read(cx).probe_url.clone();
        input.update(cx, |input, cx| input.set_value(target, window, cx));
        window.click(test_settings, cx);
        window.render_frame(cx);
        assert!(!paw.read(cx).proxy_probe_settings_open);
        assert_eq!(
            window.find(test_settings).label().unwrap(),
            "Latency test settings"
        );
        window.click(test_settings, cx);
        window.render_frame(cx);
        assert_eq!(input.read(cx).value().as_str(), target);
        window.click(test_settings, cx);
        window.render_frame(cx);
        let control = window.find("proxy-providers-toggle");
        assert_eq!(control.role(), Some(gpui_kit::Role::Button));
        assert_eq!(control.label().unwrap(), "Manage providers (1)");
        paw.update(cx, |paw, cx| {
            let inventory = Arc::make_mut(paw.snapshot.inventory.as_mut().unwrap());
            let group = inventory.groups["Work"].clone();
            for index in 0..20 {
                inventory
                    .groups
                    .insert(format!("Extra {index:02}"), group.clone());
            }
            cx.notify();
        });
        window.render_frame(cx);
        let handle = paw.read(cx).proxy_group_scroll.clone();
        handle.set_offset(gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(-120.)));
        window.render_frame(cx);
        assert!(handle.offset().y < gpui_kit::px(0.));
        let selection = paw.read(cx).snapshot.inventory.as_ref().unwrap().groups["Daily Proxy"]
            .now
            .clone();
        let expanded = paw.read(cx).expanded_groups.clone();
        let scroll = paw.read(cx).proxy_group_scroll.offset();
        let trigger_focus = paw.read(cx).proxy_providers_focus.clone();
        trigger_focus.focus(window, cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(window.try_find("provider-panel-content").is_some());
        assert_eq!(handle.offset(), scroll);
        assert_eq!(
            window
                .find("provider-refresh:Sample Provider")
                .label()
                .unwrap(),
            "Refresh: Sample Provider"
        );
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.find("proxy-providers-toggle").focused().unwrap());
        window.press("space", cx);
        window.render_frame(cx);
        assert!(window.try_find("provider-panel-content").is_some());
        window.click("provider-panel-close", cx);
        window.render_frame(cx);
        assert!(window.find("proxy-providers-toggle").focused().unwrap());
        assert_eq!(
            paw.read(cx).snapshot.inventory.as_ref().unwrap().groups["Daily Proxy"].now,
            selection
        );
        assert_eq!(paw.read(cx).expanded_groups, expanded);
        assert_eq!(paw.read(cx).proxy_group_scroll.offset(), scroll);
        assert_eq!(paw.read(cx).error.as_deref(), Some("unchanged"));
        assert!(paw.read(cx).snapshot.refreshing_provider.is_none());
        assert!(paw.read(cx).snapshot.group_probe.is_none());
    });
}

#[gpui_kit::test]
fn provider_panel_tracks_stale_empty_and_busy_inventory(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(true);
    });
    let holder = Rc::new(RefCell::new(None));
    let result = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Proxies, Locale::ZhCn),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        super::seed_proxy_fixture(&paw, cx);
        paw.update(cx, |paw, _| {
            use meow_paw::engine::controller::{ProviderStatus, ProviderUsage};
            let inventory = Arc::make_mut(paw.snapshot.inventory.as_mut().unwrap());
            let provider = inventory.providers.get_mut("示例供应商").unwrap();
            provider.updated_at = Some("2026-11-27".into());
            provider.subscription_info = Some(ProviderUsage {
                upload: 10,
                download: 20,
                total: 100,
                expire: 0,
            });
            inventory.providers.insert(
                "本地".into(),
                ProviderStatus {
                    vehicle_type: "File".into(),
                    updated_at: None,
                    subscription_info: None,
                },
            );
        });
        *result.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        assert_eq!(
            window.find("proxy-providers-toggle").label(),
            Some("管理提供者 (2)")
        );
        window.click("proxy-providers-toggle", cx);
        window.render_frame(cx);
        let id = "provider-refresh:示例供应商";
        let bulk = "provider-refresh-all";
        assert_eq!(window.find(bulk).label(), Some("刷新所有 HTTP 代理集合"));
        assert_ne!(window.find(id).disabled(), Some(true));
        assert!(window.try_find("provider-refresh:本地").is_none());
        let texts = gpui_kit::base::test_support::texts(window);
        assert!(texts.iter().any(|text| text.text().contains("2026-11-27")));
        assert!(texts.iter().any(|text| text.text().contains("10 B")
            && text.text().contains("20 B")
            && text.text().contains("100 B")));
        paw.update(cx, |paw, cx| {
            paw.error = Some("sentinel".into());
            paw.snapshot.engine = meow_paw::app::EngineStatus::Running { mixed_port: 7890 };
            cx.notify();
        });
        window.render_frame(cx);
        assert_ne!(window.find(bulk).disabled(), Some(true));
        window.press("tab", cx);
        assert_eq!(window.find(bulk).focused(), Some(true));
        window.press("tab", cx);
        assert_eq!(window.find(id).focused(), Some(true));
        window.press("enter", cx);
        assert_eq!(paw.read(cx).error, None);
        paw.update(cx, |paw, cx| {
            paw.snapshot.refreshing_provider = Some("示例供应商".into());
            cx.notify();
        });
        window.render_frame(cx);
        assert_eq!(window.find(bulk).disabled(), Some(true));
        assert_eq!(window.find(id).disabled(), Some(true));
        assert_eq!(window.find(id).label(), Some("正在刷新…: 示例供应商"));
        paw.update(cx, |paw, cx| {
            paw.snapshot.refreshing_provider = None;
            paw.snapshot.inventory_stale = true;
            cx.notify();
        });
        window.render_frame(cx);
        assert!(window.try_find("provider-panel-warning").is_some());
        assert_eq!(window.find(bulk).disabled(), Some(true));
        assert_eq!(window.find(id).disabled(), Some(true));
        assert_eq!(window.find(id).label(), Some("刷新不可用: 示例供应商"));
        let texts = gpui_kit::base::test_support::texts(window);
        assert!(texts.iter().any(|text| text.text().contains("可能已过期")));
        assert!(!texts.iter().any(|text| text.text().contains("自动更新")));
        paw.update(cx, |paw, cx| {
            paw.snapshot.inventory_stale = false;
            let inventory = Arc::make_mut(paw.snapshot.inventory.as_mut().unwrap());
            inventory.provider_error = Some("private diagnostic sentinel".into());
            inventory.providers.clear();
            cx.notify();
        });
        window.render_frame(cx);
        assert!(window.try_find("provider-panel-warning").is_some());
        assert!(window.try_find("provider-panel-empty").is_none());
        assert_eq!(window.find(bulk).disabled(), Some(true));
        for (locale, copy) in [
            (
                Locale::ZhCn,
                "无法读取提供者。数据恢复后，此面板会自动更新。",
            ),
            (
                Locale::En,
                "Could not read providers. This panel updates automatically",
            ),
        ] {
            paw.update(cx, |paw, cx| {
                paw.locale = locale;
                paw.snapshot.mode = Some(meow_paw::engine::controller::RoutingMode::Direct);
                cx.notify();
            });
            window.render_frame(cx);
            let texts = gpui_kit::base::test_support::texts(window);
            assert!(texts.iter().any(|text| text.text().contains(copy)));
            assert!(!texts.iter().any(|text| {
                text.text().contains("Proxy groups are still available")
                    || text.text().contains("代理组仍可使用")
            }));
            assert!(
                !texts
                    .iter()
                    .any(|text| text.text().contains("private diagnostic sentinel"))
            );
        }
        paw.update(cx, |paw, cx| {
            paw.locale = Locale::ZhCn;
            Arc::make_mut(paw.snapshot.inventory.as_mut().unwrap()).provider_error = None;
            cx.notify();
        });
        window.render_frame(cx);
        assert!(window.try_find("provider-panel-warning").is_none());
        assert!(window.try_find("provider-panel-empty").is_some());
        assert_eq!(window.find(bulk).disabled(), Some(true));
        assert_eq!(window.find("provider-panel-close").focused(), Some(true));
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.find("proxy-providers-toggle").focused().unwrap());
    });
}

#[gpui_kit::test]
fn sorting_from_proxy_header_does_not_collapse_group(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let holder = Rc::new(RefCell::new(None));
    let holder2 = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Proxies, Locale::En),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        super::seed_proxy_fixture(&paw, cx);
        *holder2.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        let sort = window.find("proxy-order:Daily Proxy");
        assert_eq!(sort.role(), Some(gpui_kit::Role::Button));
        assert_eq!(
            window.find("group-compare:Daily Proxy").role(),
            Some(gpui_kit::Role::Button)
        );
        window.click("group-compare:Daily Proxy", cx);
        assert!(paw.read(cx).expanded_groups.contains("Daily Proxy"));
        window.click("proxy-order:Daily Proxy", cx);
        let state = paw.read(cx);
        assert!(state.proxy_order.contains_key("Daily Proxy"));
        assert!(state.expanded_groups.contains("Daily Proxy"));
        assert!(state.snapshot.group_probe.is_none());
    });
}

#[gpui_kit::test]
fn proxy_expand_tooltip_tracks_group_with_pointer_still_hovering(cx: &mut TestAppContext) {
    use gpui_kit::{point, px, size};

    cx.update(gpui_kit::init);
    let holder = Rc::new(RefCell::new(None));
    let result = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Proxies, Locale::En),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        super::seed_proxy_fixture(&paw, cx);
        *result.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();
    ui.simulate_resize(size(px(1120.), px(900.)));
    let button = "group-expand:Daily Proxy";
    // Complete initial window bounds callbacks before moving the pointer.
    // GPUI's test platform reports (0, 0) when asked during a bounds change.
    ui.update(|window, _| window.activate_window());
    ui.run_until_parked();
    ui.executor().advance_clock(Duration::from_secs(1));
    ui.run_until_parked();
    let at = ui.update(|window, cx| {
        window.render_frame(cx);
        window.find(button).bounds().center()
    });
    ui.simulate_mouse_move(at, None, Default::default());
    ui.run_until_parked();
    ui.executor().advance_clock(Duration::from_secs(1));
    ui.run_until_parked();

    for (expected, stale, toggle) in [
        ("Collapse group", "Expand group", true),
        ("Expand group", "Collapse group", true),
        ("Collapse group", "Expand group", false),
    ] {
        ui.update(|window, cx| {
            window.render_frame(cx);
            let control = window.find(button);
            assert_eq!(control.role(), Some(gpui_kit::Role::Button));
            assert_eq!(control.label(), Some(expected));
            let texts = gpui_kit::base::test_support::texts(window);
            assert_eq!(window.mouse_position(), at, "pointer moved between states");
            let visible = |label| {
                texts
                    .iter()
                    .any(|text| text.visible() && text.text() == label)
            };
            assert!(
                visible(expected),
                "expected visible hover hint {expected:?}"
            );
            assert!(
                !visible(stale),
                "stale hover hint {stale:?} is still visible"
            );
            // An expansion can also originate outside the hovered button.
            // Keep the pointer still so this exercises the already-open popup.
            if toggle {
                paw.update(cx, |paw, cx| {
                    paw.toggle_proxy_group("Daily Proxy");
                    cx.notify();
                });
            }
        });
    }
    ui.simulate_mouse_move(point(px(3.), px(3.)), None, Default::default());
    ui.executor().advance_clock(Duration::from_secs(1));
    ui.run_until_parked();
    ui.update(|window, cx| {
        window.render_frame(cx);
        assert!(
            !gpui_kit::base::test_support::texts(window)
                .iter()
                .any(|text| {
                    text.visible() && matches!(text.text(), "Expand group" | "Collapse group")
                })
        );
    });
}

#[gpui_kit::test]
fn proxy_group_actions_align_across_states_and_apply_locally(cx: &mut TestAppContext) {
    use super::GroupRouteField;
    cx.update(gpui_kit::init);
    let holder = Rc::new(RefCell::new(None));
    let result = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Proxies, Locale::En),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        super::seed_proxy_fixture(&paw, cx);
        *result.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();
    for width in [1120., 760., 560., 520.] {
        ui.simulate_resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(900.)));
        ui.update(|window, cx| {
            window.activate_window();
            window.render_frame(cx);
            assert!(paw.read(cx).expanded_groups.contains("Daily Proxy"));
            assert!(!paw.read(cx).expanded_groups.contains("Work"));
            let mut prev = gpui_kit::px(0.);
            for prefix in [
                "locate",
                "group-compare",
                "proxy-order",
                "group-more",
                "group-expand",
            ] {
                let find =
                    |name| window.find(gpui_kit::SharedString::from(format!("{prefix}:{name}")));
                let open = find("Daily Proxy");
                let closed = find("Work");
                assert_eq!(open.role(), Some(gpui_kit::Role::Button));
                assert_eq!(closed.role(), Some(gpui_kit::Role::Button));
                assert_eq!(open.bounds().size.width, gpui_kit::px(26.));
                assert_eq!(
                    closed.bounds().origin.x,
                    open.bounds().origin.x,
                    "{prefix} at {width}"
                );
                assert!(open.bounds().origin.x > prev);
                assert!(open.bounds().origin.x + gpui_kit::px(26.) < gpui_kit::px(width));
                prev = open.bounds().origin.x;
            }
        });
    }

    ui.simulate_resize(gpui_kit::size(gpui_kit::px(1120.), gpui_kit::px(900.)));
    ui.update(|window, cx| {
        window.render_frame(cx);
        window.click("group-more:Work", cx);
        window.render_frame(cx);
        window.click("group-filter:Work", cx);
        window.render_frame(cx);
        assert!(paw.read(cx).expanded_groups.contains("Work"));
        let filter = paw.read(cx).group_route_tools["Work"]
            .filter
            .as_ref()
            .unwrap()
            .input
            .clone();
        filter.update(cx, |input, cx| input.set_value("DIRECT", window, cx));
        window.render_frame(cx);
        assert!(window.find_all("proxy:Work:1").is_empty());
        assert!(window.find("proxy:Work:0").visible());
        assert!(!window.find_all("proxy:Daily Proxy:1").is_empty());
        window.click("group-details:Work", cx);
        assert!(paw.read(cx).group_route_tools["Work"].hide_details);
        assert!(!paw.read(cx).group_route_tools.contains_key("Daily Proxy"));
        window.click("group-probe-url:Work", cx);
        window.render_frame(cx);
        assert!(paw.read(cx).group_route_tools["Work"].open == Some(GroupRouteField::Url));
        assert!(paw.read(cx).snapshot.group_probe.is_none());
        // A missing test URL should open the group editor instead of making a request.
        let global_url = paw.read(cx).probe_url.clone();
        global_url.update(cx, |input, cx| input.set_value("", window, cx));
        window.render_frame(cx);
        window.click("group-compare:Daily Proxy", cx);
        window.render_frame(cx);
        assert!(paw.read(cx).group_route_tools["Daily Proxy"].open == Some(GroupRouteField::Url));
        assert!(paw.read(cx).snapshot.group_probe.is_none());
    });
}

#[gpui_kit::test]
fn profile_forget_has_context_and_leaves_the_original_file(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("example.yaml");
    fs::write(&path, "mode: rule\\n").unwrap();
    let profile = path.clone();
    let holder = Rc::new(RefCell::new(None));
    let holder2 = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let mut preferences = Preferences::discover(false).0;
        preferences.remember(false, &profile).unwrap();
        let paw = open(
            None,
            None,
            (Page::Profiles, Locale::En),
            false,
            (preferences, None),
            window,
            cx,
        );
        *holder2.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        use gpui_kit::test::{TestEventExt, TestQueryExt};
        let more = gpui_kit::SharedString::from(format!("profile-more:{path:?}"));
        assert_eq!(
            window.find(more.clone()).label(),
            Some(
                Locale::En
                    .profile_action_label(Message::ProfileMoreActions, "example.yaml")
                    .as_str()
            )
        );
        window.click(more, cx);
        let cursor = window
            .find_by_label(Locale::En.message(Message::Forget))
            .bounds()
            .center();
        window.pointer_down(cursor, gpui_kit::MouseButton::Left, cx);
        window.pointer_up(cursor, gpui_kit::MouseButton::Left, cx);
        assert!(paw.read(cx).preferences.profiles().is_empty());
    });
    assert_eq!(fs::read_to_string(&path).unwrap(), "mode: rule\\n");
}

#[gpui_kit::test]
fn proxy_cards_keep_equal_tracks_and_expose_selected_protocol(cx: &mut TestAppContext) {
    use meow_paw::engine::controller::{Inventory, Node, Origin, Proxy};
    cx.update(gpui_kit::init);
    for locale in [Locale::En, Locale::ZhCn] {
        let holder = Rc::new(RefCell::new(None));
        let created = holder.clone();
        let (_, ui) = cx.add_window_view(move |window, cx| {
            let paw = open(
                None,
                None,
                (Page::Proxies, locale),
                false,
                (Preferences::discover(false).0, None),
                window,
                cx,
            );
            // A per-node action is intentionally absent before the user supplies
            // an HTTPS probe URL. Rendering this synthetic value makes it eligible;
            // the fixture performs no network request.
            let probe_url = paw.read(cx).probe_url.clone();
            probe_url.update(cx, |input, cx| {
                input.set_value("https://example.invalid/fixture", window, cx)
            });
            paw.update(cx, |paw, _| {
                let members = [
                    "Selected",
                    "A particularly long name that should not change its track width",
                    "Third",
                    "Tail",
                ];
                let group = Proxy {
                    kind: "Selector".into(),
                    now: Some(members[0].into()),
                    all: Some(members.into_iter().map(str::to_owned).collect()),
                    ..Proxy::default()
                };
                paw.snapshot.mode = Some(RoutingMode::Rule);
                paw.expanded_groups.insert("Fixture".into());
                paw.snapshot.inventory = Some(Arc::new(Inventory {
                    groups: [("Fixture".into(), group)].into(),
                    nodes: members
                        .into_iter()
                        .map(|name| Node {
                            name: name.into(),
                            origin: Origin::Local,
                            proxy: serde_json::from_value(serde_json::json!({
                                "type": "Socks5", "udp": true, "history": [{"delay": 27}]
                            }))
                            .unwrap(),
                        })
                        .collect(),
                    ..Inventory::default()
                }));
            });
            *created.borrow_mut() = Some(paw.clone());
            gpui_kit::base::Root::new(paw, window, cx)
        });
        let paw = holder.borrow_mut().take().unwrap();
        let px = gpui_kit::px;
        for (width, preferred, columns) in [
            (1120., None, 3),
            (760., None, 2),
            (640., None, 2),
            (520., None, 1),
            (520., Some(2), 2),
            (1120., Some(1), 1),
        ] {
            ui.simulate_resize(gpui_kit::size(px(width), px(738.)));
            ui.update(|window, cx| {
                paw.update(cx, |paw, cx| {
                    paw.preferences.set_proxy_columns(preferred).unwrap();
                    cx.notify();
                });
                window.render_frame(cx);
                let first = window.find("proxy:Fixture:0");
                assert_eq!(first.checked(), Some(true));
                assert_eq!(first.label(), Some("Selected · Socks5 · UDP"));
                assert!(window.find("proxy-selected-mark:Fixture:0").visible());
                assert!(window.try_find("proxy-selected-mark:Fixture:1").is_none());
                let first_bounds = first.bounds();
                let feedback = window.find("proxy-feedback:Fixture:0");
                assert_eq!(feedback.role(), Some(gpui_kit::Role::Label));
                assert_eq!(
                    feedback.label(),
                    Some(match locale {
                        Locale::En => "Connection history: 27 ms",
                        Locale::ZhCn => "历史延迟: 27 ms",
                    })
                );
                assert!(feedback.visible());
                let tile = window.find("proxy-tile:Fixture:0").bounds();
                let title = window.find("proxy-name:Fixture:0").bounds();
                let badges = window.find("proxy-badges:Fixture:0").bounds();
                let kind = window.find("proxy-badge-0:Fixture:0").bounds();
                let udp = window.find("proxy-badge-1:Fixture:0").bounds();
                let height = px(if columns == 1 { 40. } else { 56. });
                assert_eq!(tile.size.height, height);
                assert_eq!(title.left(), tile.left() + px(15.));
                if columns == 1 {
                    assert_eq!(title.right() + px(8.), kind.left());
                    assert!((kind.center().y - title.center().y).abs() <= px(1.));
                    let long_name = window.find("proxy-name:Fixture:1").bounds();
                    let long_badge = window.find("proxy-badge-0:Fixture:1").bounds();
                    let last_badge = window.find("proxy-badge-1:Fixture:1").bounds();
                    assert!(long_name.size.width >= px(185.));
                    assert!(long_name.right() + px(8.) <= long_badge.left());
                    assert!(last_badge.right() <= window.find("probe:Fixture:1").bounds().left());
                } else {
                    assert_eq!(title.bottom() + px(3.), badges.top());
                    assert_eq!(kind.left(), title.left());
                }
                assert_eq!(kind.size.height, px(17.));
                assert_eq!(udp.top(), kind.top());
                assert_eq!(udp.left(), kind.right() + px(4.));
                assert_eq!(feedback.bounds().right(), tile.right() - px(12.));
                assert!((feedback.bounds().center().y - tile.center().y).abs() <= px(1.));
                let long = window.find("proxy-name:Fixture:1").bounds();
                let long_metric = window.find("proxy-feedback:Fixture:1").bounds();
                assert!(long.right() < long_metric.left());
                let feedback_bounds = feedback.bounds();
                let selection_mark = window.find("proxy-selected-mark:Fixture:0").bounds();
                assert_eq!(selection_mark, tile);
                let test_button = window.find("probe:Fixture:0");
                assert_eq!(test_button.role(), Some(gpui_kit::Role::Button));
                assert!(
                    test_button
                        .label()
                        .unwrap()
                        .contains(&format!("{}: Selected", locale.message(Message::Test)))
                );
                assert!(feedback_bounds.origin.x >= test_button.bounds().origin.x);
                assert!(feedback_bounds.right() <= test_button.bounds().right());
                assert!(
                    first_bounds.origin.x + first_bounds.size.width
                        <= test_button.bounds().origin.x
                );
                let tail = window.find("proxy:Fixture:3").bounds();
                for index in 1..=3 {
                    let id = gpui_kit::SharedString::from(format!("proxy:Fixture:{index}"));
                    let next = window.find(id);
                    assert_eq!(next.checked(), Some(false));
                    assert!(
                        (next.bounds().size.width - first_bounds.size.width).abs() <= px(1.),
                        "width {width}, card {index}: {next:?} versus {first_bounds:?}",
                    );
                }
                let next_row = window
                    .find(gpui_kit::SharedString::from(format!(
                        "proxy-tile:Fixture:{columns}"
                    )))
                    .bounds();
                assert_eq!(next_row.top(), tile.top() + height + px(8.));
                assert_eq!(next_row.left(), tile.left());
                let expected_x = window
                    .find(gpui_kit::SharedString::from(format!(
                        "proxy:Fixture:{}",
                        3 % columns
                    )))
                    .bounds()
                    .origin
                    .x;
                assert!((tail.origin.x - expected_x).abs() <= px(1.));
            });
        }
    }
}

#[gpui_kit::test]
fn jump_navigation_stays_reachable_and_scrolls_only_on_activation(cx: &mut TestAppContext) {
    use meow_paw::engine::controller::{Inventory, Node, Origin, Proxy};

    cx.update(gpui_kit::init);
    let holder = Rc::new(RefCell::new(None));
    let result = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Proxies, Locale::En),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        paw.update(cx, |paw, _| {
            let large = Proxy {
                kind: "Selector".into(),
                all: Some((0..2500).map(|i| format!("Node {i}")).collect()),
                ..Proxy::default()
            };
            let small = Proxy {
                kind: "Selector".into(),
                all: Some(vec!["DIRECT".into()]),
                ..Proxy::default()
            };
            paw.snapshot.mode = Some(RoutingMode::Rule);
            paw.snapshot.inventory = Some(Arc::new(Inventory {
                nodes: (0..2500)
                    .map(|i| Node {
                        name: format!("Node {i}"),
                        origin: Origin::Local,
                        proxy: Proxy::default(),
                    })
                    .collect(),
                groups: [
                    ("Daily".into(), large.clone()),
                    ("Weekend".into(), large),
                    ("Work".into(), small),
                ]
                .into(),
                ..Inventory::default()
            }));
            paw.expanded_groups
                .extend(["Daily".into(), "Weekend".into()]);
        });
        *result.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();
    let px = gpui_kit::px;
    ui.simulate_resize(gpui_kit::size(px(1120.), px(540.)));
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        assert!(window.try_find("proxy-jump-menu").is_none());
        assert!(window.try_find("proxy:Daily:2499").is_none());
        assert!(window.try_find("proxy:Weekend:2499").is_none());
        let rail = window.find("jump-group:Work");
        assert_eq!(rail.role(), Some(gpui_kit::Role::Button));
        assert_eq!(rail.label(), Some("Jump to group: Work"));
        assert_eq!(
            window.find("jump-group:Weekend").label(),
            Some("Jump to group: Weekend")
        );
        assert!(rail.bounds().origin.x > px(1080.));
        let scroll = paw.read(cx).proxy_group_scroll.clone();
        let mut frame_times = Vec::new();
        for frame in 0..12 {
            scroll.set_offset(gpui_kit::point(px(0.), px(-(frame as f32) * 96.)));
            paw.update(cx, |_, cx| cx.notify());
            let start = std::time::Instant::now();
            window.render_frame(cx);
            frame_times.push(start.elapsed());
        }
        frame_times.sort();
        eprintln!(
            "5,000 visible-group entries, 12 scroll frames: median {:?}, max {:?}",
            frame_times[6], frame_times[11]
        );
        scroll.set_offset(gpui_kit::point(px(0.), px(0.)));
        paw.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        window.hover("jump-group:Work", cx);
        assert_eq!(
            scroll.offset().y,
            px(0.),
            "hover must not move the main pane"
        );
        let frame_start = std::time::Instant::now();
        window.click("jump-group:Daily", cx);
        window.press("tab", cx);
        window.press("tab", cx);
        assert!(window.find("jump-group:Work").focused().unwrap());
        window.press("enter", cx);
        window.simulate_next_frame(cx);
        window.render_frame(cx);
        assert!(scroll.offset().y < px(-200.));
        eprintln!(
            "5,000-member group navigation and rendered frame: {:?}",
            frame_start.elapsed()
        );
        assert!(window.try_find("proxy:Daily:0").is_none());
        assert!(
            window.find("jump-group:Work").visible(),
            "nav rail must not scroll away"
        );
        assert!(
            !paw.read(cx).expanded_groups.contains("Work"),
            "jump is not expansion"
        );
        scroll.set_offset(gpui_kit::point(px(0.), px(0.)));
        window.render_frame(cx);
    });

    ui.simulate_resize(gpui_kit::size(px(760.), px(540.)));
    ui.update(|window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("jump-group:Work").is_none());
        assert!(window.find("proxy-jump-menu").visible());
        window.click("proxy-jump-menu", cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
        window.simulate_next_frame(cx);
        window.render_frame(cx);
        assert!(paw.read(cx).proxy_group_scroll.offset().y < px(-200.));
        assert!(!paw.read(cx).expanded_groups.contains("Work"));
        let search = paw.read(cx).search.clone();
        search.update(cx, |input, cx| {
            input.set_value("no matching group", window, cx)
        });
        window.render_frame(cx);
        assert!(window.try_find("proxy-jump-menu").is_none());
    });
}

#[gpui_kit::test]
fn locating_the_selected_route_expands_its_group_and_scrolls(cx: &mut TestAppContext) {
    use meow_paw::engine::controller::{Inventory, Proxy};

    cx.update(gpui_kit::init);
    let holder = Rc::new(RefCell::new(None));
    let holder2 = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Proxies, Locale::ZhCn),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        let mut all = vec!["当前节点".to_owned()];
        all.extend((0..60).map(|i| format!("Node {i:02}")));
        all.push("当前节点".into());
        let first = Proxy {
            kind: "Selector".into(),
            now: Some("当前节点".into()),
            all: Some(all),
            ..Proxy::default()
        };
        let second = Proxy {
            all: Some(vec!["当前节点".into()]),
            ..first.clone()
        };
        paw.update(cx, |paw, _| {
            paw.snapshot.mode = Some(RoutingMode::Rule);
            paw.snapshot.inventory = Some(Arc::new(Inventory {
                groups: [("Group A".into(), first), ("Group B".into(), second)].into(),
                ..Inventory::default()
            }));
        });
        *holder2.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();
    for width in [1120., 640., 520.] {
        ui.simulate_resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(540.)));
        ui.update(|window, cx| {
            paw.update(cx, |paw, cx| {
                paw.expanded_groups.clear();
                paw.proxy_group_scroll.set_offset(Default::default());
                paw.proxy_order.insert("Group A".into(), super::ProxyOrder::Name);
                cx.notify();
            });
            window.activate_window();
            window.render_frame(cx);
            let locator = window.find("locate:Group A");
            assert_eq!(locator.role(), Some(gpui_kit::Role::Button));
            assert!(locator.label().unwrap().contains("当前节点"));
            let starting = paw.read(cx).proxy_group_scroll.offset().y;
            window.click("locate:Group A", cx);
            window.render_frame(cx);
            window.simulate_next_frame(cx);
            window.render_frame(cx);
            let paw = paw.read(cx);
            assert!(paw.expanded_groups.contains("Group A"));
            assert!(!paw.expanded_groups.contains("Group B"));
            let scrolled = paw.proxy_group_scroll.offset().y;
            assert!(window.try_find("proxy:Group A:1").is_none());
            assert!(window.try_find("proxy-sticky-group-bar").is_some());
            assert_eq!(window.find("group-compare:Group A").role(), Some(gpui_kit::Role::Button));
            let selected = window.find("proxy:Group A:0");
            let center = selected.bounds().center();
            assert_eq!(selected.checked(), Some(true));
            assert!(
                scrolled < starting && center.y > gpui_kit::px(65.)
                    && center.y < window.viewport_size().height,
                "the selected deep candidate must scroll into the visible pane: {starting:?} → {scrolled:?}, target {center:?}",
            );
            assert!(
                paw.locate_route.is_none(),
                "scroll must not repeat on refresh"
            );
        });
    }
}

#[gpui_kit::test]
fn proxy_groups_follow_mode_transitions_without_losing_selections(cx: &mut TestAppContext) {
    use meow_paw::engine::controller::{Inventory, Proxy};
    cx.update(gpui_kit::init);
    for locale in [Locale::En, Locale::ZhCn] {
        let holder = Rc::new(RefCell::new(None));
        let result = holder.clone();
        let (_, ui) = cx.add_window_view(move |window, cx| {
            let paw = open(
                None,
                None,
                (Page::Proxies, locale),
                false,
                (Preferences::discover(false).0, None),
                window,
                cx,
            );
            let group = |selected: &str, members: &[&str]| Proxy {
                kind: "Selector".into(),
                now: Some(selected.into()),
                all: Some(members.iter().map(|member| (*member).into()).collect()),
                ..Proxy::default()
            };
            paw.update(cx, |paw, _| {
                paw.snapshot.engine = EngineStatus::Running { mixed_port: 1234 };
                paw.snapshot.mode = Some(RoutingMode::Global);
                paw.snapshot.inventory = Some(Arc::new(Inventory {
                    groups: [
                        ("GLOBAL".into(), group("Work", &["Work", "DIRECT"])),
                        ("Work".into(), group("Node B", &["Node A", "Node B"])),
                    ]
                    .into(),
                    ..Inventory::default()
                }));
                paw.expanded_groups.insert("Work".into());
            });
            *result.borrow_mut() = Some(paw.clone());
            gpui_kit::base::Root::new(paw, window, cx)
        });
        let paw = holder.borrow_mut().take().unwrap();
        ui.update(|window, cx| {
            window.activate_window();
            window.render_frame(cx);
            assert!(window.try_find("proxy:GLOBAL:0").is_some());
            assert!(window.try_find("proxy:Work:1").is_some());
        });
        for mode in [
            RoutingMode::Direct,
            RoutingMode::Rule,
            RoutingMode::Direct,
            RoutingMode::Global,
        ] {
            paw.update(ui, |paw, cx| {
                paw.snapshot.mode = Some(mode);
                cx.notify();
            });
            ui.update(|window, cx| {
                window.render_frame(cx);
                assert_eq!(
                    window.try_find("proxy-direct-explanation").is_some(),
                    mode == RoutingMode::Direct
                );
                assert_eq!(
                    window.try_find("proxy:GLOBAL:0").is_some(),
                    mode == RoutingMode::Global
                );
                assert_eq!(
                    window.try_find("proxy:Work:1").is_some(),
                    mode != RoutingMode::Direct
                );
                if mode != RoutingMode::Direct {
                    assert_eq!(window.find("proxy:Work:1").checked(), Some(true));
                    assert_eq!(window.find("proxy:Work:0").checked(), Some(false));
                }
                if mode == RoutingMode::Global {
                    assert_eq!(window.find("proxy:GLOBAL:0").checked(), Some(true));
                }
                assert!(window.try_find("proxy-providers-toggle").is_some());
                assert!(window.try_find(("routing-mode", 0usize)).is_some());
                assert!(window.try_find(("routing-mode", 1usize)).is_some());
                let inventory = paw.read(cx).snapshot.inventory.as_ref().unwrap();
                assert_eq!(inventory.groups["GLOBAL"].now.as_deref(), Some("Work"));
                assert_eq!(inventory.groups["Work"].now.as_deref(), Some("Node B"));
            });
        }
        for (mode, stale, engine) in [
            (
                Some(RoutingMode::Direct),
                true,
                EngineStatus::Running { mixed_port: 1234 },
            ),
            (Some(RoutingMode::Direct), false, EngineStatus::Stopped),
            (None, false, EngineStatus::Running { mixed_port: 1234 }),
        ] {
            paw.update(ui, |paw, cx| {
                paw.snapshot.mode = mode;
                paw.snapshot.inventory_stale = stale;
                paw.snapshot.engine = engine;
                cx.notify();
            });
            ui.update(|window, cx| {
                window.render_frame(cx);
                assert!(window.try_find("proxy-direct-explanation").is_none());
                if mode.is_none() {
                    assert_eq!(window.find("proxy:Work:0").disabled(), Some(true));
                }
            });
        }
        paw.update(ui, |paw, cx| {
            paw.snapshot.engine = EngineStatus::Running { mixed_port: 1234 };
            paw.snapshot.mode = Some(RoutingMode::Direct);
            paw.snapshot.inventory_stale = false;
            paw.snapshot.applying_profile = Some("pending.yaml".into());
            cx.notify();
        });
        ui.update(|window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("proxy-direct-explanation").is_none());
            assert!(window.try_find("proxy-apply-pending").is_some());
            assert!(window.try_find("proxy:GLOBAL:0").is_none());
            assert!(window.try_find("proxy:Work:0").is_none());
        });
    }
}

fn quote(path: &Path) -> String {
    format!("'{}'", path.to_str().unwrap().replace('\'', "'\\''"))
}

fn wait_for(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !condition() {
        assert!(
            Instant::now() < deadline,
            "timed out waiting for synthetic controller"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

fn requests(dir: &Path) -> Vec<String> {
    fs::read_to_string(dir.join("requests"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

#[gpui_kit::test]
fn connection_row_fences_delayed_apply_and_pointer_closes_once(cx: &mut TestAppContext) {
    match TcpListener::bind((Ipv4Addr::LOCALHOST, 0)) {
        Ok(listener) => drop(listener),
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            eprintln!("SKIP connection row integration: loopback sockets unavailable: {error}");
            return;
        }
        Err(error) => panic!("loopback availability probe failed: {error}"),
    }
    cx.update(gpui_kit::init);
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("connection-fixture"), "").unwrap();
    let binary = dir.path().join("fake-controller");
    let script = format!(
        "#!/bin/sh\nconfig=\nwhile [ $# -gt 0 ]; do\n  case \"$1\" in\n    -t) exit 0 ;;\n    -f) shift; config=$1 ;;\n  esac\n  shift\ndone\nPAW_ROUTING_FAKE_CONFIG=\"$config\" PAW_ROUTING_FAKE_DIR={} exec {} --ignored --exact view::routing_tests::fake_controller_child\n",
        quote(dir.path()),
        quote(&std::env::current_exe().unwrap())
    );
    fs::write(&binary, script).unwrap();
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o700)).unwrap();
    let profile = dir.path().join("synthetic.yaml");
    fs::write(&profile, "mode: direct\nrules: ['MATCH,DIRECT']\n").unwrap();
    let desktop = Desktop::with_mixed_port(binary, 0).unwrap();
    desktop.start(profile.clone()).unwrap();
    wait_for(|| {
        desktop
            .snapshot()
            .connections
            .as_ref()
            .is_some_and(|rows| !rows.is_empty())
    });
    let snapshot = desktop.snapshot();
    let old_epoch = snapshot.probe_epoch;
    let holder = Rc::new(RefCell::new(None));
    let out = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Connections, Locale::En),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        paw.update(cx, |paw, _| {
            paw.desktop = Some(desktop);
            paw.snapshot = snapshot;
        });
        *out.borrow_mut() = Some(paw.clone());
        let rows = cx.new(|_| Connections(paw));
        gpui_kit::base::Root::new(rows, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        assert_eq!(
            window.find("connection-close:row-id").label(),
            Some("Close connection: example.invalid:443")
        );
    });
    paw.update(ui, |paw, _| {
        paw.desktop
            .as_ref()
            .unwrap()
            .apply_profile(profile)
            .unwrap()
    });
    wait_for(|| {
        requests(dir.path())
            .iter()
            .any(|line| line == "PUT /configs")
    });
    ui.update(|window, cx| {
        window.click("connection-close:row-id", cx);
        assert!(
            paw.read(cx)
                .error
                .as_deref()
                .is_some_and(|error| error.contains("session changed"))
        );
    });
    assert!(
        requests(dir.path())
            .iter()
            .all(|line| !line.starts_with("DELETE "))
    );
    fs::write(dir.path().join("release-apply"), "").unwrap();
    wait_for(|| {
        ui.update(|_, cx| {
            let snapshot = paw.read(cx).desktop.as_ref().unwrap().snapshot();
            snapshot.probe_epoch != old_epoch
                && snapshot.applying_profile.is_none()
                && snapshot
                    .connections
                    .as_ref()
                    .is_some_and(|rows| rows.iter().any(|row| row.id == "row-id"))
        })
    });
    ui.update(|window, cx| {
        window.click("connection-close:row-id", cx);
        assert!(
            paw.read(cx)
                .error
                .as_deref()
                .is_some_and(|error| error.contains("session changed"))
        );
    });
    assert!(
        requests(dir.path())
            .iter()
            .all(|line| !line.starts_with("DELETE "))
    );
    paw.update(ui, |paw, cx| {
        paw.snapshot = paw.desktop.as_ref().unwrap().snapshot();
        cx.notify();
    });
    ui.update(|window, cx| {
        window.render_frame(cx);
        window.click("connection-close:row-id", cx);
    });
    wait_for(|| {
        requests(dir.path())
            .iter()
            .any(|line| line == "DELETE /connections/row-id")
    });
    paw.update(ui, |paw, _| drop(paw.desktop.take()));
    assert_eq!(
        requests(dir.path())
            .iter()
            .filter(|line| line.starts_with("DELETE "))
            .collect::<Vec<_>>(),
        ["DELETE /connections/row-id"]
    );
}

#[gpui_kit::test]
fn routing_segments_are_focusable_and_inert_without_a_controller(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    for locale in [Locale::En, Locale::ZhCn] {
        let holder = Rc::new(RefCell::new(None));
        let holder2 = holder.clone();
        let (_, ui) = cx.add_window_view(move |window, cx| {
            let paw = open(
                None,
                None,
                (Page::Proxies, locale),
                false,
                (Preferences::discover(false).0, None),
                window,
                cx,
            );
            paw.update(cx, |paw, _| {
                paw.snapshot.engine = EngineStatus::Running { mixed_port: 7898 };
                paw.snapshot.mode = Some(RoutingMode::Direct);
                paw.error = Some("sentinel".into());
            });
            *holder2.borrow_mut() = Some(paw.clone());
            let header = cx.new(|_| Header(paw));
            gpui_kit::base::Root::new(header, window, cx)
        });
        let paw = holder.borrow_mut().take().unwrap();
        ui.update(|window, _| window.activate_window());
        ui.update(|window, cx| {
            window.render_frame(cx);
            for (index, message) in [Message::ModeRule, Message::ModeGlobal, Message::ModeDirect]
                .into_iter()
                .enumerate()
            {
                let segment = window.find(("routing-mode", index));
                assert_eq!(segment.role(), Some(gpui_kit::Role::Button));
                assert_eq!(segment.checked(), Some(index == 2));
                let label = segment.label().unwrap();
                assert!(label.contains(locale.message(message)));
                assert_eq!(
                    label.contains(locale.message(Message::ActiveTab)),
                    index == 2
                );
            }
        });
        let mut focuses = Vec::new();
        for _ in 0..3 {
            ui.update(|window, cx| {
                window.press("tab", cx);
                focuses.push(window.focused(cx).unwrap());
            });
        }
        assert_ne!(focuses[0], focuses[1]);
        assert_ne!(focuses[0], focuses[2]);
        assert_ne!(focuses[1], focuses[2]);
        ui.update(|window, cx| {
            window.press("enter", cx);
            window.press("space", cx);
            window.click(("routing-mode", 2usize), cx);
        });
        ui.update(|_, cx| assert_eq!(paw.read(cx).error.as_deref(), Some("sentinel")));
        for (index, key) in [(1usize, "space"), (0, "enter")] {
            ui.update(|window, cx| {
                window.press("shift-tab", cx);
                assert_eq!(window.focused(cx).as_ref(), Some(&focuses[index]));
                window.press(key, cx);
            });
            ui.update(|_, cx| assert_eq!(paw.read(cx).error.as_deref(), Some("sentinel")));
        }
        ui.update(|window, cx| window.click(("routing-mode", 0usize), cx));
        ui.update(|_, cx| assert_eq!(paw.read(cx).error.as_deref(), Some("sentinel")));
    }
}

#[gpui_kit::test]
fn routing_keyboard_activates_once_and_selected_segments_are_inert(cx: &mut TestAppContext) {
    match TcpListener::bind((Ipv4Addr::LOCALHOST, 0)) {
        Ok(listener) => drop(listener),
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            eprintln!(
                "SKIP synthetic controller integration: loopback sockets unavailable: {error}"
            );
            return;
        }
        Err(error) => panic!("loopback availability probe failed: {error}"),
    }
    cx.update(gpui_kit::init);
    for (key, target_tabs, target, locale) in [
        ("enter", 1, RoutingMode::Rule, Locale::En),
        ("space", 2, RoutingMode::Global, Locale::ZhCn),
        ("click", 1, RoutingMode::Rule, Locale::En),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let executable = std::env::current_exe().unwrap();
        let binary = dir.path().join("fake-controller");
        let script = format!(
            "#!/bin/sh\nconfig=\nwhile [ $# -gt 0 ]; do\n  case \"$1\" in\n    -t) exit 0 ;;\n    -f) shift; config=$1 ;;\n  esac\n  shift\ndone\nPAW_ROUTING_FAKE_CONFIG=\"$config\" PAW_ROUTING_FAKE_DIR={} exec {} --ignored --exact view::routing_tests::fake_controller_child\n",
            quote(dir.path()),
            quote(&executable)
        );
        fs::write(&binary, script).unwrap();
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o700)).unwrap();
        let profile = dir.path().join("synthetic.yaml");
        fs::write(&profile, "mode: direct\nrules: ['MATCH,DIRECT']\n").unwrap();
        let desktop = Desktop::with_mixed_port(binary, 0).unwrap();
        desktop.start(profile).unwrap();
        wait_for(|| {
            let snapshot = desktop.snapshot();
            assert!(
                !matches!(snapshot.engine, EngineStatus::Error(_)),
                "{snapshot:?}"
            );
            super::home_dashboard::mode_receipt(&snapshot)
                .is_some_and(|(_, _, mode)| mode == RoutingMode::Direct)
        });
        let snapshot = desktop.snapshot();
        let holder = Rc::new(RefCell::new(None));
        let holder2 = holder.clone();
        let (_, ui) = cx.add_window_view(move |window, cx| {
            let paw = open(
                None,
                None,
                (Page::Proxies, locale),
                false,
                (Preferences::discover(false).0, None),
                window,
                cx,
            );
            paw.update(cx, |paw, _| {
                paw.desktop = Some(desktop);
                paw.snapshot = snapshot;
            });
            *holder2.borrow_mut() = Some(paw.clone());
            let header = cx.new(|_| Header(paw));
            gpui_kit::base::Root::new(header, window, cx)
        });
        let paw = holder.borrow_mut().take().unwrap();
        ui.update(|window, _| window.activate_window());
        ui.run_until_parked();
        ui.update(|window, cx| {
            window.render_frame(cx);
            for (index, mode_message) in
                [Message::ModeRule, Message::ModeGlobal, Message::ModeDirect]
                    .into_iter()
                    .enumerate()
            {
                let segment = window.find(("routing-mode", index));
                assert_eq!(segment.role(), Some(gpui_kit::Role::Button));
                assert_eq!(segment.checked(), Some(index == 2));
                assert!(
                    segment
                        .label()
                        .unwrap()
                        .contains(locale.message(mode_message))
                );
                assert_eq!(
                    segment
                        .label()
                        .unwrap()
                        .contains(locale.message(Message::ActiveTab)),
                    index == 2
                );
            }
        });
        // Establish the actual three separate stops, including the current segment.
        let mut focuses = Vec::new();
        for _ in 0..3 {
            ui.update(|window, cx| {
                window.press("tab", cx);
                focuses.push(window.focused(cx).unwrap());
            });
        }
        assert_ne!(focuses[0], focuses[1]);
        assert_ne!(focuses[0], focuses[2]);
        assert_ne!(focuses[1], focuses[2]);
        // Direct is selected. Both native keyboard activations must do nothing.
        ui.update(|window, cx| {
            window.press("enter", cx);
            window.press("space", cx);
        });
        assert!(
            requests(dir.path())
                .iter()
                .all(|line| !line.starts_with("PATCH "))
        );
        // Return to the requested target using normal reverse Tab traversal.
        for _ in target_tabs..3 {
            ui.update(|window, cx| window.press("shift-tab", cx));
        }
        ui.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(window.focused(cx).as_ref(), Some(&focuses[target_tabs - 1]));
        });
        if key == "click" {
            ui.update(|window, cx| window.click(("routing-mode", target_tabs - 1), cx));
        } else {
            ui.update(|window, cx| window.press(key, cx));
        }
        wait_for(|| {
            ui.update(|_, cx| {
                super::home_dashboard::mode_receipt(
                    &paw.read(cx).desktop.as_ref().unwrap().snapshot(),
                )
                .is_some_and(|(_, _, mode)| mode == target)
            })
        });
        paw.update(ui, |paw, cx| {
            paw.snapshot = paw.desktop.as_ref().unwrap().snapshot();
            cx.notify();
        });
        ui.update(|window, cx| {
            window.render_frame(cx);
            let segment = window.find(("routing-mode", target_tabs - 1));
            assert_eq!(segment.checked(), Some(true));
            assert!(
                segment
                    .label()
                    .unwrap()
                    .contains(locale.message(Message::ActiveTab))
            );
        });
        ui.update(|window, cx| {
            window.press("enter", cx);
            window.press("space", cx);
            window.render_frame(cx);
            window.click(("routing-mode", target_tabs - 1), cx);
        });
        // Wait for the worker to process any accidental duplicate commands.
        thread::sleep(Duration::from_millis(300));
        paw.update(ui, |paw, _| drop(paw.desktop.take()));
        let writes: Vec<_> = requests(dir.path())
            .into_iter()
            .filter(|line| {
                line.starts_with("PATCH ")
                    || line.starts_with("PUT ")
                    || line.starts_with("DELETE ")
            })
            .collect();
        let expected = match target {
            RoutingMode::Rule => "rule",
            RoutingMode::Global => "global",
            RoutingMode::Direct => unreachable!(),
        };
        assert_eq!(writes, [format!("PATCH /configs {expected}")]);
    }
}

#[test]
#[ignore = "test-owned synthetic controller child"]
fn fake_controller_child() {
    let Some(config) = std::env::var_os("PAW_ROUTING_FAKE_CONFIG") else {
        return;
    };
    let dir = PathBuf::from(std::env::var_os("PAW_ROUTING_FAKE_DIR").unwrap());
    let config: serde_json::Value =
        serde_saphyr::from_str(&fs::read_to_string(config).unwrap()).unwrap();
    let address: SocketAddr = config["external-controller"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!(address.ip().is_loopback());
    assert_eq!(config["allow-lan"], false);
    assert_eq!(config["tun"]["enable"], false);
    assert!(
        config
            .get("dns")
            .and_then(|dns| dns.get("listen"))
            .is_none()
    );
    assert_eq!(config["mode"], "direct");
    assert_eq!(config["rules"], serde_json::json!(["MATCH,DIRECT"]));
    let listener = TcpListener::bind(address).unwrap();
    let mixed = TcpListener::bind((
        Ipv4Addr::LOCALHOST,
        config["mixed-port"].as_u64().unwrap() as u16,
    ))
    .unwrap();
    thread::spawn(move || {
        for connection in mixed.incoming() {
            drop(connection.unwrap());
        }
    });
    let secret = config["secret"].as_str().unwrap().to_owned();
    let state = Arc::new(Mutex::new(
        if dir.join("proxy-actions-fixture").exists() {
            "rule"
        } else {
            "direct"
        }
        .to_owned(),
    ));
    let selected = Arc::new(Mutex::new("Alpha".to_owned()));
    let log = Arc::new(Mutex::new(()));
    for connection in listener.incoming() {
        let (stream, secret, dir, state, selected, log) = (
            connection.unwrap(),
            secret.clone(),
            dir.clone(),
            state.clone(),
            selected.clone(),
            log.clone(),
        );
        thread::spawn(move || serve(stream, &secret, &dir, &state, &selected, &log));
    }
}

fn serve(
    mut stream: TcpStream,
    secret: &str,
    dir: &Path,
    state: &Mutex<String>,
    selected: &Mutex<String>,
    log: &Mutex<()>,
) {
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut reader = BufReader::new(&mut stream);
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let request = line.trim_end().to_owned();
    let mut authorized = false;
    let mut length = 0;
    loop {
        line.clear();
        if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
            break;
        }
        authorized |= line
            .trim()
            .eq_ignore_ascii_case(&format!("authorization: Bearer {secret}"));
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap();
        }
    }
    assert!(authorized, "{request}");
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    let method = request.split_whitespace().next().unwrap();
    let path = request.split_whitespace().nth(1).unwrap();
    let proxy_fixture = dir.join("proxy-actions-fixture").exists();
    let mode = if method == "PATCH" && path == "/configs" {
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body.as_object().unwrap().len(), 1);
        let mode = body["mode"].as_str().unwrap().to_owned();
        *state.lock().unwrap() = mode.clone();
        format!(" {mode}")
    } else if proxy_fixture && method == "PUT" && path == "/proxies/Fixture" {
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body, serde_json::json!({"name": "Beta"}));
        *selected.lock().unwrap() = "Beta".into();
        " Beta".into()
    } else {
        String::new()
    };
    {
        let _guard = log.lock().unwrap();
        writeln!(
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join("requests"))
                .unwrap(),
            "{method} {path}{mode}"
        )
        .unwrap();
    }
    let (status, body) = if method == "PUT"
        && path == "/configs"
        && dir.join("connection-fixture").exists()
    {
        wait_for(|| dir.join("release-apply").exists());
        ("204 No Content", String::new())
    } else if method == "PATCH" && path == "/configs" {
        ("204 No Content", String::new())
    } else if path == "/" {
        ("200 OK", r#"{"hello":"meow"}"#.to_owned())
    } else if path == "/configs" {
        (
            "200 OK",
            serde_json::json!({"mode": *state.lock().unwrap()}).to_string(),
        )
    } else if proxy_fixture && method == "PUT" && path == "/proxies/Fixture" {
        ("204 No Content", String::new())
    } else if proxy_fixture && method == "GET" && path.starts_with("/proxies/Beta/delay?") {
        ("200 OK", r#"{"delay":27}"#.to_owned())
    } else if path == "/proxies" {
        let body = if proxy_fixture {
            serde_json::json!({"proxies": {
                "Fixture": {"type":"Selector","now":*selected.lock().unwrap(),"all":["Alpha","Beta"]},
                "Alpha": {"type":"Socks5"}, "Beta": {"type":"Socks5"}
            }}).to_string()
        } else {
            r#"{"proxies":{}}"#.to_owned()
        };
        ("200 OK", body)
    } else if path == "/rules" {
        (
            "200 OK",
            r#"{"rules":[{"type":"Match","payload":"","proxy":"DIRECT"}]}"#.to_owned(),
        )
    } else if matches!(path, "/providers/rules" | "/providers/proxies") {
        ("200 OK", r#"{"providers":{}}"#.to_owned())
    } else if method == "DELETE" && path == "/connections/row-id" {
        ("204 No Content", String::new())
    } else if path == "/connections" {
        let body = if dir.join("connection-fixture").exists() {
            r#"{"connections":[{"id":"row-id","metadata":{"host":"example.invalid","destinationPort":"443"}}]}"#
        } else {
            r#"{"connections":[]}"#
        };
        ("200 OK", body.to_owned())
    } else if path == "/traffic" {
        ("200 OK", r#"{"up":0,"down":0}"#.to_owned())
    } else {
        ("404 Not Found", "{}".to_owned())
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
}

#[gpui_kit::test]
fn proxy_tile_click_dispatches_exactly_one_action(cx: &mut TestAppContext) {
    use meow_paw::{
        app::{ProxyProbeStatus, ProxyProbeTarget, parse_probe_url},
        engine::controller::Origin,
    };

    cx.update(gpui_kit::init);
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("proxy-actions-fixture"), "").unwrap();
    let binary = dir.path().join("fake-controller");
    let script = format!(
        "#!/bin/sh\nconfig=\nwhile [ $# -gt 0 ]; do\n  case \"$1\" in\n    -t) exit 0 ;;\n    -f) shift; config=$1 ;;\n  esac\n  shift\ndone\nPAW_ROUTING_FAKE_CONFIG=\"$config\" PAW_ROUTING_FAKE_DIR={} exec {} --ignored --exact view::routing_tests::fake_controller_child\n",
        quote(dir.path()),
        quote(&std::env::current_exe().unwrap())
    );
    fs::write(&binary, script).unwrap();
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o700)).unwrap();
    let profile = dir.path().join("synthetic.yaml");
    fs::write(&profile, "mode: direct\nrules: ['MATCH,DIRECT']\n").unwrap();
    let desktop = Desktop::with_mixed_port(binary, 0).unwrap();
    desktop.start(profile).unwrap();
    let is_selected = |snapshot: &meow_paw::app::Snapshot, expected: &str| {
        snapshot
            .inventory
            .as_ref()
            .and_then(|inventory| inventory.groups.get("Fixture"))
            .and_then(|group| group.now.as_deref())
            == Some(expected)
    };
    wait_for(|| {
        let snapshot = desktop.snapshot();
        assert!(
            !matches!(snapshot.engine, EngineStatus::Error(_)),
            "{snapshot:?}"
        );
        snapshot.mode == Some(RoutingMode::Rule) && is_selected(&snapshot, "Alpha")
    });

    const URL: &str = "https://example.invalid/fixture";
    let snapshot = desktop.snapshot();
    let holder = Rc::new(RefCell::new(None));
    let capture = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Proxies, Locale::En),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        let probe_url = paw.read(cx).probe_url.clone();
        probe_url.update(cx, |input, cx| input.set_value(URL, window, cx));
        paw.update(cx, |paw, _| {
            paw.desktop = Some(desktop);
            paw.snapshot = snapshot;
            paw.expanded_groups.insert("Fixture".into());
        });
        *capture.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();
    ui.simulate_resize(gpui_kit::size(gpui_kit::px(760.), gpui_kit::px(738.)));
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        window.click("probe:Fixture:1", cx);
    });
    let assert_requests = |expected_selects| {
        let requests = requests(dir.path());
        let delay: Vec<_> = requests
            .iter()
            .filter(|line| {
                line.starts_with("GET /")
                    && (line.contains("/delay?") || line.contains("/healthcheck?"))
            })
            .collect();
        assert_eq!(delay.len(), 1, "unexpected probe receipts: {delay:?}");
        assert!(
            delay[0].starts_with("GET /proxies/Beta/delay?"),
            "{delay:?}"
        );
        let selections: Vec<_> = requests
            .iter()
            .filter(|line| line.starts_with("PUT /proxies/"))
            .collect();
        assert_eq!(selections.len(), expected_selects, "{selections:?}");
        for selection in selections {
            assert_eq!(selection, "PUT /proxies/Fixture Beta");
        }
    };
    ui.update(|_, cx| {
        let desktop = paw.read(cx).desktop.as_ref().unwrap();
        let url = parse_probe_url(URL).unwrap();
        let target = ProxyProbeTarget {
            name: "Beta".into(),
            origin: Origin::Local,
        };
        wait_for(|| {
            desktop.snapshot().probes.status(&url, &target) == Some(ProxyProbeStatus::Measured(27))
        });
        assert!(is_selected(&desktop.snapshot(), "Alpha"));
        assert_requests(0);
    });
    paw.update(ui, |paw, cx| {
        paw.snapshot = paw.desktop.as_ref().unwrap().snapshot();
        cx.notify();
    });
    ui.update(|window, cx| {
        window.render_frame(cx);
        window.click("proxy:Fixture:1", cx);
    });
    ui.update(|_, cx| {
        let desktop = paw.read(cx).desktop.as_ref().unwrap();
        wait_for(|| is_selected(&desktop.snapshot(), "Beta"));
        assert_requests(1);
        desktop.stop();
        wait_for(|| matches!(desktop.snapshot().engine, EngineStatus::Stopped));
    });
}

struct SecondaryAction(Rc<RefCell<usize>>);

impl Render for SecondaryAction {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let activations = self.0.clone();
        div().size_full().tab_group().child(
            super::semantic_secondary_button(crate::view::LIGHT, "secondary-action", "本地操作")
                .on_click(move |_, _, _| *activations.borrow_mut() += 1),
        )
    }
}

#[gpui_kit::test]
fn secondary_action_is_named_and_activates_with_tab_enter_and_space(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let activations = Rc::new(RefCell::new(0));
    let counter = activations.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let controls = cx.new(|_| SecondaryAction(counter));
        gpui_kit::base::Root::new(controls, window, cx)
    });
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        let button = window.find("secondary-action");
        assert_eq!(button.role(), Some(gpui_kit::Role::Button));
        assert_eq!(button.label(), Some("本地操作"));
        window.press("tab", cx);
        assert!(window.focused(cx).is_some());
        window.press("enter", cx);
        window.press("space", cx);
    });
    assert_eq!(*activations.borrow(), 2);
}

#[gpui_kit::test]
fn profile_file_picker_and_pending_rule_read_publish_native_semantics(cx: &mut TestAppContext) {
    use gpui_kit::test::TestQueryExt;

    cx.update(gpui_kit::init);
    let holder = Rc::new(RefCell::new(None));
    let result = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Profiles, Locale::ZhCn),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        *result.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        let sources = window.find("profiles-new");
        assert_eq!(sources.role(), Some(gpui_kit::Role::Button));
        window.click("profiles-new", cx);
        let attach = window.find_by_label(Locale::ZhCn.message(Message::AttachLocalYaml));
        assert!(attach.visible());
        window.press("escape", cx);
    });
    ui.run_until_parked();
    ui.executor().advance_clock(Duration::from_millis(250));
    ui.update(|window, cx| {
        paw.update(cx, |paw, cx| {
            paw.page = Page::Rules;
            paw.snapshot.engine = EngineStatus::Running { mixed_port: 7898 };
            paw.snapshot.rule_providers = Some(Default::default());
            cx.notify();
        });
        window.render_frame(cx);
        window.click("rule-providers", cx);
        window.render_frame(cx);
        let ready = window.find("read-rule-sets");
        assert_eq!(ready.role(), Some(gpui_kit::Role::Button));
        assert_ne!(ready.disabled(), Some(true));
        let focus = paw.read(cx).rule_sets_read_focus.clone();
        focus.focus(window, cx);
        window.render_frame(cx);
        assert!(focus.is_focused(window));

        paw.update(cx, |paw, cx| {
            paw.snapshot.rule_provider_pending = true;
            cx.notify();
        });
        window.render_frame(cx);
        let pending = window.find("read-rule-sets");
        assert_eq!(pending.disabled(), Some(true));
        assert_eq!(
            pending.label(),
            Some(Locale::ZhCn.message(Message::ReadingRuleSets))
        );
        window.press("enter", cx);
        assert!(!paw.read(cx).rule_sets_read_failed);
        window.press("shift-tab", cx);
        assert!(!focus.is_focused(window));
    });
}

#[gpui_kit::test]
fn settings_lists_the_proxy_under_system_even_when_unavailable(cx: &mut TestAppContext) {
    use gpui_kit::{px, size};

    cx.update(gpui_kit::init);
    let (_, ui) = cx.add_window_view(|window, cx| {
        let paw = open(
            None,
            None,
            (Page::Settings, Locale::En),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        paw.update(cx, |paw, _| paw.desktop = None);
        gpui_kit::base::Root::new(paw, window, cx)
    });
    for width in [1120., 760.] {
        ui.simulate_resize(size(px(width), px(738.)));
        ui.update(|window, cx| {
            window.activate_window();
            window.render_frame(cx);
            let system = window.find("settings-system-card").bounds();
            let proxy = window.find("settings-system-proxy");
            assert!(proxy.visible());
            let proxy = proxy.bounds();
            assert!(proxy.origin.x >= system.origin.x);
            assert!(proxy.origin.x + proxy.size.width <= system.origin.x + system.size.width);
            assert!(proxy.origin.y > system.origin.y);
            assert!(proxy.origin.y + proxy.size.height < system.origin.y + system.size.height);
            assert!(window.try_find("managed-system-proxy-action").is_none());
        });
    }
}

#[gpui_kit::test]
fn selected_log_body_copies_original_whitespace_and_literal_markup(cx: &mut TestAppContext) {
    use meow_paw::{app::LogSnapshot, engine::controller::LogEntry};

    let message = "  <tag> 猫  word\tword\n    second line  ";
    cx.update(gpui_kit::init);
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Logs, Locale::En),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        paw.update(cx, |paw, cx| {
            paw.snapshot.engine = EngineStatus::Running { mixed_port: 7898 };
            paw.snapshot.logs = Some(Default::default());
            paw.log_review.toggle_pause(|| LogSnapshot {
                entries: vec![LogEntry {
                    time: "12:30:45".into(),
                    level: "warn".into(),
                    message: message.into(),
                }],
                total_pushed: 1,
                clear_generation: 0,
            });
            paw.log_filter
                .update(cx, |input, cx| input.set_value("word", window, cx));
        });
        gpui_kit::base::Root::new(paw, window, cx)
    });
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        let body = window.find(("log-entry-message", 0usize)).bounds();
        let start = body.origin + gpui_kit::point(gpui_kit::px(1.), gpui_kit::px(8.));
        let end = body.origin
            + gpui_kit::point(
                body.size.width - gpui_kit::px(1.),
                body.size.height - gpui_kit::px(2.),
            );
        window.drag(start, end, cx);
        window.press("ctrl-c", cx);
        assert_eq!(
            cx.read_from_clipboard()
                .and_then(|item| item.text())
                .as_deref(),
            Some(message),
        );
    });
}

#[gpui_kit::test]
fn session_entry_reads_rules_even_when_provider_dialog_is_open(cx: &mut TestAppContext) {
    match TcpListener::bind((Ipv4Addr::LOCALHOST, 0)) {
        Ok(listener) => drop(listener),
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => return,
        Err(error) => panic!("loopback availability probe failed: {error}"),
    }
    cx.update(gpui_kit::init);
    let fixture = tempfile::tempdir().unwrap();
    let binary = fixture.path().join("fake-controller");
    let profile = fixture.path().join("synthetic.yaml");
    let script = format!(
        "#!/bin/sh\nconfig=\nwhile [ $# -gt 0 ]; do\n  case \"$1\" in\n    -t) exit 0 ;;\n    -f) shift; config=$1 ;;\n  esac\n  shift\ndone\nPAW_ROUTING_FAKE_CONFIG=\"$config\" PAW_ROUTING_FAKE_DIR={} exec {} --ignored --exact view::routing_tests::fake_controller_child\n",
        quote(fixture.path()),
        quote(&std::env::current_exe().unwrap()),
    );
    fs::write(&binary, script).unwrap();
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(&profile, "mode: direct\nrules: ['MATCH,DIRECT']\n").unwrap();
    let desktop = Desktop::with_mixed_port(binary, 0).unwrap();
    desktop.start(profile).unwrap();
    wait_for(|| matches!(desktop.snapshot().engine, EngineStatus::Running { .. }));

    let (_, _ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Rules, Locale::En),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        paw.update(cx, |paw, _| {
            paw.desktop = Some(desktop);
            paw.rule_sets_open = true;
            assert!(paw.refresh());
        });
        gpui_kit::base::Root::new(paw, window, cx)
    });
    wait_for(|| {
        let got = requests(fixture.path());
        got.iter().any(|line| line == "GET /rules")
            && got.iter().any(|line| line == "GET /providers/rules")
    });
}

#[gpui_kit::test]
fn rebind_drops_rule_provider_window_state_and_restores_search_shortcut(cx: &mut TestAppContext) {
    use meow_paw::engine::controller::Rule;

    cx.update(gpui_kit::init);
    let fixture = Rc::new(RefCell::new(None));
    let capture = fixture.clone();
    let (_, original) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Rules, Locale::En),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        paw.update(cx, |paw, _| {
            paw.snapshot.engine = EngineStatus::Running { mixed_port: 7898 };
            paw.snapshot.rules = Some(
                vec![Rule {
                    kind: "Match".into(),
                    payload: String::new(),
                    proxy: "DIRECT".into(),
                }]
                .into(),
            );
        });
        capture.replace(Some(paw.clone()));
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = fixture.take().unwrap();
    original.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        window.click("rule-providers", cx);
        assert!(paw.read(cx).rule_sets_open);
        assert!(window.find("rule-providers-dialog").visible());
        window.remove_window();
    });
    let reopened_paw = paw.clone();
    let (_, reopened) = cx.add_window_view(move |window, cx| {
        super::rebind_window(&reopened_paw, window, cx);
        gpui_kit::base::Root::new(reopened_paw, window, cx)
    });
    reopened.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        assert!(!paw.read(cx).rule_sets_open);
        assert!(!paw.read(cx).rule_sets_read_failed);
        assert!(window.try_find("rule-providers-dialog").is_none());
        window.press("ctrl-f", cx);
        assert!(paw.read(cx).rule_filter.focus_handle(cx).is_focused(window));
    });
}

#[gpui_kit::test]
fn logs_give_wrapped_messages_the_full_narrow_row(cx: &mut TestAppContext) {
    use gpui_kit::{px, size};
    use meow_paw::engine::controller::LogEntry;

    cx.update(gpui_kit::init);
    let holder = Rc::new(RefCell::new(None));
    let result = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Logs, Locale::En),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        paw.update(cx, |paw, _| {
            paw.snapshot.engine = EngineStatus::Running { mixed_port: 7898 };
            paw.snapshot.logs = Some(Default::default());
            paw.log_review.toggle_pause(|| meow_paw::app::LogSnapshot {
                entries: vec![LogEntry {
                    time: "12:30:45".into(),
                    level: "warn".into(),
                    message: "A synthetic diagnostic message with enough words to wrap in the log viewport. ".repeat(7),
                }],
                total_pushed: 1,
                clear_generation: 0,
            });
        });
        *result.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();
    ui.update(|window, cx| {
        let input = paw.read(cx).log_filter.clone();
        input.update(cx, |input, cx| input.set_value("DIAGNOSTIC", window, cx));
    });
    for width in [1120., 760., 640.] {
        ui.simulate_resize(size(px(width), px(738.)));
        ui.update(|window, cx| {
            window.render_frame(cx);
            let metadata = window.find(("log-entry-metadata", 0usize)).bounds();
            let message = window.find(("log-entry-message", 0usize)).bounds();
            assert!(message.origin.x + message.size.width <= px(width));
            assert!(message.size.height > px(24.), "{width}px: {message:?}");
            assert_eq!(metadata.origin.y, message.origin.y);
            assert!(metadata.origin.x + metadata.size.width <= message.origin.x);
        });
    }
    ui.update(|window, cx| {
        let input = paw.read(cx).log_filter.clone();
        input.update(cx, |input, cx| {
            input.set_value("no such diagnostic", window, cx)
        });
        window.render_frame(cx);
        assert!(window.try_find(("log-entry-message", 0usize)).is_none());
    });
}

#[gpui_kit::test]
fn logs_keep_reading_position_and_both_jump_buttons_rejoin_latest(cx: &mut TestAppContext) {
    use gpui_kit::{ListOffset, px, size};
    use meow_paw::{app::LogSnapshot, engine::controller::LogEntry};

    let snapshot = |newest: u64| LogSnapshot {
        entries: (newest - 99..=newest)
            .rev()
            .map(|id| LogEntry {
                time: "12:30".into(),
                level: if id % 2 == 0 { "info" } else { "warn" }.into(),
                message: "A repeated message with identical text".into(),
            })
            .collect(),
        total_pushed: newest,
        clear_generation: 0,
    };
    cx.update(gpui_kit::init);
    let holder = Rc::new(RefCell::new(None));
    let result = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Logs, Locale::En),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        paw.update(cx, |paw, _| {
            paw.desktop = None;
            paw.snapshot.engine = EngineStatus::Running { mixed_port: 7898 };
            paw.snapshot.logs = Some(Default::default());
            paw.log_level = super::LogLevelFilter::Warn;
            paw.log_review.paused = Some(snapshot(100));
        });
        *result.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();
    ui.simulate_resize(size(px(1120.), px(600.)));
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        let state = paw.read(cx).logs_list_state.clone();
        let middle = ListOffset {
            item_ix: 16,
            offset_in_item: px(3.),
        };
        state.scroll_to(middle);
        paw.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        let anchor = paw.read(cx).logs_visible_ids[state.logical_scroll_top().item_ix];
        paw.update(cx, |paw, cx| {
            paw.log_review.paused = Some(snapshot(104));
            cx.notify();
        });
        window.render_frame(cx);
        assert_eq!(
            paw.read(cx).logs_visible_ids[state.logical_scroll_top().item_ix],
            anchor
        );
        assert_eq!(state.logical_scroll_top().offset_in_item, px(3.));
        window.click("page-scroll-top", cx);
        window.render_frame(cx);
        assert_eq!(state.logical_scroll_top().item_ix, 0);

        window.click("log-order", cx);
        window.render_frame(cx);
        assert!(state.is_following_tail());
        state.scroll_to(middle);
        paw.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        assert!(!state.is_following_tail());
        window.click("logs-jump-latest", cx);
        window.render_frame(cx);
        assert!(state.is_following_tail());

        state.scroll_by(px(-10.));
        paw.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        assert!(!state.is_following_tail());
        paw.update(cx, |paw, cx| {
            paw.log_review.paused = Some(snapshot(106));
            cx.notify();
        });
        window.render_frame(cx);
        assert!(state.is_following_tail());
    });
}

#[gpui_kit::test]
fn logs_severity_and_search_share_a_responsive_filter_row(cx: &mut TestAppContext) {
    use super::LogLevelFilter;
    use gpui_kit::{
        MouseButton, px, size,
        test::{TestEventExt, TestQueryExt},
    };

    cx.update(gpui_kit::init);
    let holder = Rc::new(RefCell::new(None));
    let result = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Logs, Locale::En),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        paw.update(cx, |paw, _| {
            paw.snapshot.engine = EngineStatus::Running { mixed_port: 7898 };
            paw.snapshot.logs = Some(Default::default());
        });
        *result.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();
    for (width, level) in [
        (1120., LogLevelFilter::Error),
        (760., LogLevelFilter::All),
        (640., LogLevelFilter::Error),
        (520., LogLevelFilter::All),
    ] {
        ui.run_until_parked();
        ui.executor().advance_clock(Duration::from_millis(250));
        ui.simulate_resize(size(px(width), px(738.)));
        ui.update(|window, cx| {
            window.activate_window();
            window.render_frame(cx);

            let error = window.find("log-level-menu").bounds();
            let filter = window.find("logs-filter-field").bounds();
            assert!(filter.size.width >= px(130.), "{width}px: {filter:?}");
            assert!(
                error.origin.x + error.size.width <= filter.origin.x,
                "{width}px: {error:?} {filter:?}"
            );
            assert!(error.origin.y <= filter.origin.y + px(6.));
            assert!(filter.origin.y <= error.origin.y + px(6.));

            let input = paw.read(cx).log_filter.clone();
            window.press("ctrl-f", cx);
            window.render_frame(cx);
            assert!(input.focus_handle(cx).is_focused(window));
            input.update(cx, |input, cx| input.set_value("owned-marker", window, cx));
            window.click("log-level-menu", cx);
            let option = window
                .find_by_label(Locale::En.message(level.label()))
                .bounds()
                .center();
            window.pointer_down(option, MouseButton::Left, cx);
            window.pointer_up(option, MouseButton::Left, cx);
            window.render_frame(cx);
            assert!(paw.read(cx).log_level == level);
            assert_eq!(input.read(cx).value().as_ref(), "owned-marker");
            assert!(window.try_find("log-pause").is_some());
            assert!(window.try_find("log-order").is_some());
            assert!(window.try_find("clear-logs").is_some());
        });
    }
    ui.simulate_resize(size(px(560.), px(738.)));
    ui.update(|window, cx| {
        window.render_frame(cx);
        let filter = window.find("logs-filter-field").bounds();
        let last_level = window.find("log-level-menu").bounds();
        assert!(filter.size.width >= px(130.) && filter.origin.x + filter.size.width <= px(560.));
        assert!(
            (filter.origin.y - last_level.origin.y).abs() <= px(6.),
            "narrow search and log level share one row",
        );
    });
}

#[gpui_kit::test]
fn connection_toolbar_keeps_counts_truthful_and_focusable(cx: &mut TestAppContext) {
    use gpui_kit::{px, size};
    use meow_paw::engine::controller::Connection;

    cx.update(gpui_kit::init);
    let holder = Rc::new(RefCell::new(None));
    let result = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Connections, Locale::En),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        *result.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();
    let row: Connection = serde_json::from_value(serde_json::json!({
        "id": "fixture-a",
        "metadata": {"host": "example.test", "network": "tcp"},
        "rule": "Domain",
        "chains": ["DIRECT"],
    }))
    .unwrap();

    for width in [1120., 760.] {
        ui.simulate_resize(size(px(width), px(738.)));
        ui.update(|window, cx| {
            paw.update(cx, |paw, cx| {
                paw.snapshot.engine = EngineStatus::Running { mixed_port: 7898 };
                paw.snapshot.connections = None;
                paw.closed_connections_open = false;
                cx.notify();
            });
            window.activate_window();
            window.render_frame(cx);
            assert_eq!(
                window.find("connections-active-tab").label(),
                Some("Active")
            );
            assert_eq!(
                window.find("connections-closed-tab").label(),
                Some("Closed 0")
            );
            assert!(window.try_find("connections-filter-field").is_none());

            paw.update(cx, |paw, cx| {
                paw.snapshot.connections = Some(vec![row.clone()].into());
                cx.notify();
            });
            window.render_frame(cx);
            assert_eq!(
                window.find("connections-active-tab").label(),
                Some("Active 1")
            );
            let closed = window.find("connections-closed-tab").bounds();
            let search = window.find("connections-filter-field").bounds();
            let protocol = window.find("connection-protocol").bounds();
            let sort = window.find("connection-order").bounds();
            assert!(search.size.width >= px(130.), "{width}px: {search:?}");
            assert!(closed.origin.x + closed.size.width <= search.origin.x);
            assert!(protocol.origin.x + protocol.size.width <= sort.origin.x);
            assert!((protocol.origin.y - sort.origin.y).abs() <= px(6.));
            let actions_on_next_row = search.origin.y + search.size.height <= protocol.origin.y;
            if width >= 1120. || !actions_on_next_row {
                assert!(search.origin.x + search.size.width <= protocol.origin.x);
                assert!((search.origin.y - protocol.origin.y).abs() <= px(6.));
            }
            assert!(search.origin.x + search.size.width <= px(width));
            assert!(sort.origin.x + sort.size.width <= px(width));
            assert!(closed.origin.y <= search.origin.y + px(6.));
            assert!(search.origin.y <= closed.origin.y + px(6.));

            window.press("ctrl-f", cx);
            window.render_frame(cx);
            let input = paw.read(cx).connection_filter.clone();
            assert!(input.focus_handle(cx).is_focused(window));
            input.update(cx, |input, cx| input.set_value("missing", window, cx));
            window.render_frame(cx);
            assert!(input.focus_handle(cx).is_focused(window));
            assert_eq!(
                window.find("connections-active-tab").label(),
                Some("Active 1")
            );
            let search = window.find("connections-filter-field").bounds();
            assert!(
                search.size.width >= px(130.),
                "{width}px filtered: {search:?}"
            );

            window.click("connections-closed-tab", cx);
            window.render_frame(cx);
            assert!(paw.read(cx).closed_connections_open);
            assert_eq!(input.read(cx).value().as_ref(), "missing");
            window.click("connections-active-tab", cx);
            window.render_frame(cx);
            assert!(!paw.read(cx).closed_connections_open);
            assert_eq!(input.read(cx).value().as_ref(), "missing");
            input.update(cx, |input, cx| input.set_value("", window, cx));
        });
    }
}

#[gpui_kit::test]
fn rule_controls_share_one_responsive_toolbar_and_preserve_filter_focus(cx: &mut TestAppContext) {
    use gpui_kit::{px, size};
    use meow_paw::engine::controller::Rule;

    cx.update(gpui_kit::init);
    let holder = Rc::new(RefCell::new(None));
    let result = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Rules, Locale::En),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        *result.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();

    for (width, height) in [(1120., 738.), (760., 738.), (640., 480.), (520., 520.)] {
        ui.simulate_resize(size(px(width), px(height)));
        ui.update(|window, cx| {
            paw.update(cx, |paw, cx| {
                paw.snapshot.engine = EngineStatus::Running { mixed_port: 7898 };
                paw.snapshot.rules = Some(
                    vec![
                        Rule {
                            kind: "Domain".into(),
                            payload: "fixture.example".into(),
                            proxy: "DIRECT".into(),
                        };
                        1000
                    ]
                    .into(),
                );
                let rules = Arc::make_mut(paw.snapshot.rules.as_mut().unwrap());
                rules[0].payload = "extremely-long-host-name.".repeat(10);
                rules[0].proxy = "测试超长中文策略名称在窗口缩小时也保持对齐".repeat(3);
                paw.rule_sets_open = false;
                paw.reset_rules_scroll();
                cx.notify();
            });
            window.activate_window();
            window.render_frame(cx);

            let sets = window.find("rule-providers").bounds();
            let filter = window.find("rules-payload-search").bounds();
            let table_header = window
                .try_find("rules-table-header")
                .map(|item| item.bounds());
            assert_eq!(table_header.is_some(), width == 1120.);
            let first_rule = window.find(("rule-row", 0usize)).bounds();
            assert_eq!(
                first_rule.size.height,
                px(if width == 1120. { 34. } else { 48. })
            );
            let first_payload = window.find(("rule-row-payload", 0usize)).bounds();
            let first_policy = window.find(("rule-row-policy", 0usize)).bounds();
            let second_policy = window.find(("rule-row-policy", 1usize)).bounds();
            assert_eq!(first_policy.origin.x, second_policy.origin.x);
            assert!(first_rule.contains(&first_policy.center()));
            assert!(first_policy.right() <= first_rule.right());
            assert!(first_payload.right() <= first_rule.right());
            if table_header.is_some() {
                assert_eq!(
                    first_policy.origin.x,
                    window.find("rules-policy-column").bounds().origin.x,
                );
                assert_eq!(first_policy.center().y, first_payload.center().y);
            } else {
                assert!(first_payload.bottom() <= first_policy.origin.y);
            }
            assert_eq!(
                window.find("input-state").label(),
                Some(Locale::En.message(Message::RulePayloadFilter)),
            );
            let refresh = window.find("refresh-rules").bounds();
            let header = window.find("page-header").bounds();
            let toolbar = window.find("page-toolbar").bounds();
            assert!(header.contains(&refresh.center()));
            assert!(toolbar.contains(&sets.center()) && toolbar.contains(&filter.center()));
            assert!(filter.size.width >= px(128.));
            assert!(refresh.origin.x + refresh.size.width <= px(width));
            assert!(filter.origin.x + filter.size.width <= px(width));
            assert!(first_rule.origin.y >= toolbar.origin.y + toolbar.size.height);
            assert!(window.try_find("page-scroll-top").is_none());
            window.scroll(
                ("paw-page", Page::Rules as usize),
                gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-560.))),
                cx,
            );
            window.render_frame(cx);
            assert!(paw.read(cx).active_page_scroll().offset().y < px(-120.));
            assert_eq!(window.find("rules-payload-search").bounds(), filter);
            assert_eq!(window.find("refresh-rules").bounds(), refresh);
            assert_eq!(
                window
                    .try_find("rules-table-header")
                    .map(|item| item.bounds()),
                table_header,
            );
            window.click("page-scroll-top", cx);
            window.render_frame(cx);
            assert_eq!(paw.read(cx).active_page_scroll().offset().y, px(0.));

            window.press("ctrl-f", cx);
            window.render_frame(cx);
            let input = paw.read(cx).rule_filter.clone();
            assert!(input.focus_handle(cx).is_focused(window));
            input.update(cx, |input, cx| input.set_value("missing", window, cx));
            window.render_frame(cx);
            assert!(input.focus_handle(cx).is_focused(window));
            assert_eq!(window.find("refresh-rules").bounds(), refresh);

            window.click("rule-providers", cx);
            window.render_frame(cx);
            assert!(window.find("rule-providers-dialog").visible());
            assert!(window.find("read-rule-sets").visible());
            assert!(paw.read(cx).rule_sets_open);
            window.press("escape", cx);
            window.simulate_next_frame(cx);
            window.render_frame(cx);
            assert!(!paw.read(cx).rule_sets_open);
            assert_eq!(input.read(cx).value().as_ref(), "missing");
            assert!(window.try_find("rules-payload-search").is_some());
            input.update(cx, |input, cx| input.set_value("", window, cx));
        });
    }
}

#[gpui_kit::test]
fn unlock_actions_and_descriptions_fit_within_the_narrow_content_area(cx: &mut TestAppContext) {
    use gpui_kit::{px, size};
    cx.update(gpui_kit::init);
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Unlock, Locale::En),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        gpui_kit::base::Root::new(paw, window, cx)
    });

    for width in [520., 640., 760.] {
        ui.simulate_resize(size(px(width), px(520.)));
        ui.update(|window, cx| {
            window.render_frame(cx);
            let run = window.find("media-unlock-run-all").bounds();
            let clear = window.find("media-unlock-clear").bounds();
            let description = window.find("unlock-media-description").bounds();
            assert!(run.origin.x + run.size.width <= clear.origin.x);
            assert!(clear.origin.x + clear.size.width <= px(width));
            assert!(description.origin.x + description.size.width <= px(width));
            assert!(description.origin.y >= clear.origin.y + clear.size.height);
            window.click("unlock-tab-routes", cx);
            window.render_frame(cx);
            let routes = window.find("unlock-routes-description").bounds();
            assert!(routes.origin.x + routes.size.width <= px(width));
            window.click("unlock-tab-media", cx);
        });
    }
}

#[gpui_kit::test]
fn compact_proxy_toolbar_search_opens_clears_and_restores_focus(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let holder = Rc::new(RefCell::new(None));
    let holder2 = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Proxies, Locale::En),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        super::seed_proxy_fixture(&paw, cx);
        let sample = paw.read(cx);
        assert!(matches!(
            sample.snapshot.engine,
            EngineStatus::Running { .. }
        ));
        assert_eq!(sample.snapshot.mode, Some(RoutingMode::Rule));
        assert!(sample.desktop.is_none());
        *holder2.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();
    ui.simulate_resize(gpui_kit::size(gpui_kit::px(520.), gpui_kit::px(520.)));
    ui.update(|window, cx| {
        window.render_frame(cx);
        for id in [
            "proxy-search-toggle",
            "proxy-probe-settings-toggle",
            "proxy-providers-toggle",
            "proxy-chain",
            "proxy-columns-menu",
            "proxy-jump-menu",
            "group-expand:Daily Proxy",
        ] {
            let control = window.find(id);
            assert!(control.visible(), "{id}");
            assert!(
                control.bounds().left() >= gpui_kit::px(0.)
                    && control.bounds().right() <= gpui_kit::px(520.),
                "{id}: {:?}",
                control.bounds()
            );
        }
    });
    ui.simulate_resize(gpui_kit::size(gpui_kit::px(760.), gpui_kit::px(540.)));
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        assert!(window.try_find("proxy-search-clear").is_none());
        assert!(window.try_find("proxy-jump-menu").is_some());
        let rule_x = window.find(("routing-mode", 0usize)).bounds().origin.x;
        let search_x = window.find("proxy-search-toggle").bounds().origin.x;
        assert_eq!(
            window.find("proxy-search-toggle").label(),
            Some("Search proxy groups and nodes (Ctrl+F)"),
        );
        window.press("ctrl-f", cx);
        window.render_frame(cx);
        assert!(
            paw.read(cx).proxy_search_open,
            "shortcut did not open the search"
        );
        assert!(window.try_find("proxy-search-clear").is_some());
        let input = paw.read(cx).search.clone();
        assert!(input.focus_handle(cx).is_focused(window));
        input.update(cx, |input, cx| input.set_value("no-such-group", window, cx));
        window.render_frame(cx);
        assert!(window.try_find("group:Daily Proxy").is_none());
        assert!(window.try_find("proxy-search-clear").is_some());
        assert!(window.try_find("proxy-jump-menu").is_none());
        assert_eq!(
            window.find(("routing-mode", 0usize)).bounds().origin.x,
            rule_x
        );
        assert_eq!(
            window.find("proxy-search-toggle").bounds().origin.x,
            search_x
        );
        assert_eq!(
            window.find("proxy-search-clear").label(),
            Some("Clear and close search"),
        );
        window.click("proxy-search-clear", cx);
        window.render_frame(cx);
        assert!(input.read(cx).value().is_empty());
        assert!(window.try_find("proxy-search-clear").is_none());
        assert_eq!(window.find("proxy-search-toggle").focused(), Some(true));

        window.click("proxy-search-toggle", cx);
        window.render_frame(cx);
        assert!(input.focus_handle(cx).is_focused(window));
        input.update(cx, |input, cx| input.set_value("Work", window, cx));
        window.render_frame(cx);
        assert!(window.try_find("group:Daily Proxy").is_none());
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(input.read(cx).value().is_empty());
        assert!(window.try_find("proxy-search-clear").is_none());
        assert_eq!(window.find("proxy-search-toggle").focused(), Some(true));
        paw.update(cx, |paw, cx| {
            paw.snapshot.mode = Some(RoutingMode::Direct);
            cx.notify();
        });
        window.render_frame(cx);
        assert!(window.try_find("proxy-jump-menu").is_none());
        assert_eq!(
            window.find(("routing-mode", 0usize)).bounds().origin.x,
            rule_x
        );
        assert_eq!(
            window.find("proxy-search-toggle").bounds().origin.x,
            search_x
        );
    });
}
