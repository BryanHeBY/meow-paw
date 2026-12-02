use super::{Page, open};
use crate::preferences::Preferences;
use gpui_kit::{
    Focusable, TestAppContext,
    test::{TestEventExt, TestQueryExt, TestWindowExt},
};
use meow_paw::{
    app::EngineStatus,
    i18n::{Locale, Message},
};
use std::{cell::RefCell, rc::Rc};

extern crate gpui_kit as gpui;

fn click_profile_menu(
    window: &mut gpui_kit::Window,
    trigger: gpui_kit::SharedString,
    item: &str,
    cx: &mut gpui_kit::App,
) {
    let card = trigger
        .strip_prefix("profile-more:")
        .map(|suffix| gpui_kit::SharedString::from(format!("profile-card:{suffix}")));
    window.click(trigger, cx);
    let cursor = if let Some(card) = card {
        window.within(card).find_by_label(item).bounds().center()
    } else {
        window.find_by_label(item).bounds().center()
    };
    window.pointer_down(cursor, gpui_kit::MouseButton::Left, cx);
    window.pointer_up(cursor, gpui_kit::MouseButton::Left, cx);
    window.render_frame(cx);
}

#[gpui_kit::test]
fn staging_a_profile_does_not_change_the_running_profile(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let files = tempfile::tempdir().unwrap();
    let current = files.path().join("Current.yaml");
    let next = files.path().join("Next.yaml");
    for path in [&current, &next] {
        std::fs::write(path, "rules: []\n").unwrap();
    }

    for locale in [Locale::En, Locale::ZhCn] {
        let mut preferences = Preferences::discover(false).0;
        preferences.remember(false, &next).unwrap();
        let holder = Rc::new(RefCell::new(None));
        let capture = holder.clone();
        let running_profile = current.clone();
        let (_, ui) = cx.add_window_view(move |window, cx| {
            let paw = open(
                Some(std::path::PathBuf::from("/fixture/render-only-meow")),
                Some(running_profile.clone()),
                (Page::Profiles, locale),
                false,
                (preferences, None),
                window,
                cx,
            );
            paw.update(cx, |paw, _| {
                paw.snapshot.engine = EngineStatus::Running { mixed_port: 17890 };
                paw.snapshot.profile = Some(running_profile);
            });
            *capture.borrow_mut() = Some(paw.clone());
            gpui_kit::base::Root::new(paw, window, cx)
        });
        let paw = holder.borrow_mut().take().expect("test-owned Profiles");
        let more = gpui_kit::SharedString::from(format!("profile-more:{next:?}"));
        let apply = format!("profile-apply:{next:?}");
        let reload = format!("profile-apply:{current:?}");
        ui.update(|window, cx| {
            window.activate_window();
            window.render_frame(cx);
            macro_rules! check_label {
                ($id:expr, $action:expr, $name:expr) => {
                    assert_eq!(
                        window
                            .find(gpui_kit::SharedString::from($id.clone()))
                            .label(),
                        Some(locale.profile_action_label($action, $name).as_str())
                    );
                };
            }
            check_label!(apply, Message::ApplyLive, "Next.yaml");
            check_label!(reload, Message::Reload, "Current.yaml");
            click_profile_menu(
                window,
                more.clone(),
                locale.message(Message::UseOnNextStart),
                cx,
            );
            window.render_frame(cx);
            assert_eq!(paw.read(cx).profile.as_ref(), Some(&next));
            assert_eq!(paw.read(cx).snapshot.profile.as_ref(), Some(&current));
            assert!(paw.read(cx).snapshot.applying_profile.is_none());
            check_label!(apply, Message::ApplyLive, "Next.yaml");
            check_label!(reload, Message::Reload, "Current.yaml");
        });
    }
}

#[gpui_kit::test]
fn profile_card_and_more_receive_separate_tab_focus_without_moving_content(
    cx: &mut TestAppContext,
) {
    use gpui_kit::{SharedString, px, size};

    cx.update(gpui_kit::init);
    let files = tempfile::tempdir().unwrap();
    let current = files.path().join("Current.yaml");
    let next = files.path().join("Next.yaml");
    for path in [&current, &next] {
        std::fs::write(path, "rules: []\n").unwrap();
    }

    for (dark, width, key) in [(false, 640., "enter"), (true, 1120., "space")] {
        let mut preferences =
            Preferences::open(files.path().join(format!("prefs-{dark}.json"))).unwrap();
        for path in [&next, &current] {
            preferences.remember(false, path).unwrap();
        }
        let holder = Rc::new(RefCell::new(None));
        let capture = holder.clone();
        let selected = current.clone();
        let (_, ui) = cx.add_window_view(move |window, cx| {
            let paw = open(
                None,
                Some(selected),
                (Page::Profiles, Locale::En),
                false,
                (preferences, None),
                window,
                cx,
            );
            paw.update(cx, |paw, cx| paw.set_dark_preview(dark, cx));
            *capture.borrow_mut() = Some(paw.clone());
            gpui_kit::base::Root::new(paw, window, cx)
        });
        let paw = holder.borrow_mut().take().unwrap();
        let id = |part| SharedString::from(format!("profile-{part}:{next:?}"));
        ui.simulate_resize(size(px(width), px(600.)));
        ui.update(|window, cx| {
            window.activate_window();
            window.render_frame(cx);
            let geometry = |window: &gpui_kit::Window| {
                ["card", "use", "heading", "status", "more"]
                    .map(|part| window.find(id(part)).bounds())
            };
            let unfocused = geometry(window);
            assert_eq!(window.find(id("use")).focused(), Some(false));
            assert_eq!(paw.read(cx).profile.as_ref(), Some(&current));
            for _ in 0..40 {
                window.press("tab", cx);
                window.render_frame(cx);
                if window.find(id("use")).focused() == Some(true) {
                    break;
                }
            }
            assert_eq!(window.find(id("use")).focused(), Some(true));
            assert_eq!(window.find(id("more")).focused(), Some(false));
            assert_eq!(geometry(window), unfocused);

            window.press("tab", cx);
            window.render_frame(cx);
            assert_eq!(window.find(id("use")).focused(), Some(false));
            assert_eq!(window.find(id("more")).focused(), Some(true));
            assert_eq!(geometry(window), unfocused);

            window.press("shift-tab", cx);
            window.render_frame(cx);
            assert_eq!(window.find(id("use")).focused(), Some(true));
            window.press(key, cx);
            window.render_frame(cx);
            assert_eq!(paw.read(cx).profile.as_ref(), Some(&next));
        });
    }
}

#[gpui_kit::test]
fn local_path_dialog_leaves_grid_stable_and_uses_the_exact_profile(cx: &mut TestAppContext) {
    use gpui_kit::{SharedString, px, size};

    cx.update(gpui_kit::init);
    let files = tempfile::tempdir().unwrap();
    let left = files
        .path()
        .join("first-private-directory-for-duplicate-path")
        .join("Same.yaml");
    let right = files
        .path()
        .join("second-private-directory-for-duplicate-path")
        .join("Same.yaml");
    for path in [&left, &right] {
        std::fs::create_dir(path.parent().unwrap()).unwrap();
        std::fs::write(path, "mode: rule\n").unwrap();
    }
    let mut preferences = Preferences::discover(false).0;
    for path in [&left, &right] {
        preferences.remember(false, path).unwrap();
    }
    let fixture = (left.clone(), right.clone());
    let holder = Rc::new(RefCell::new(None));
    let capture = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            Some(std::path::PathBuf::from("/fixture/render-only-meow")),
            Some(fixture.1.clone()),
            (Page::Profiles, Locale::En),
            false,
            (preferences, None),
            window,
            cx,
        );
        paw.update(cx, |paw, _| {
            paw.snapshot.engine = EngineStatus::Running { mixed_port: 17890 };
            paw.snapshot.profile = Some(fixture.0);
        });
        *capture.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().expect("test-owned Profiles");
    ui.simulate_resize(size(px(1120.), px(738.)));
    let id = |prefix, path: &std::path::Path| SharedString::from(format!("{prefix}:{path:?}"));
    let left_card = id("profile-card", &left);
    let right_card = id("profile-card", &right);
    let path_painted = |window: &gpui_kit::Window, path: &std::path::Path| {
        gpui_kit::base::test_support::texts(window)
            .iter()
            .any(|text| text.visible() && text.text() == path.to_string_lossy())
    };
    let collapsed = ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        assert!(window.try_find(id("profile-path-toggle", &left)).is_none());
        assert!(window.try_find("profile-path-details").is_none());
        assert!(!path_painted(window, &left) && !path_painted(window, &right));
        window.find(left_card.clone()).bounds()
    });
    for (path, other) in [(&left, &right), (&right, &left)] {
        ui.update(|window, cx| {
            click_profile_menu(
                window,
                id("profile-more", path),
                Locale::En.message(Message::ShowProfilePath),
                cx,
            );
        });
        ui.run_until_parked();
        ui.update(|window, cx| {
            window.render_frame(cx);
            assert!(window.find("profile-path-details").visible());
            assert!(path_painted(window, path) && !path_painted(window, other));
            assert_eq!(window.find(left_card.clone()).bounds(), collapsed);
            window.click("copy-path", cx);
            assert_eq!(
                cx.read_from_clipboard()
                    .and_then(|item| item.text())
                    .as_deref(),
                path.to_str()
            );
            window.press("escape", cx);
        });
        ui.run_until_parked();
    }
    ui.update(|window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("profile-path-details").is_none());
        assert_eq!(window.find(left_card).bounds(), collapsed);
        assert!(window.find(right_card).visible());
        assert_eq!(paw.read(cx).snapshot.profile.as_ref(), Some(&left));
        assert_eq!(paw.read(cx).profile.as_ref(), Some(&right));
    });
}

#[gpui_kit::test]
fn profile_apply_failure_keeps_current_and_next_session_and_surfaces_the_error(
    cx: &mut TestAppContext,
) {
    use gpui_kit::SharedString;
    cx.update(gpui_kit::init);
    let files = tempfile::tempdir().unwrap();
    let current = files.path().join("Current.yaml");
    let next = files.path().join("Next.yaml");
    for path in [&current, &next] {
        std::fs::write(path, "rules: []\n").unwrap();
    }
    let mut prefs = Preferences::open(files.path().join("preferences.json")).unwrap();
    prefs.remember(false, &current).unwrap();
    prefs.remember(false, &next).unwrap();
    let active = current.clone();
    let staged = next.clone();
    let holder = Rc::new(RefCell::new(None));
    let capture = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            Some("/fixture/render-only-meow".into()),
            Some(staged),
            (Page::Profiles, Locale::En),
            false,
            (prefs, None),
            window,
            cx,
        );
        paw.update(cx, |paw, _| {
            paw.snapshot.engine = EngineStatus::Running { mixed_port: 17890 };
            paw.snapshot.profile = Some(active);
            paw.snapshot.provider_error = Some("Previous provider error".into());
            paw.snapshot.action_error = Some("Could not reload profile".into());
        });
        *capture.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        assert!(
            gpui_kit::base::test_support::texts(window)
                .iter()
                .any(|text| { text.visible() && text.text() == "Could not reload profile" })
        );
        assert_eq!(paw.read(cx).snapshot.profile.as_ref(), Some(&current));
        assert_eq!(paw.read(cx).profile.as_ref(), Some(&next));

        paw.update(cx, |paw, cx| {
            paw.pending_start_epoch = Some(paw.snapshot.probe_epoch);
            cx.notify();
        });
        window.render_frame(cx);
        assert!(
            window
                .try_find(SharedString::from(format!("profile-use:{current:?}")))
                .is_none()
        );
    });
}

#[gpui_kit::test]
fn subscription_confirmations_can_reopen_after_rebinding_the_window(cx: &mut TestAppContext) {
    use gpui_kit::SharedString;
    use meow_paw::{
        subscription::Download,
        subscription_store::{RefreshPolicy, SubscriptionStore},
    };

    cx.update(gpui_kit::init);
    let temp = tempfile::tempdir().unwrap();
    let preference_path = temp.path().join("preferences.json");
    let preferences = Preferences::open(preference_path.clone()).unwrap();
    let mut store = SubscriptionStore::new(preferences.subscription_dir().unwrap());
    let id = store
        .import(
            "https://example.invalid/rebind",
            Download {
                yaml: "proxies: [{name: Fixture, type: direct}]\n".into(),
                suggested_interval_minutes: None,
                user_info: None,
                suggested_name: Some("Fixture".into()),
                web_page_url: None,
            },
            RefreshPolicy::default(),
        )
        .unwrap();
    let menu = SharedString::from(format!("profile-more:{:?}", store.record_path(id)));
    for (message, panel) in [
        (Message::RenameSubscription, "rename-editor"),
        (Message::RemoveSubscription, "removal-confirmation"),
    ] {
        let holder = Rc::new(RefCell::new(None));
        let capture = holder.clone();
        let prefs = Preferences::open(preference_path.clone()).unwrap();
        let (_, ui) = cx.add_window_view(move |window, cx| {
            let paw = open(
                None,
                None,
                (Page::Profiles, Locale::En),
                false,
                (prefs, None),
                window,
                cx,
            );
            *capture.borrow_mut() = Some(paw.clone());
            gpui_kit::base::Root::new(paw, window, cx)
        });
        ui.run_until_parked();
        ui.update(|window, cx| {
            window.activate_window();
            window.render_frame(cx);
            click_profile_menu(window, menu.clone(), Locale::En.message(message), cx);
        });
        ui.run_until_parked();
        ui.update(|window, cx| {
            window.render_frame(cx);
            assert!(window.find(panel).visible());
            window.remove_window();
        });
        let paw = holder.borrow_mut().take().unwrap();
        let rebound = paw.clone();
        let (_, ui) = cx.add_window_view(move |window, cx| {
            super::rebind_window(&rebound, window, cx);
            gpui_kit::base::Root::new(rebound.clone(), window, cx)
        });
        ui.update(|window, cx| {
            window.activate_window();
            window.render_frame(cx);
            assert!(paw.read(cx).subscription_rename.is_none());
            assert!(paw.read(cx).subscription_removal.is_none());
            click_profile_menu(window, menu.clone(), Locale::En.message(message), cx);
        });
        ui.run_until_parked();
        ui.update(|window, cx| {
            window.render_frame(cx);
            assert!(window.find(panel).visible());
            window.remove_window();
        });
    }
}

#[gpui_kit::test]
fn new_local_profile_registers_a_managed_yaml_copy(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("preferences.json");
    let prefs = Preferences::open(path.clone()).unwrap();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Profiles, Locale::En),
            false,
            (prefs, None),
            window,
            cx,
        );
        gpui_kit::base::Root::new(paw, window, cx)
    });
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        click_profile_menu(
            window,
            "profiles-new".into(),
            Locale::En.message(Message::ProfileNewLocal),
            cx,
        );
    });
    ui.run_until_parked();
    ui.update(|window, cx| {
        window.render_frame(cx);
        window.click("new-local-profile-name", cx);
        window.input("Fixture", cx);
        window.click("create-local-profile", cx);
    });
    ui.run_until_parked();
    let prefs = Preferences::open(path).unwrap();
    let [created] = prefs.profiles() else {
        panic!("expected exactly one created profile")
    };
    assert!(created.starts_with(temp.path().join("local-profiles")));
    assert_eq!(
        created.file_name().and_then(|name| name.to_str()),
        Some("Fixture.yaml")
    );
    assert!(meow_paw::profile::Profile::parse(&std::fs::read_to_string(created).unwrap()).is_ok());
}

#[gpui_kit::test]
fn subscription_rename_and_removal_do_not_expand_the_card(cx: &mut TestAppContext) {
    use gpui_kit::SharedString;
    use meow_paw::{
        subscription::Download,
        subscription_store::{RefreshPolicy, SubscriptionStore},
    };

    cx.update(gpui_kit::init);
    let temp = tempfile::tempdir().unwrap();
    let preferences = Preferences::open(temp.path().join("profiles.json")).unwrap();
    let mut store = SubscriptionStore::new(preferences.subscription_dir().unwrap());
    let id = store
        .import(
            "https://example.invalid/profiles",
            Download {
                yaml: "proxies: [{name: Fixture, type: direct}]\n".into(),
                suggested_interval_minutes: None,
                user_info: None,
                suggested_name: Some("Original".into()),
                web_page_url: None,
            },
            RefreshPolicy::default(),
        )
        .unwrap();
    let path = store.record_path(id);
    let card = SharedString::from(format!("profile-card:{path:?}"));
    let menu = SharedString::from(format!("profile-more:{path:?}"));
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            None,
            (Page::Profiles, Locale::En),
            false,
            (preferences, None),
            window,
            cx,
        );
        gpui_kit::base::Root::new(paw, window, cx)
    });
    ui.run_until_parked();
    let height = ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        let height = window.find(card.clone()).bounds().size.height;
        assert!(
            window
                .try_find(SharedString::from(format!("profile-usage:{path:?}")))
                .is_none()
        );
        assert!(
            gpui_kit::base::test_support::texts(window)
                .iter()
                .any(|text| {
                    text.visible()
                        && text.text() == Locale::En.message(Message::SubscriptionManualOnly)
                })
        );
        click_profile_menu(
            window,
            menu.clone(),
            Locale::En.message(Message::RenameSubscription),
            cx,
        );
        height
    });
    ui.run_until_parked();
    ui.update(|window, cx| {
        window.simulate_next_frame(cx);
        window.render_frame(cx);
        assert!(window.find("rename-editor").visible());
        assert_eq!(window.find(card.clone()).bounds().size.height, height);
        window.click("rename-profile-input", cx);
        window.press("ctrl-a", cx);
        window.input("Renamed", cx);
        window.click("rename-profile-save", cx);
    });
    ui.run_until_parked();
    assert_eq!(store.metadata(id).unwrap().name.as_deref(), Some("Renamed"));
    ui.update(|window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("rename-editor").is_none());
        click_profile_menu(
            window,
            menu,
            Locale::En.message(Message::RemoveSubscription),
            cx,
        );
    });
    ui.run_until_parked();
    ui.update(|window, cx| {
        window.render_frame(cx);
        assert!(window.find("removal-confirmation").visible());
        assert_eq!(window.find(card.clone()).bounds().size.height, height);
        window.click("confirm-profile-removal", cx);
    });
    ui.run_until_parked();
    assert!(!path.exists());
    ui.update(|window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(card).is_none());
        assert!(window.try_find("removal-confirmation").is_none());
    });
}

#[gpui_kit::test]
fn subscription_import_completion_does_not_stage_or_apply_the_new_record(cx: &mut TestAppContext) {
    use gpui_kit::{SharedString, px, size};
    use meow_paw::{
        subscription::{Download, SubscriptionUserInfo, TrafficUsage},
        subscription_store::{RefreshPolicy, SubscriptionStore},
    };

    cx.update(gpui_kit::init);
    let temp = tempfile::tempdir().unwrap();
    let current = temp.path().join("Current.yaml");
    std::fs::write(&current, "mode: direct\n").unwrap();
    let mut preferences = Preferences::open(temp.path().join("preferences.json")).unwrap();
    preferences.remember(false, &current).unwrap();
    let holder = Rc::new(RefCell::new(None));
    let capture = holder.clone();
    let running = current.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            Some(running.clone()),
            (Page::Profiles, Locale::En),
            false,
            (preferences, None),
            window,
            cx,
        );
        paw.update(cx, |paw, _| {
            paw.snapshot.engine = EngineStatus::Running { mixed_port: 17890 };
            paw.snapshot.profile = Some(running);
            paw.subscription_entry_open = true;
            paw.subscription_busy = true;
        });
        *capture.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();
    let mut store = SubscriptionStore::new(temp.path().join("subscriptions"));
    let marker = "fixture-only-marker";
    let url = format!("https://127.0.0.1/profile?token={marker}");
    let id = store
        .import(
            &url,
            Download {
                yaml: "proxies: [{name: Fixture, type: direct}]\n".into(),
                suggested_interval_minutes: Some(120),
                user_info: Some(SubscriptionUserInfo {
                    traffic: Some(TrafficUsage {
                        used_bytes: 250,
                        total_bytes: 1000,
                    }),
                    expires_unix: Some(1_800_000_000),
                }),
                suggested_name: Some("Work Subscription 工作与日常网络".repeat(3)),
                web_page_url: None,
            },
            RefreshPolicy::default(),
        )
        .unwrap();
    let path = store.record_path(id);
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        let input = paw.read(cx).subscription_url.clone().unwrap();
        input.update(cx, |input, cx| input.set_value(url, window, cx));
        paw.update(cx, |paw, cx| {
            paw.finish_subscription_import(
                Ok((path.clone(), store.metadata(id).ok())),
                paw.subscription_url_revision,
                Some(window),
                cx,
            );
        });
        window.render_frame(cx);
        let state = paw.read(cx);
        assert!(!state.subscription_entry_open);
        assert!(input.read(cx).value().is_empty());
        let meter = window.find(gpui_kit::SharedString::from(format!(
            "profile-usage:{path:?}"
        )));
        assert_eq!(meter.role(), Some(gpui_kit::Role::ProgressIndicator));
        let label = state
            .locale
            .subscription_usage(&super::bytes(250), &super::bytes(1000));
        assert_eq!(meter.label(), Some(label.as_str()));
        assert_eq!(state.subscription_paths, vec![path.clone()]);
        assert_eq!(state.subscription_notice, Some(Message::SubscriptionSaved));
        assert_eq!(state.profile.as_ref(), Some(&current));
        assert_eq!(state.snapshot.profile.as_ref(), Some(&current));
        assert!(state.snapshot.applying_profile.is_none());
        assert!(
            gpui_kit::base::test_support::texts(window)
                .iter()
                .all(|text| !text.text().contains(marker))
        );
    });

    ui.update(|window, cx| {
        let filter = paw.read(cx).profile_filter.clone();
        filter.update(cx, |input, cx| {
            input.set_value("Work Subscription", window, cx)
        });
    });
    let id = |name| SharedString::from(format!("profile-{name}:{path:?}"));
    let expiry = Locale::En.subscription_expiry(&super::provider_date(1_800_000_000).unwrap());
    for dark in [false, true] {
        for (width, height) in [(520., 520.), (640., 600.), (760., 738.), (1120., 738.)] {
            ui.simulate_resize(size(px(width), px(height)));
            ui.update(|window, cx| {
                paw.update(cx, |paw, cx| paw.set_dark_preview(dark, cx));
                window.render_frame(cx);
                let card = window.find(id("card")).bounds();
                let title = window.find(id("heading")).bounds();
                let menu = window.find(id("more")).bounds();
                let usage = window.find(id("usage"));
                assert!(card.right() < px(width));
                assert!(title.right() < menu.left());
                assert!(card.contains(&usage.bounds().center()));
                assert!(
                    gpui_kit::base::test_support::texts(window)
                        .iter()
                        .any(|text| { text.visible() && text.text() == expiry })
                );
            });
        }
    }
}

#[gpui_kit::test]
fn profile_toolbar_and_odd_card_grid_follow_the_viewport_in_both_locales(cx: &mut TestAppContext) {
    use gpui_kit::{SharedString, px, size};

    cx.update(gpui_kit::init);
    let files = tempfile::tempdir().unwrap();
    let names = [
        "A-\u{65e5}\u{5e38}-Operations-Long-Long-Long-Long-Long-Long.yaml",
        "B-\u{529e}\u{516c}-Office.yaml",
        "C-\u{5907}\u{7528}-Backup.yaml",
        "D-Travel.yaml",
    ];
    let paths = names.map(|name| files.path().join(name));
    for path in &paths {
        std::fs::write(path, "rules: []\n").unwrap();
    }
    let ids = paths
        .each_ref()
        .map(|p| SharedString::from(format!("profile-card:{p:?}")));

    for locale in [Locale::En, Locale::ZhCn] {
        let mut preferences = Preferences::discover(false).0;
        for path in &paths {
            preferences.remember(false, path).unwrap();
        }
        let selected = paths[0].clone();
        let (_, ui) = cx.add_window_view(move |window, cx| {
            let paw = open(
                None,
                Some(selected),
                (Page::Profiles, locale),
                false,
                (preferences, None),
                window,
                cx,
            );
            gpui_kit::base::Root::new(paw, window, cx)
        });
        for (width, height, columns) in [
            (520., 1080., 1),
            (640., 1080., 1),
            (710., 1080., 2),
            (748., 1080., 2),
            (760., 1080., 2),
            (820., 1080., 2),
            (1008., 738., 2),
            (1120., 1080., 3),
        ] {
            ui.simulate_resize(size(px(width), px(height)));
            ui.update(|window, cx| {
                window.activate_window();
                window.render_frame(cx);
                let toolbar = window.find("profiles-toolbar").bounds();
                let actions = window.find("profiles-source-actions").bounds();
                let filter = window.find("profiles-filter-field").bounds();
                assert!(actions.origin.y <= filter.origin.y);
                assert!(actions.origin.x >= toolbar.origin.x);
                assert!(window.try_find("profiles-selected-label").is_none());
                assert!(
                    filter.origin.x + filter.size.width <= toolbar.origin.x + toolbar.size.width
                );

                let mut cards = ids.each_ref().map(|id| window.find(id.clone()).bounds());
                cards.sort_by(|a, b| {
                    a.origin
                        .y
                        .partial_cmp(&b.origin.y)
                        .unwrap()
                        .then_with(|| a.origin.x.partial_cmp(&b.origin.x).unwrap())
                });
                let first = cards[0];
                assert!(first.origin.y + first.size.height <= px(height));
                assert!(toolbar.origin.y + toolbar.size.height <= first.origin.y);
                for (index, card) in cards.into_iter().enumerate() {
                    assert!(card.origin.x + card.size.width <= px(width));
                    assert!((card.size.width - first.size.width).as_f32().abs() <= 1.);
                    if index < columns {
                        assert_eq!(card.origin.y, first.origin.y);
                        if index != 0 {
                            let prev = cards[index - 1];
                            let gap = card.origin.x - prev.origin.x - prev.size.width;
                            assert!((gap - px(8.)).as_f32().abs() <= 1.);
                        }
                    } else {
                        assert!(card.origin.y >= first.origin.y + first.size.height);
                        assert_eq!(card.origin.x, cards[index % columns].origin.x);
                    }
                }
            });
        }
    }
}

#[gpui_kit::test]
fn profiles_toolbar_is_permanent_and_first_card_is_compact(cx: &mut TestAppContext) {
    use gpui_kit::{ClipboardItem, SharedString, px, size};
    cx.update(gpui_kit::init);
    let fixture = tempfile::tempdir().unwrap();
    let path = fixture
        .path()
        .join("示例-Work-Profile-With-A-Long-Name.yaml");
    std::fs::write(&path, "rules: []\n").unwrap();
    for locale in [Locale::En, Locale::ZhCn] {
        let mut preferences = Preferences::open(fixture.path().join("prefs.json")).unwrap();
        preferences.remember(false, &path).unwrap();
        let selected = path.clone();
        let holder = Rc::new(RefCell::new(None));
        let capture = holder.clone();
        let (_, ui) = cx.add_window_view(move |window, cx| {
            let paw = open(
                Some(std::path::PathBuf::from("/fixture/render-only-meow")),
                Some(selected.clone()),
                (Page::Profiles, locale),
                false,
                (preferences, None),
                window,
                cx,
            );
            paw.update(cx, |paw, _| {
                paw.snapshot.engine = EngineStatus::Running { mixed_port: 17890 };
                paw.snapshot.profile = Some(selected);
            });
            *capture.borrow_mut() = Some(paw.clone());
            gpui_kit::base::Root::new(paw, window, cx)
        });
        let paw = holder.borrow_mut().take().unwrap();
        for width in [520., 640., 760., 1120.] {
            ui.simulate_resize(size(px(width), px(520.)));
            ui.update(|window, cx| {
                window.activate_window();
                window.render_frame(cx);
                let card = window
                    .find(SharedString::from(format!("profile-card:{path:?}")))
                    .bounds();
                let apply = window
                    .find(SharedString::from(format!("profile-apply:{path:?}")))
                    .bounds();
                let row = window.find("profiles-source-actions").bounds();
                for control in [
                    "subscription-entry",
                    "paste-subscription-url",
                    "confirm-subscription",
                    "profiles-new",
                ] {
                    let bounds = window.find(control).bounds();
                    assert_eq!(bounds.size.height, px(32.), "{width}px {control}");
                    assert_eq!(bounds.center().y, row.center().y, "{width}px {control}");
                }
                assert!(window.try_find("profiles-yaml-drop-receiver").is_none());
                assert!(
                    card.top() < px(230.) && (px(82.)..=px(132.)).contains(&card.size.height),
                    "{card:?}"
                );
                assert!(apply.size.width >= card.size.width - px(6.));
                let heading = window
                    .find(SharedString::from(format!("profile-heading:{path:?}")))
                    .bounds();
                let menu = window
                    .find(SharedString::from(format!("profile-more:{path:?}")))
                    .bounds();
                assert!(heading.right() < menu.left());
                assert!(
                    gpui_kit::base::test_support::texts(window)
                        .iter()
                        .any(|text| {
                            text.visible() && text.text() == locale.message(Message::Reload)
                        })
                );
                let status = SharedString::from(format!("profile-status:{path:?}"));
                assert!(window.find(status).visible());
            });
        }
        ui.update(|window, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(
                "  https://example.invalid/subscription  ".into(),
            ));
            window.click("paste-subscription-url", cx);
            let input = paw.read(cx).subscription_url.as_ref().unwrap();
            assert_eq!(
                input.read(cx).value().as_ref(),
                "https://example.invalid/subscription"
            );
            assert!(input.focus_handle(cx).is_focused(window));
        });
    }
}

#[gpui_kit::test]
fn cold_profile_apply_requires_known_target_and_only_one_attempt(cx: &mut TestAppContext) {
    use super::ProfileApplyIntent;
    use gpui_kit::SharedString;
    use std::{
        net::TcpListener,
        num::NonZeroU16,
        path::PathBuf,
        time::{Duration, Instant},
    };

    cx.update(gpui_kit::init);
    let files = tempfile::tempdir().unwrap();
    let profile = files.path().join("First.yaml");
    std::fs::write(&profile, "mode: rule\nrules: ['MATCH,DIRECT']\n").unwrap();
    let occupied = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = NonZeroU16::new(occupied.local_addr().unwrap().port()).unwrap();
    for binary in [None, Some(PathBuf::from("/bin/false"))] {
        let enabled = binary.is_some();
        let holder = Rc::new(RefCell::new(None));
        let capture = holder.clone();
        let selected = profile.clone();
        let mut preferences = Preferences::discover(false).0;
        preferences.set_mixed_port_override(Some(port));
        let (_, ui) = cx.add_window_view(move |window, cx| {
            let paw = open(
                binary,
                Some(selected),
                (Page::Profiles, Locale::En),
                false,
                (preferences, None),
                window,
                cx,
            );
            *capture.borrow_mut() = Some(paw.clone());
            gpui_kit::base::Root::new(paw, window, cx)
        });
        let paw = holder.borrow_mut().take().unwrap();
        let apply = SharedString::from(format!("profile-apply:{profile:?}"));
        ui.update(|window, cx| {
            window.activate_window();
            window.render_frame(cx);
            if !enabled {
                assert!(window.try_find(apply.clone()).is_none());
                assert!(window.find("profile-engine-settings").visible());
                return;
            }
            assert_eq!(window.find(apply.clone()).label(), Some("Apply: First.yaml"));
            let epoch = paw.read(cx).desktop.as_ref().unwrap().snapshot().probe_epoch;
            paw.update(cx, |paw, _| {
                paw.apply_local_profile(files.path().join("removed.yaml"), ProfileApplyIntent::Cold(epoch));
                paw.apply_local_profile(profile.clone(), ProfileApplyIntent::Cold(epoch.wrapping_add(1)));
                assert!(paw.pending_start_epoch.is_none());
                assert_eq!(paw.desktop.as_ref().unwrap().snapshot().probe_epoch, epoch);
            });
            window.click(apply.clone(), cx);
            paw.update(cx, |paw, _| {
                // Replaying the exact rendered request must not queue another
                // launch, whether or not the worker consumed the first one.
                paw.apply_local_profile(profile.clone(), ProfileApplyIntent::Cold(epoch));
                let desktop = paw.desktop.as_ref().unwrap();
                let deadline = Instant::now() + Duration::from_secs(3);
                loop {
                    let snapshot = desktop.snapshot();
                    if matches!(snapshot.engine, EngineStatus::MixedPortInUse { port: p } if p == port.get()) {
                        assert_eq!(snapshot.probe_epoch, epoch.wrapping_add(1));
                        assert_eq!(snapshot.profile.as_ref(), Some(&profile));
                        break;
                    }
                    assert!(Instant::now() < deadline, "expected occupied-port state, got {:?}", snapshot.engine);
                    std::thread::sleep(Duration::from_millis(10));
                }
                let original = occupied.local_addr().unwrap();
                assert_eq!(original.port(), port.get());
                assert!(TcpListener::bind(original).is_err());
            });
        });
    }
}

#[gpui_kit::test]
#[ignore = "requires the real pinned native Meow fixture and an isolated network"]
fn real_profile_apply_starts_and_reloads_owned_meow(cx: &mut TestAppContext) {
    use gpui_kit::{SharedString, px, size};
    use std::{
        io::{Read, Write},
        net::{Ipv4Addr, TcpListener, TcpStream},
        num::NonZeroU16,
        path::{Path, PathBuf},
        time::{Duration, Instant},
    };

    fn wait_for<T>(mut probe: impl FnMut() -> Option<T>) -> T {
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(value) = probe() {
                return value;
            }
            assert!(Instant::now() < deadline, "Meow test receipt timed out");
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    fn owned_pid(executable: &Path) -> Option<u32> {
        std::fs::read_dir("/proc/self/task")
            .ok()?
            .filter_map(Result::ok)
            .filter_map(|entry| std::fs::read_to_string(entry.path().join("children")).ok())
            .flat_map(|text| {
                text.split_whitespace()
                    .filter_map(|s| s.parse::<u32>().ok())
                    .collect::<Vec<_>>()
            })
            .find(|pid| {
                std::fs::read_link(format!("/proc/{pid}/exe")).is_ok_and(|path| path == executable)
            })
    }

    fn proxy_status(proxy: u16, origin: u16) -> Option<u16> {
        let mut client = TcpStream::connect_timeout(
            &(Ipv4Addr::LOCALHOST, proxy).into(),
            Duration::from_millis(250),
        )
        .ok()?;
        client
            .set_read_timeout(Some(Duration::from_millis(500)))
            .ok()?;
        write!(client,
               "GET http://127.0.0.1:{origin}/profile-apply-proof HTTP/1.1\r\nHost: 127.0.0.1:{origin}\r\nConnection: close\r\n\r\n"
        ).ok()?;
        let mut response = String::new();
        client.read_to_string(&mut response).ok()?;
        response.split_whitespace().nth(1)?.parse().ok()
    }

    fn profile(path: &Path, rule: &str) {
        std::fs::write(path, format!(
            "mode: rule\nallow-lan: false\nbind-address: '127.0.0.1'\ndns: {{enable: false}}\ntun: {{enable: false}}\nrules: ['MATCH,{rule}']\n"
        )).unwrap();
    }

    cx.update(gpui_kit::init);
    let dir = tempfile::tempdir().unwrap();
    let cli =
        PathBuf::from(std::env::var_os("PAW_PINNED_MEOW_TEST_BIN").expect("pinned Meow fixture"));
    let cli = cli.canonicalize().unwrap();
    let initial = dir.path().join("Fixture.yaml");
    profile(&initial, "DIRECT");
    let origin = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let origin_port = origin.local_addr().unwrap().port();
    let reserve = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let proxy_port = NonZeroU16::new(reserve.local_addr().unwrap().port()).unwrap();
    drop(reserve);
    let response = std::thread::spawn(move || {
        origin.set_nonblocking(true).unwrap();
        let mut socket = wait_for(|| origin.accept().ok().map(|(socket, _)| socket));
        socket.set_nonblocking(false).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut request = [0; 4096];
        let request_len = socket.read(&mut request).unwrap();
        assert!(String::from_utf8_lossy(&request[..request_len]).contains("/profile-apply-proof"));
        write!(
            socket,
            "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK"
        )
        .unwrap();
    });

    let holder = Rc::new(RefCell::new(None));
    let capture = holder.clone();
    let exe = cli.clone();
    let path = initial.clone();
    let mut preferences = Preferences::discover(false).0;
    preferences.set_mixed_port_override(Some(proxy_port));
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            Some(exe),
            Some(path),
            (Page::Profiles, Locale::En),
            false,
            (preferences, None),
            window,
            cx,
        );
        *capture.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();
    ui.simulate_resize(size(px(1120.), px(738.)));
    let apply = SharedString::from(format!("profile-apply:{initial:?}"));
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        assert!(owned_pid(&cli).is_none());
        assert!(proxy_status(proxy_port.get(), origin_port).is_none());
        let action = window.find(apply.clone());
        assert_eq!(action.label(), Some("Apply: Fixture.yaml"));
        let bounds = action.bounds();
        assert!(bounds.origin.x <= px(260.) && bounds.origin.x + bounds.size.width > px(260.));
        eprintln!("1120x738 first Apply button: {bounds:?}");
        window.click(apply.clone(), cx);
        let pid = paw.update(cx, |paw, cx| {
            let pid = wait_for(|| {
                let snapshot = paw.desktop.as_ref().unwrap().snapshot();
                matches!(snapshot.engine, EngineStatus::Running { mixed_port } if mixed_port == proxy_port.get())
                    .then(|| owned_pid(&cli)).flatten()
            });
            paw.refresh();
            cx.notify();
            pid
        });
        assert_eq!(proxy_status(proxy_port.get(), origin_port), Some(200));
        profile(&initial, "REJECT");
        window.render_frame(cx);
        assert_eq!(window.find(apply.clone()).label(), Some("Reload: Fixture.yaml"));
        window.click(apply.clone(), cx);
        wait_for(|| (proxy_status(proxy_port.get(), origin_port) == Some(502)).then_some(()));
        assert_eq!(owned_pid(&cli), Some(pid), "live apply must keep the owned child");
        std::fs::write(&initial, "proxies: [").unwrap();
        paw.update(cx, |paw, cx| {
            paw.refresh();
            cx.notify();
        });
        window.render_frame(cx);
        window.click(apply, cx);
        let error = paw.update(cx, |paw, cx| {
            let desktop = paw.desktop.as_ref().unwrap();
            let error = wait_for(|| desktop.snapshot().action_error.clone());
            paw.refresh();
            cx.notify();
            error
        });
        window.render_frame(cx);
        assert_eq!(paw.read(cx).snapshot.profile.as_ref(), Some(&initial));
        assert_eq!(paw.read(cx).profile.as_ref(), Some(&initial));
        assert!(gpui_kit::base::test_support::texts(window).iter().any(|text| {
            text.visible() && text.text() == error.as_str()
        }));
        assert_eq!(proxy_status(proxy_port.get(), origin_port), Some(502));
        assert_eq!(owned_pid(&cli), Some(pid), "rejected reload must keep the owned child");
        paw.update(cx, |paw, cx| paw.request_quit(cx));
        wait_for(|| owned_pid(&cli).is_none().then_some(()));
        assert!(proxy_status(proxy_port.get(), origin_port).is_none(), "owned listener survived quit");
    });
    response.join().unwrap();
}

#[gpui_kit::test]
fn profiles_distinguishes_no_profiles_from_filtered_out_profiles(cx: &mut TestAppContext) {
    use super::EmptyArt;
    use gpui_kit::{SharedString, px, size};
    use std::path::Path;

    cx.update(gpui_kit::init);
    let files = tempfile::tempdir().unwrap();
    let path = files.path().join("Fixture.yaml");
    std::fs::write(&path, "rules: []\n").unwrap();

    for locale in [Locale::En, Locale::ZhCn] {
        for selected in [None, Some(path.as_path())] {
            let missing_config = ("empty-state-art", EmptyArt::MissingConfig as usize);
            let no_matches = ("empty-state-art", EmptyArt::NoMatches as usize);
            let card = SharedString::from(format!("profile-card:{path:?}"));
            let selected = selected.map(Path::to_path_buf);
            let mut preferences = Preferences::default();
            if let Some(path) = &selected {
                preferences.remember(false, path).unwrap();
            }
            let holder = Rc::new(RefCell::new(None));
            let capture = holder.clone();
            let has_profile = selected.is_some();
            let (_, ui) = cx.add_window_view(move |window, cx| {
                let paw = open(
                    None,
                    selected,
                    (Page::Profiles, locale),
                    false,
                    (preferences, None),
                    window,
                    cx,
                );
                *capture.borrow_mut() = Some(paw.clone());
                gpui_kit::base::Root::new(paw, window, cx)
            });
            let paw = holder.borrow_mut().take().unwrap();
            ui.simulate_resize(size(px(1008.), px(738.)));
            ui.update(|window, cx| {
                window.activate_window();
                window.render_frame(cx);
                let toolbar = window.find("profiles-toolbar");
                assert!(toolbar.visible());
                assert!(toolbar.bounds().origin.y + toolbar.bounds().size.height <= px(738.));
                if has_profile {
                    assert!(window.find(card.clone()).visible());
                    let filter = paw.read(cx).profile_filter.clone();
                    filter.update(cx, |input, cx| {
                        input.set_value("fixture-does-not-match", window, cx);
                    });
                    window.render_frame(cx);
                    let panel = window.find("profiles-no-matches");
                    assert!(panel.visible());
                    assert!(panel.bounds().size.height < px(110.));
                    assert_eq!(
                        window.find(no_matches).bounds().size,
                        size(px(28.), px(28.))
                    );
                    assert!(window.try_find(missing_config).is_none());
                    assert!(window.try_find("profiles-empty").is_none());
                    assert!(window.try_find(card.clone()).is_none());
                    window.click("empty-clear-search", cx);
                    window.render_frame(cx);
                    assert!(window.find(card.clone()).visible());
                    assert!(filter.read(cx).value().is_empty());
                    assert!(filter.read(cx).focus_handle(cx).is_focused(window));
                } else {
                    let panel = window.find("profiles-empty");
                    assert!(panel.visible());
                    assert!(panel.bounds().size.height < px(110.));
                    assert_eq!(
                        window.find(missing_config).bounds().size,
                        size(px(28.), px(28.))
                    );
                    assert!(window.try_find(no_matches).is_none());
                    assert!(window.try_find("profiles-no-matches").is_none());
                }
            });
        }
    }
}

#[gpui_kit::test]
fn runtime_settings_require_opt_in_and_close_when_session_changes(cx: &mut TestAppContext) {
    use meow_paw::engine::controller::RoutingMode;

    cx.update(gpui_kit::init);
    let files = tempfile::tempdir().unwrap();
    let profile = files.path().join("Private.yaml");
    let token = "fixture-credential-must-not-render";
    std::fs::write(&profile, format!("secret: {token}\n")).unwrap();
    let holder = Rc::new(RefCell::new(None));
    let capture = holder.clone();
    let (_, ui) = cx.add_window_view(move |window, cx| {
        let paw = open(
            None,
            Some(profile.clone()),
            (Page::Profiles, Locale::En),
            false,
            (Preferences::discover(false).0, None),
            window,
            cx,
        );
        paw.update(cx, |paw, _| {
            paw.snapshot.engine = EngineStatus::Running { mixed_port: 17890 };
            paw.snapshot.profile = Some(profile);
            paw.snapshot.mode = Some(RoutingMode::Rule);
            paw.snapshot.probe_epoch = 4;
        });
        *capture.borrow_mut() = Some(paw.clone());
        gpui_kit::base::Root::new(paw, window, cx)
    });
    let paw = holder.borrow_mut().take().unwrap();
    ui.update(|window, cx| {
        window.activate_window();
        window.render_frame(cx);
        assert!(window.try_find("runtime-settings-preview").is_none());
        window.click("toggle-runtime-settings", cx);
        window.render_frame(cx);
        assert!(window.find("runtime-settings-preview").visible());
        let texts = gpui_kit::base::test_support::texts(window);
        assert!(texts.iter().all(|text| !text.text().contains(token)));
        paw.update(cx, |paw, cx| {
            paw.snapshot.probe_epoch += 1;
            cx.notify();
        });
        window.render_frame(cx);
        assert!(window.try_find("runtime-settings-preview").is_none());
    });
}
