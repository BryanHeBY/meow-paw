//! Small, decorative illustrations for empty states, separate from Paw's brand.
use super::*;

#[derive(Clone, Copy)]
pub(super) enum Art {
    MissingConfig,
    NoMatches,
    Waiting,
    Unavailable,
    NoRoutes,
    NoConnections,
    NoLogs,
    NoTelemetry,
    #[cfg(any(test, not(any(target_os = "linux", target_os = "macos", windows))))]
    Unsupported,
}

impl Art {
    /// Reuse the attributed GPUI Kit assets already registered in PawAssets.
    pub(super) fn asset(self) -> &'static str {
        match self {
            Self::MissingConfig => "icons/file-text.svg",
            Self::NoMatches => "icons/search-x.svg",
            Self::Waiting => "icons/clock.svg",
            Self::Unavailable => "icons/wifi-off.svg",
            Self::NoRoutes => "icons/git-branch.svg",
            Self::NoConnections => "icons/globe.svg",
            Self::NoLogs => "icons/list.svg",
            Self::NoTelemetry => "icons/gauge.svg",
            #[cfg(any(test, not(any(target_os = "linux", target_os = "macos", windows))))]
            Self::Unsupported => "icons/radio-tower.svg",
        }
    }
}

pub(super) fn themed_panel(
    palette: Palette,
    art: Art,
    title: &'static str,
    detail: &'static str,
) -> Div {
    themed_panel_with_action(palette, art, title, detail, None)
}

pub(super) fn themed_panel_with_action(
    palette: Palette,
    art: Art,
    title: &'static str,
    detail: &'static str,
    action: Option<AnyElement>,
) -> Div {
    card_surface(palette)
        .px_4()
        .py_4()
        .flex()
        .items_center()
        .gap_3()
        .child(
            div()
                .id(("empty-state-art", art as usize))
                .test_support()
                .flex_shrink_0()
                .size(px(36.))
                .rounded_full()
                .bg(rgb(palette.accent_fill))
                .flex()
                .items_center()
                .justify_center()
                .child(match art {
                    Art::Waiting => gpui_kit::component::spinner::Spinner::new()
                        .color(rgb(palette.accent).into())
                        .into_any_element(),
                    _ => line_icon(art.asset(), palette.accent, 18.).into_any_element(),
                }),
        )
        .child(
            div()
                .min_w_0()
                .flex_1()
                .flex()
                .flex_col()
                .gap_1()
                .child(typography::primary_value(palette, title))
                .child(div().text_sm().text_color(rgb(palette.muted)).child(detail)),
        )
        .when_some(action, |panel, action| {
            panel.child(div().flex_shrink_0().child(action))
        })
}

pub(super) fn centered_panel(
    palette: Palette,
    art: Art,
    title: &'static str,
    detail: &'static str,
    action: Option<AnyElement>,
) -> Div {
    div()
        .w_full()
        .min_h(px(340.))
        .py_8()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .child(
            card_surface(palette)
                .w_full()
                .max_w(px(440.))
                .px_6()
                .py_6()
                .flex()
                .flex_col()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .id(("empty-state-art", art as usize))
                        .test_support()
                        .flex_shrink_0()
                        .size(px(52.))
                        .rounded_full()
                        .bg(rgb(palette.accent_fill))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(match art {
                            Art::Waiting => gpui_kit::component::spinner::Spinner::new()
                                .color(rgb(palette.accent).into())
                                .into_any_element(),
                            _ => line_icon(art.asset(), palette.accent, 24.).into_any_element(),
                        }),
                )
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(palette.text))
                        .text_center()
                        .child(title),
                )
                .child(
                    div()
                        .max_w(px(340.))
                        .text_size(px(13.))
                        .text_color(rgb(palette.muted))
                        .text_center()
                        .child(detail),
                )
                .when_some(action, |panel, action| {
                    panel.child(div().mt_1().child(action))
                }),
        )
}

pub(super) fn clear_search(
    locale: Locale,
    palette: Palette,
    input: &Entity<InputState>,
) -> SemanticButton {
    let input = input.clone();
    let label = locale.message(Message::ClearSearch);
    semantic_secondary_button(palette, "empty-clear-search", label)
        .flex_shrink_0()
        .on_click(move |_, window, cx| {
            input.update(cx, |input, cx| input.set_value("", window, cx));
            input.read(cx).focus_handle(cx).focus(window, cx);
        })
}

#[cfg(test)]
mod tests {
    use super::Art;
    use gpui_kit::AssetSource;
    use std::collections::BTreeSet;

    #[test]
    fn empty_state_illustrations_have_distinct_registered_assets() {
        let mut seen = BTreeSet::new();
        for art in [
            Art::MissingConfig,
            Art::NoMatches,
            Art::Waiting,
            Art::Unavailable,
            Art::NoRoutes,
            Art::NoConnections,
            Art::NoLogs,
            Art::NoTelemetry,
            Art::Unsupported,
        ] {
            let path = art.asset();
            assert_ne!(path, crate::brand::MARK);
            assert!(seen.insert(path), "reused artwork: {path}");
            assert!(
                crate::brand::PawAssets
                    .load(path)
                    .expect("well-formed asset path")
                    .is_some(),
                "unregistered artwork: {path}"
            );
        }
    }
}

#[cfg(all(test, feature = "visual-test", target_os = "linux"))]
mod ui_tests {
    use super::{Art, Locale, Page, open};
    use gpui_kit::{TestAppContext, px, size, test::TestWindowExt};
    use meow_paw::app::EngineStatus;
    use std::{cell::RefCell, rc::Rc};

    extern crate gpui_kit as gpui;

    #[gpui_kit::test]
    fn proxy_empty_state_distinguishes_waiting_from_unavailable(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);

        for locale in [Locale::En, Locale::ZhCn] {
            let holder = Rc::new(RefCell::new(None));
            let capture = holder.clone();
            let (_, ui) = cx.add_window_view(move |window, cx| {
                let paw = open(
                    None,
                    None,
                    (Page::Proxies, locale),
                    false,
                    (crate::preferences::Preferences::default(), None),
                    window,
                    cx,
                );
                *capture.borrow_mut() = Some(paw.clone());
                gpui_kit::base::Root::new(paw, window, cx)
            });
            let paw = holder.borrow_mut().take().expect("test-owned Paw");
            ui.simulate_resize(size(px(1008.), px(738.)));
            ui.update(|window, cx| {
                let waiting = ("empty-state-art", Art::Waiting as usize);
                let unavailable = ("empty-state-art", Art::Unavailable as usize);

                window.activate_window();
                paw.update(cx, |paw, cx| {
                    paw.snapshot.engine = EngineStatus::Starting;
                    paw.snapshot.inventory_stale = false;
                    cx.notify();
                });
                window.render_frame(cx);
                assert!(window.find(waiting).visible());
                assert!(window.try_find(unavailable).is_none());

                paw.update(cx, |paw, cx| {
                    paw.snapshot.engine = EngineStatus::Running { mixed_port: 17890 };
                    paw.snapshot.inventory_stale = true;
                    cx.notify();
                });
                window.render_frame(cx);
                assert!(window.find(unavailable).visible());
                assert!(window.try_find(waiting).is_none());
            });
        }
    }
}
