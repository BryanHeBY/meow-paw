use super::{Page, open, settings_search::SettingTarget};
use crate::preferences::{Preferences, ProxyShell};
use gpui_kit::{
    App, ClipboardItem, MouseButton, TestAppContext, Window, px, size,
    test::{TestEventExt, TestQueryExt, TestWindowExt},
};
use meow_paw::{
    app::EngineStatus,
    i18n::{Locale, Message},
};
use std::{cell::RefCell, rc::Rc};

extern crate gpui_kit as gpui;

fn select_option(window: &mut Window, id: &'static str, option: &str, cx: &mut App) {
    window.click(id, cx);
    window.simulate_next_frame(cx);
    window.render_frame(cx);
    let pointer = window
        .find_all_by_label(option)
        .into_iter()
        .find(|item| {
            item.path()
                .contains(&gpui_kit::ElementId::from("popup-menu"))
        })
        .unwrap_or_else(|| panic!("missing {option} in {id} menu"))
        .bounds()
        .center();
    window.pointer_down(pointer, MouseButton::Left, cx);
    window.pointer_up(pointer, MouseButton::Left, cx);
    window.render_frame(cx);
}

#[gpui_kit::test]
fn shell_select_and_tray_copy_use_the_same_live_port(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let files = tempfile::tempdir().unwrap();
    let file = files.path().join("preferences.json");
    let mut prefs = Preferences::open(file.clone()).unwrap();
    prefs
        .save_mixed_port(std::num::NonZeroU16::new(18343).unwrap())
        .unwrap();
    let holder = Rc::new(RefCell::new(None));
    let capture = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Settings, Locale::En),
            false,
            (prefs, None),
            window,
            cx,
        );
        paw.update(cx, |paw, _| {
            paw.snapshot.engine = EngineStatus::Running { mixed_port: 17893 };
        });
        *capture.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();
    ui.simulate_resize(size(px(520.), px(600.)));
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        let selector = window.find("proxy-env-shell").bounds();
        let copy_button = window.find("copy-proxy-env");
        assert_eq!(
            copy_button.label(),
            Some(Locale::En.message(Message::CopyProxyEnv))
        );
        let copy = copy_button.bounds();
        assert_eq!(selector.size.height, px(32.));
        assert_eq!(copy.size.height, selector.size.height);
        assert_eq!(copy.center().y, selector.center().y);
        assert!(copy.left() > selector.right());
        assert!(copy.right() <= px(520.));

        let clipboard = |cx: &App| cx.read_from_clipboard().and_then(|item| item.text());
        cx.write_to_clipboard(ClipboardItem::new_string("existing clipboard".into()));
        select_option(window, "proxy-env-shell", "Fish", cx);
        assert_eq!(clipboard(cx).as_deref(), Some("existing clipboard"));
        assert_eq!(
            Preferences::open(file.clone()).unwrap().proxy_shell(),
            ProxyShell::Fish
        );

        window.click("copy-proxy-env", cx);
        let running_command = ProxyShell::Fish.command(17893);
        assert_eq!(clipboard(cx).as_deref(), Some(running_command.as_str()));

        cx.write_to_clipboard(ClipboardItem::new_string("existing clipboard".into()));
        paw.update(cx, |paw, cx| {
            paw.handle_tray_command(crate::tray::TrayCommand::CopyProxyEnv, cx)
        });
        assert_eq!(clipboard(cx).as_deref(), Some(running_command.as_str()));

        paw.update(cx, |paw, cx| {
            paw.snapshot.engine = EngineStatus::Stopped;
            cx.notify();
        });
        window.render_frame(cx);
        window.click("copy-proxy-env", cx);
        let configured_command = ProxyShell::Fish.command(18343);
        assert_eq!(clipboard(cx).as_deref(), Some(configured_command.as_str()));
    });
    ui.run_until_parked();
    ui.update(|window, cx| {
        paw.update(cx, |paw, cx| {
            paw.jump_to_setting(SettingTarget::DefaultStartPage, window, cx);
        });
        window.simulate_next_frame(cx);
        window.render_frame(cx);
        select_option(window, "settings-start-page", "Profiles", cx);
        let reopened = Preferences::open(file.clone()).unwrap();
        assert_eq!(reopened.default_start_page(), Some("profiles"));
        assert_eq!(reopened.proxy_shell(), ProxyShell::Fish);
    });
}

#[gpui_kit::test]
fn search_scrolls_to_the_setting_and_focuses_dns_and_timeout_editors(cx: &mut TestAppContext) {
    use gpui_kit::Focusable;
    use gpui_kit::component::WindowExt as _;

    cx.update(gpui_kit::init);
    let holder = Rc::new(RefCell::new(None));
    let capture = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Settings, Locale::En),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        *capture.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();
    ui.simulate_resize(size(px(640.), px(520.)));
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        assert!(
            window
                .try_find(("settings-target", SettingTarget::QuitApplication as usize))
                .is_some()
        );
        let scroll = paw.read(cx).active_page_scroll();
        let bottom = window
            .find(("settings-target", SettingTarget::QuitApplication as usize))
            .bounds();
        assert!(bottom.top() > px(520.));
        paw.update(cx, |paw, cx| {
            paw.jump_to_setting(SettingTarget::QuitApplication, window, cx)
        });
        window.simulate_next_frame(cx);
        window.render_frame(cx);
        assert!(scroll.offset().y < px(0.));
        assert!(
            window
                .find(("settings-target", SettingTarget::QuitApplication as usize))
                .visible()
        );

        let input = paw.read(cx).settings_query.clone();
        window.press("ctrl-f", cx);
        input.update(cx, |input, cx| input.set_value("DNS", window, cx));
        window.render_frame(cx);
        window.press("enter", cx);
        window.simulate_next_frame(cx);
        window.render_frame(cx);
        assert!(window.has_active_dialog(cx));
        assert!(
            window
                .find_by_label(Locale::En.message(Message::SettingsDns))
                .focused()
                .unwrap()
        );
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!window.has_active_dialog(cx));

        input.focus_handle(cx).focus(window, cx);
        input.update(cx, |input, cx| input.set_value("timeout", window, cx));
        window.render_frame(cx);
        window.press("enter", cx);
        window.simulate_next_frame(cx);
        window.render_frame(cx);
        assert!(window.has_active_dialog(cx));
        assert!(
            paw.read(cx)
                .default_probe_timeout_input
                .focus_handle(cx)
                .is_focused(window)
        );
        assert!(
            !paw.read(cx)
                .default_probe_url_input
                .focus_handle(cx)
                .is_focused(window)
        );
    });
}

#[gpui_kit::test]
fn system_proxy_controls_leave_usable_text_width_in_every_state(cx: &mut TestAppContext) {
    use meow_paw::app::ProxyState;
    use std::num::NonZeroU16;

    cx.update(gpui_kit::init);
    for locale in [Locale::En, Locale::ZhCn] {
        let holder = Rc::new(RefCell::new(None));
        let capture = holder.clone();
        let (_, ui) = cx.add_window_view(move |window, cx| {
            let paw = open(
                Some("/fixture/render-only-meow".into()),
                None,
                (Page::Settings, locale),
                false,
                (Preferences::discover(false).0, None),
                window,
                cx,
            );
            *capture.borrow_mut() = Some(paw.clone());
            gpui_kit::base::Root::new(paw, window, cx)
        });
        let paw = holder.borrow_mut().take().unwrap();
        for width in [520., 1120.] {
            ui.simulate_resize(size(px(width), px(600.)));
            ui.update(|window, cx| {
                window.activate_window();
                for (state, action) in [
                    (ProxyState::Unavailable, None),
                    (ProxyState::Off, Some(Message::SystemProxyEnable)),
                    (
                        ProxyState::On(NonZeroU16::new(17893).unwrap()),
                        Some(Message::SystemProxyDisable),
                    ),
                    (ProxyState::Recovery, Some(Message::SystemProxyRestore)),
                ] {
                    paw.update(cx, |paw, cx| {
                        paw.snapshot.engine = EngineStatus::Running { mixed_port: 17893 };
                        paw.snapshot.system_proxy = state;
                        cx.notify();
                    });
                    window.render_frame(cx);
                    let row = window.find("settings-system-proxy").bounds();
                    let title = window.find("settings-system-proxy-title").bounds();
                    let help = window.find("settings-system-proxy-help").bounds();
                    assert!(
                        title.size.width >= px(if locale == Locale::ZhCn { 30. } else { 70. }),
                        "{locale:?} {width}px {state:?} {title:?}"
                    );
                    assert!(
                        title.size.height <= px(25.),
                        "{locale:?} {width}px {state:?} {title:?}"
                    );
                    assert!(
                        help.size.width > px(290.) && row.size.height <= px(145.),
                        "{locale:?} {width}px {state:?} {row:?}"
                    );
                    if let Some(action) = action {
                        let button = window.find("managed-system-proxy-action");
                        assert_eq!(button.label(), Some(locale.message(action)));
                        assert!(button.visible() && button.bounds().right() <= row.right());
                        assert_eq!(button.bounds().size.height, px(32.));
                    } else {
                        assert!(window.try_find("managed-system-proxy-action").is_none());
                    }
                }
            });
        }
    }
}
