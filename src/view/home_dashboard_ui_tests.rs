use super::{Locale, Message, Page, open, px};
use gpui_kit::{TestAppContext, test::TestWindowExt};
use std::{cell::RefCell, rc::Rc};
extern crate gpui_kit as gpui;

#[gpui_kit::test]
fn home_layout_keeps_meaningful_cards_and_rates_above_the_desktop_fold(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);

    let mut overflow = Vec::new();
    for locale in [Locale::En, Locale::ZhCn] {
        let (_, ui) = cx.add_window_view(move |window, cx| {
            let paw = open(
                None,
                None,
                (Page::Overview, locale),
                false,
                (crate::preferences::Preferences::discover(false).0, None),
                window,
                cx,
            );
            gpui_kit::base::Root::new(paw, window, cx)
        });
        for (width, height, columns, summary_columns, check_fold) in [
            (1120., 738., true, true, true),
            (1008., 738., true, true, true),
            (760., 738., false, false, false),
            (748., 738., false, false, false),
            (747., 738., false, false, false),
            (710., 738., false, false, false),
            (709., 738., false, false, false),
            (640., 738., false, false, false),
            (633., 738., false, false, false),
        ] {
            ui.simulate_resize(gpui_kit::size(px(width), px(height)));
            ui.update(|window, cx| {
                window.activate_window();
                window.render_frame(cx);
                let layout = |id| window.find(id).bounds();
                let profile = layout("home-profile-card");
                let route = layout("home-route-card");
                let network = layout("home-network-card");
                let mode = layout("home-mode-card");
                let traffic = layout("home-traffic-card");
                let rates = layout("home-traffic-rates");
                assert!(window.try_find("home-traffic-timeline").is_some());

                assert_eq!(profile.origin.x, network.origin.x);
                assert!(network.origin.y >= profile.origin.y + profile.size.height);
                if summary_columns {
                    assert_eq!(profile.origin.y, route.origin.y);
                    assert!(route.origin.x >= profile.origin.x + profile.size.width);
                } else {
                    assert_eq!(route.origin.x, profile.origin.x);
                    assert!(route.origin.y >= profile.origin.y + profile.size.height);
                }
                assert!(network.origin.y >= route.origin.y + route.size.height);
                if columns {
                    assert_eq!(network.origin.y, mode.origin.y);
                    assert_eq!(route.origin.x, mode.origin.x);
                } else {
                    assert_eq!(mode.origin.x, profile.origin.x);
                    assert!(mode.origin.y >= network.origin.y + network.size.height);
                }
                for (id, card) in [("home-profiles", profile), ("home-proxies", route)] {
                    let button = window.find(id).bounds();
                    if button.origin.x < card.origin.x
                        || button.origin.x + button.size.width > card.origin.x + card.size.width
                    {
                        overflow.push(format!(
                            "zh={} {width}px {id} clips: button={button:?}, card={card:?}",
                            locale == Locale::ZhCn
                        ));
                    }
                }
                assert_eq!(traffic.origin.x, profile.origin.x);
                assert!(traffic.origin.y >= network.origin.y + network.size.height);
                assert!(traffic.origin.y >= mode.origin.y + mode.size.height);
                let details = window.find("home-toggle-usage");
                assert_eq!(details.role(), Some(gpui_kit::Role::Button));
                assert_eq!(details.label(), Some(locale.message(Message::HideDetails)));
                let details_bounds = details.bounds();
                if check_fold {
                    for (name, bounds) in [
                        ("network", network),
                        ("rates", rates),
                        ("details", details_bounds),
                    ] {
                        if bounds.origin.y + bounds.size.height > px(height) {
                            overflow.push(format!(
                                "zh={} {width}px {name} below fold: {bounds:?}",
                                locale == Locale::ZhCn
                            ));
                        }
                    }
                }
                assert!(traffic.origin.x + traffic.size.width <= px(width));
                for (id, label) in [
                    ("home-mode-rule", Message::ModeRule),
                    ("home-mode-global", Message::ModeGlobal),
                    ("home-mode-direct", Message::ModeDirect),
                ] {
                    let button = window.find(id);
                    assert_eq!(button.label(), Some(locale.message(label)));
                    assert_eq!(button.disabled(), Some(true));
                }
            });
        }
    }
    assert!(overflow.is_empty(), "{}", overflow.join("\n"));
}

#[gpui_kit::test]
fn current_route_header_keeps_proxies_navigation_out_of_the_detail(cx: &mut TestAppContext) {
    const LINK: &str = "home-proxies";
    cx.update(gpui_kit::init);
    for (locale, width) in [
        (Locale::En, 1120.),
        (Locale::ZhCn, 1120.),
        (Locale::En, 760.),
        (Locale::ZhCn, 760.),
        (Locale::En, 640.),
        (Locale::ZhCn, 640.),
    ] {
        let holder = Rc::new(RefCell::new(None));
        let capture = holder.clone();
        let (_, ui) = cx.add_window_view(move |window, cx| {
            let paw = open(
                None,
                None,
                (Page::Overview, locale),
                false,
                (crate::preferences::Preferences::discover(false).0, None),
                window,
                cx,
            );
            *capture.borrow_mut() = Some(paw.clone());
            gpui_kit::base::Root::new(paw, window, cx)
        });
        let paw = holder.borrow_mut().take().expect("test-owned Home");
        ui.simulate_resize(gpui_kit::size(px(width), px(1050.)));
        ui.update(|window, cx| {
            window.activate_window();
            window.render_frame(cx);
            let card = window.find("home-route-card").bounds();
            let detail = window.find("home-route-detail").bounds();
            let button = window.find(LINK);
            assert_eq!(button.role(), Some(gpui_kit::Role::Button));
            assert_eq!(button.label(), Some(locale.message(Message::Proxies)));
            let link = button.bounds();
            assert!(link.origin.y >= card.origin.y);
            assert!(link.origin.y + link.size.height <= detail.origin.y);
            assert!(link.origin.x >= detail.origin.x + px(detail.size.width.as_f32() * 0.5));
            assert!(link.origin.x + link.size.width <= card.origin.x + card.size.width);
            assert!(detail.size.width >= card.size.width - px(36.));
            assert!(detail.origin.x + detail.size.width <= card.origin.x + card.size.width);
            // The page shortcut is available before an engine is started.
            window.click(LINK, cx);
            window.render_frame(cx);
            assert!(paw.read(cx).page == Page::Proxies);
            assert!(window.try_find(LINK).is_none());
        });
    }
}

#[gpui_kit::test]
fn traffic_details_expand_in_place_without_displacing_summary_metrics(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (_, ui) = cx.add_window_view(|window, cx| {
        let paw = open(
            None,
            None,
            (Page::Overview, Locale::En),
            false,
            (crate::preferences::Preferences::discover(false).0, None),
            window,
            cx,
        );
        gpui_kit::base::Root::new(paw, window, cx)
    });
    ui.simulate_resize(gpui_kit::size(px(1008.), px(738.)));
    ui.update(|window, cx| {
        const TOGGLE: &str = "home-toggle-usage";
        const TIMELINE: &str = "home-traffic-timeline";
        const RATES: &str = "home-traffic-rates";
        window.activate_window();
        window.render_frame(cx);
        let rates = window.find(RATES).bounds();
        let timeline = window.find(TIMELINE).bounds();
        assert!(timeline.origin.y >= rates.origin.y + rates.size.height);
        assert_eq!(
            window.find(TOGGLE).label(),
            Some(Locale::En.message(Message::HideDetails))
        );
        window.click(TOGGLE, cx);
        window.render_frame(cx);
        assert!(window.try_find(TIMELINE).is_none());
        assert_eq!(window.find(RATES).bounds(), rates);
        window.click(TOGGLE, cx);
        window.render_frame(cx);
        assert!(window.try_find(TIMELINE).is_some());
        assert_eq!(window.find(RATES).bounds(), rates);
    });
}

#[gpui_kit::test]
fn live_home_fixture_paints_profile_route_listener_and_rates(cx: &mut TestAppContext) {
    use meow_paw::{
        app::EngineStatus,
        engine::controller::{Inventory, Proxy, RoutingMode, Traffic},
    };
    use std::sync::Arc;

    cx.update(gpui_kit::init);
    let files = tempfile::tempdir().unwrap();
    let path = files.path().join("Home fixture.yaml");
    std::fs::write(&path, "rules: []\n").unwrap();

    for locale in [Locale::En, Locale::ZhCn] {
        let selected = path.clone();
        let (_, ui) = cx.add_window_view(move |window, cx| {
            let paw = open(
                None,
                Some(selected.clone()),
                (Page::Overview, locale),
                false,
                (crate::preferences::Preferences::default(), None),
                window,
                cx,
            );
            paw.update(cx, |paw, _| {
                let mut inventory = Inventory::default();
                inventory.groups.insert(
                    "GLOBAL".into(),
                    Proxy {
                        kind: "Selector".into(),
                        now: Some("Fixture node".into()),
                        all: Some(vec!["Fixture node".into()]),
                        ..Proxy::default()
                    },
                );
                paw.snapshot.engine = EngineStatus::Running { mixed_port: 17890 };
                paw.snapshot.profile = Some(selected);
                paw.snapshot.mode = Some(RoutingMode::Global);
                paw.snapshot.inventory = Some(Arc::new(inventory));
                paw.snapshot.traffic = Some(Traffic {
                    up: 188,
                    down: 288,
                    up_total: 120,
                    down_total: 180,
                });
            });
            gpui_kit::base::Root::new(paw, window, cx)
        });
        ui.simulate_resize(gpui_kit::size(px(1008.), px(738.)));
        ui.update(|window, cx| {
            window.activate_window();
            window.render_frame(cx);
            for id in [
                "home-profile-card",
                "home-route-card",
                "home-network-card",
                "home-traffic-rates",
            ] {
                let element = window.find(id);
                assert!(element.visible(), "{locale:?} {id}");
                let bounds = element.bounds();
                assert!(
                    bounds.origin.y + bounds.size.height <= px(738.),
                    "{locale:?} {id}"
                );
            }
            let text = gpui_kit::base::test_support::texts(window);
            for value in [
                "Home fixture.yaml",
                "GLOBAL → Fixture node",
                "127.0.0.1:17890",
                "188 B/s",
                "288 B/s",
                "120 B",
                "180 B",
            ] {
                assert!(
                    text.iter().any(|row| row.visible() && row.text() == value),
                    "{locale:?} does not show {value}"
                );
            }
        });
    }
}

#[gpui_kit::test]
fn opt_in_dark_preview_keeps_navigation_and_content_coherent(cx: &mut TestAppContext) {
    use super::super::{DARK, LIGHT};

    cx.update(gpui_kit::init);
    let holder = Rc::new(RefCell::new(None));
    let capture = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Overview, Locale::ZhCn),
            false,
            (crate::preferences::Preferences::default(), None),
            window,
            cx,
        );
        *capture.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().expect("test-owned Paw");
    ui.simulate_resize(gpui_kit::size(px(1008.), px(738.)));
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        assert!(window.find(("paw-dark-chrome", 0_usize)).visible());
        assert_eq!(paw.read(cx).content_palette().canvas, LIGHT.canvas);

        paw.update(cx, |paw, cx| paw.set_dark_preview(true, cx));
        window.render_frame(cx);
        assert!(window.find(("paw-dark-chrome", 1_usize)).visible());
        assert!(window.find(("paw-dark-content", 1_usize)).visible());
        assert!(window.find("home-profile-card").visible());
        assert_eq!(paw.read(cx).content_palette().canvas, DARK.canvas);

        window.click(("paw-nav", Page::Settings as usize), cx);
        window.render_frame(cx);
        assert!(window.find(("paw-dark-content", 1_usize)).visible());
        assert!(window.find(("paw-page", Page::Settings as usize)).visible());

        for page in [Page::Profiles, Page::Rules, Page::Unlock] {
            window.click(("paw-nav", page as usize), cx);
            window.render_frame(cx);
            assert!(window.find(("paw-dark-content", 1_usize)).visible());
            assert_eq!(paw.read(cx).content_palette().canvas, DARK.canvas);
        }
    });
}

#[gpui_kit::test]
fn dark_preview_keeps_active_proxy_and_telemetry_controls_reachable(cx: &mut TestAppContext) {
    use meow_paw::{app::EngineStatus, engine::controller::Connection};
    use std::sync::Arc;
    extern crate gpui_kit as fixture_gpui;

    cx.update(gpui_kit::init);
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Proxies, Locale::En),
            false,
            (crate::preferences::Preferences::default(), None),
            window,
            cx,
        );
        super::super::seed_proxy_fixture(&paw, cx);
        paw.update(cx, |paw, cx| {
            paw.set_dark_preview(true, cx);
            paw.snapshot.engine = EngineStatus::Running { mixed_port: 17890 };
            paw.snapshot.connections = Some(Arc::new(vec![Connection {
                id: "fixture".into(),
                download: Some(1024),
                ..Connection::default()
            }]));
        });
        gpui_kit::base::Root::new(paw, window, cx)
    });
    ui.simulate_resize(fixture_gpui::size(px(1008.), px(738.)));
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        assert!(window.try_find(("paw-dark-content", 1_usize)).is_some());
        let node = window.find(fixture_gpui::SharedString::from("proxy:Daily Proxy:0"));
        assert_eq!(node.role(), Some(fixture_gpui::Role::Button));
        window.click(("paw-nav", Page::Connections as usize), cx);
        window.render_frame(cx);
        assert!(window.try_find(("paw-dark-content", 1_usize)).is_some());
        assert!(window.try_find(("connection-list-row", 0_usize)).is_some());
        window.click(("paw-nav", Page::Logs as usize), cx);
        window.render_frame(cx);
        assert!(window.try_find(("paw-dark-content", 1_usize)).is_some());
        assert!(
            window
                .try_find(("empty-state-art", super::super::EmptyArt::Waiting as usize))
                .is_some()
        );
    });
}

#[gpui_kit::test]
fn listener_copy_notifies_once_and_reduce_motion_is_a_named_switch(cx: &mut TestAppContext) {
    use gpui_kit::{Role, component::WindowExt};

    cx.update(gpui_kit::init);
    let holder = Rc::new(RefCell::new(None));
    let capture = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Overview, Locale::En),
            false,
            (crate::preferences::Preferences::default(), None),
            window,
            cx,
        );
        paw.update(cx, |paw, _| {
            paw.snapshot.engine = meow_paw::app::EngineStatus::Running { mixed_port: 17890 };
        });
        *capture.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();
    ui.simulate_resize(gpui_kit::size(px(1120.), px(900.)));
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        for _ in 0..2 {
            window.click("copy-listener", cx);
            window.render_frame(cx);
            assert_eq!(window.notifications(cx).len(), 1);
            assert_eq!(
                cx.read_from_clipboard().unwrap().text().as_deref(),
                Some("127.0.0.1:17890")
            );
        }
        window.click(("paw-nav", Page::Settings as usize), cx);
        window.render_frame(cx);
        let switch = window.find("reduce-motion");
        assert_eq!(switch.role(), Some(Role::Switch));
        assert_eq!(switch.label(), Some("Reduce motion"));
        assert_eq!(switch.checked(), Some(false));
        window.click("reduce-motion", cx);
        window.render_frame(cx);
        assert_eq!(window.find("reduce-motion").checked(), Some(true));
        assert!(cx.reduce_motion());
        assert!(paw.read(cx).preferences.reduce_motion());
    });
    let key = gpui_kit::Keystroke::parse("space").unwrap();
    ui.simulate_event(gpui_kit::KeyDownEvent {
        keystroke: key.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    ui.simulate_event(gpui_kit::KeyUpEvent { keystroke: key });
    ui.update(|window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("reduce-motion").checked(), Some(false));
        assert!(!paw.read(cx).preferences.reduce_motion());
    });
}

#[gpui_kit::test]
fn home_cards_visibility_traffic_ranges_and_info_cards_work(cx: &mut TestAppContext) {
    use crate::preferences::HomeTrafficRange;
    use meow_paw::{
        app::EngineStatus,
        engine::controller::{MemoryUsage, Rule, Traffic},
    };
    use std::sync::Arc;
    use std::time::Instant;

    cx.update(gpui_kit::init);
    let holder = Rc::new(RefCell::new(None));
    let capture = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Overview, Locale::En),
            false,
            (crate::preferences::Preferences::default(), None),
            window,
            cx,
        );
        paw.update(cx, |paw, _| {
            paw.snapshot.engine = EngineStatus::Running { mixed_port: 17890 };
            paw.snapshot.core_version = Some("meow 0.29.1".into());
            paw.snapshot.started_at = Some(Instant::now());
            paw.snapshot.memory = Some(MemoryUsage {
                inuse: 12 * 1024 * 1024,
                oslimit: 0,
            });
            paw.snapshot.rules = Some(Arc::new(vec![Rule {
                kind: "MATCH".into(),
                payload: String::new(),
                proxy: "DIRECT".into(),
            }]));
            paw.snapshot.traffic = Some(Traffic {
                up: 100,
                down: 200,
                up_total: 1000,
                down_total: 2000,
            });
        });
        *capture.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().expect("test-owned Home");
    ui.simulate_resize(gpui_kit::size(px(1120.), px(900.)));
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        assert!(window.find("home-engine-info-card").visible());
        assert!(window.find("home-system-info-card").visible());
        let text = gpui_kit::base::test_support::texts(window);
        assert!(text.iter().any(|row| row.text() == "meow 0.29.1"));
        assert!(text.iter().any(|row| row.text() == "12.0 MiB"));

        assert!(paw.read(cx).show_usage);
        window.click("home-traffic-smooth", cx);
        assert!(paw.read(cx).preferences.smooth_traffic());
        window.click(("home-traffic-range", 1_usize), cx);
        window.render_frame(cx);
        assert_eq!(
            paw.read(cx).preferences.home_traffic_range(),
            HomeTrafficRange::FiveMinutes
        );

        window.click("home-cards-settings", cx);
        window.render_frame(cx);
        assert!(window.find("home-cards-dialog-list").visible());
        window.click("home-card-toggle-traffic", cx);
        window.render_frame(cx);
        assert!(!paw.read(cx).preferences.home_cards().traffic);
        assert!(window.try_find("home-traffic-card").is_none());

        window.click("home-cards-reset", cx);
        window.render_frame(cx);
        assert!(paw.read(cx).preferences.home_cards().traffic);
        assert!(window.find("home-traffic-card").visible());

        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("home-cards-dialog-list").is_none());
    });
}

#[gpui_kit::test]
fn website_editor_validates_and_saves_the_display_order_at_minimum_width(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let holder = Rc::new(RefCell::new(None));
    let capture = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Overview, Locale::ZhCn),
            false,
            (crate::preferences::Preferences::default(), None),
            window,
            cx,
        );
        *capture.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();
    ui.simulate_resize(gpui_kit::size(px(520.), px(520.)));
    ui.update(|window, cx| {
        paw.update(cx, |paw, cx| paw.open_sites_editor(window, cx));
        window.render_frame(cx);
        let first = paw.read(cx).preferences.home_sites()[0].clone();
        window.click(("site-down", 0_usize), cx);
        window.click("site-add", cx);
        window.render_frame(cx);
        window.click("sites-save", cx);
        window.render_frame(cx);
        assert!(
            window.find("sites-save").visible(),
            "a blank entry must keep the editor open"
        );
        let added = paw.read(cx).preferences.home_sites().len();
        window.click(("site-remove", added), cx);
        window.render_frame(cx);
        window.click("sites-save", cx);
        window.render_frame(cx);
        assert_eq!(paw.read(cx).preferences.home_sites()[1], first);
        assert!(window.try_find("sites-save").is_none());
    });
}
