use super::{Page, open};
use crate::preferences::Preferences;
use gpui_kit::component::WindowExt;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{ClipboardItem, Focusable, TestAppContext, px, size};
use meow_paw::{
    app::EngineStatus,
    i18n::{Locale, Message},
};
use std::{cell::RefCell, rc::Rc};

extern crate gpui_kit as gpui;

#[gpui_kit::test]
fn home_error_details_copy_with_keyboard_and_restore_trigger_focus(cx: &mut TestAppContext) {
    const ERROR: &str = "Synthetic engine error: fixture did not start.";
    const TRIGGER: &str = "home-engine-error-details";
    const COPY: &str = "home-engine-error-copy";
    cx.update(gpui_kit::init);
    let holder = Rc::new(RefCell::new(None));
    let capture = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Overview, Locale::ZhCn),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        paw.update(cx, |paw, _| {
            paw.snapshot.engine = EngineStatus::Error(ERROR.into())
        });
        *capture.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().expect("test-owned Home");
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        let trigger = window.find(TRIGGER);
        assert_eq!(trigger.role(), Some(gpui_kit::Role::Button));
        assert_eq!(trigger.label(), Some("核心错误详情"));
        assert!(window.try_find(COPY).is_none());
        let trigger_focus = paw.read(cx).home_engine_details_focus.clone();
        trigger_focus.focus(window, cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(window.try_find(COPY).is_some());

        for _ in 0..3 {
            if window.find(COPY).focused() == Some(true) {
                break;
            }
            window.press("tab", cx);
            window.render_frame(cx);
        }
        assert_eq!(window.find(COPY).focused(), Some(true));
        for key in ["enter", "space"] {
            cx.write_to_clipboard(ClipboardItem::new_string("not copied".into()));
            window.press(key, cx);
            window.render_frame(cx);
            assert_eq!(
                cx.read_from_clipboard()
                    .and_then(|item| item.text())
                    .as_deref(),
                Some(ERROR),
                "{key} must copy the exact diagnosis"
            );
            assert_eq!(window.notifications(cx).len(), 1);
            assert_eq!(window.find(COPY).focused(), Some(true));
        }

        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find(COPY).is_none());
        assert_eq!(window.find(TRIGGER).focused(), Some(true));
    });
}

#[gpui_kit::test]
fn home_has_no_lifecycle_button_and_conflict_opens_the_port_setting(cx: &mut TestAppContext) {
    use std::path::PathBuf;

    cx.update(gpui_kit::init);
    for (locale, reminder) in [
        (Locale::En, "Change local proxy port"),
        (Locale::ZhCn, "更改本地代理端口"),
    ] {
        let holder = Rc::new(RefCell::new(None));
        let capture = holder.clone();
        let (_, ui) = cx.add_window_view(move |window, cx| {
            let paw = open(
                Some(PathBuf::from("/fixture/no-spawn-meow")),
                Some(PathBuf::from("/fixture/selected.yaml")),
                (Page::Overview, locale),
                false,
                (Preferences::discover(false).0, None),
                window,
                cx,
            );
            *capture.borrow_mut() = Some(paw.clone());
            gpui_kit::base::Root::new(paw, window, cx)
        });
        let paw = holder.borrow_mut().take().expect("test-owned Home");
        ui.simulate_resize(size(px(760.), px(738.)));
        ui.update(|window, cx| {
            window.activate_window();
            for state in [
                EngineStatus::Stopped,
                EngineStatus::Starting,
                EngineStatus::Running { mixed_port: 7890 },
                EngineStatus::Error("synthetic core preflight rejection".into()),
            ] {
                paw.update(cx, |view, cx| {
                    view.snapshot.engine = state;
                    cx.notify();
                });
                window.render_frame(cx);
                assert!(window.try_find("home-session-control").is_none());
                assert!(window.try_find("settings-session-control").is_none());
                assert!(window.try_find("mixed-proxy-port-settings").is_none());
                paw.update(cx, |view, cx| {
                    view.navigate_to(Page::Settings);
                    cx.notify();
                });
                window.render_frame(cx);
                assert!(window.try_find("settings-session-control").is_none());
                paw.update(cx, |view, cx| {
                    view.navigate_to(Page::Overview);
                    cx.notify();
                });
            }
            let before = paw.read(cx).preferences.saved_mixed_port();
            paw.update(cx, |view, cx| {
                view.snapshot.engine = EngineStatus::MixedPortInUse { port: 7890 };
                cx.notify();
            });
            window.render_frame(cx);
            assert!(window.find("mixed-proxy-port-conflict").visible());
            assert_eq!(
                window.find("mixed-proxy-port-settings").label(),
                Some(reminder)
            );

            window.click("mixed-proxy-port-settings", cx);
            window.render_frame(cx);
            assert!(paw.read(cx).page == Page::Settings);
            assert!(window.find("settings-mixed-port").visible());
            assert!(
                paw.read(cx)
                    .mixed_port_input
                    .focus_handle(cx)
                    .is_focused(window)
            );
            assert!(window.try_find("mixed-proxy-port-settings").is_none());
            assert!(window.try_find("settings-session-control").is_none());
            assert_eq!(paw.read(cx).preferences.saved_mixed_port(), before);
            let port_input = paw.read(cx).mixed_port_input.clone();
            for (value, message, saved) in [
                ("0", Message::MixedProxyPortInvalid, before),
                ("12345", Message::MixedProxyPortSaved, 12345),
            ] {
                port_input.update(cx, |input, cx| input.set_value(value, window, cx));
                window.click("save-mixed-port", cx);
                window.render_frame(cx);
                assert_eq!(paw.read(cx).mixed_port_notice, Some(message));
                assert_eq!(paw.read(cx).preferences.saved_mixed_port(), saved);
                assert_eq!(window.notifications(cx).len(), 1);
            }
        });
    }
}
