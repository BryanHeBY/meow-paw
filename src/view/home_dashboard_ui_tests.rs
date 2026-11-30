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
        for (width, height, columns) in [(1120., 738., true), (760., 738., false)] {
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

                assert_eq!(profile.origin.x, network.origin.x);
                assert!(network.origin.y >= profile.origin.y + profile.size.height);
                if columns {
                    assert_eq!(profile.origin.y, route.origin.y);
                    assert_eq!(network.origin.y, mode.origin.y);
                    assert_eq!(route.origin.x, mode.origin.x);
                    assert!(route.origin.x >= profile.origin.x + profile.size.width);
                } else {
                    assert_eq!(route.origin.x, profile.origin.x);
                    assert_eq!(mode.origin.x, profile.origin.x);
                    assert!(route.origin.y >= profile.origin.y + profile.size.height);
                    assert!(network.origin.y >= route.origin.y + route.size.height);
                    assert!(mode.origin.y >= network.origin.y + network.size.height);
                }
                assert_eq!(traffic.origin.x, profile.origin.x);
                assert!(traffic.origin.y >= network.origin.y + network.size.height);
                assert!(traffic.origin.y >= mode.origin.y + mode.size.height);
                assert!(network.origin.y + network.size.height <= px(height));
                let details = window.find("home-toggle-usage");
                assert_eq!(details.role(), Some(gpui_kit::Role::Button));
                assert_eq!(details.label(), Some(locale.message(Message::ShowDetails)));
                let details_bounds = details.bounds();
                let bottom = |bounds: gpui_kit::Bounds<gpui_kit::Pixels>| {
                    (bounds.origin.y + bounds.size.height).as_f32()
                };
                println!(
                    "home-fold width={width} zh={} profile={profile:?} route={route:?} network={network:?} mode={mode:?} traffic={traffic:?} rates={rates:?} details={details_bounds:?}",
                    locale == Locale::ZhCn
                );
                if bottom(rates) > height || bottom(details_bounds) > height {
                    overflow.push((width, locale == Locale::ZhCn, bottom(rates), bottom(details_bounds)));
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
    assert!(overflow.is_empty(), "fold overflow: {overflow:?}");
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
