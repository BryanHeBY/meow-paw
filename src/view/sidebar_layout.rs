//! Shared navigation width policy. Page grids budget for the real rail width.
use gpui_kit::{Pixels, px};

// A labelled rail must fit the longest navigation text without taking
// the remaining page below its usable content width.
// At 748 px the 176 px rail still leaves 540 px for the Home summary
// after page insets. Widening the window must not stack those cards again.
const LABELLED_BREAKPOINT: f32 = 748.;
const FULL_BREAKPOINT: f32 = 820.;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum SidebarLayout {
    Icons,
    Labels,
    Full,
}

impl SidebarLayout {
    pub(super) fn for_viewport(viewport: Pixels) -> Self {
        if viewport < px(LABELLED_BREAKPOINT) {
            Self::Icons
        } else if viewport < px(FULL_BREAKPOINT) {
            Self::Labels
        } else {
            Self::Full
        }
    }

    pub(super) fn width(self) -> Pixels {
        px(match self {
            Self::Icons => 62.,
            Self::Labels => 176.,
            Self::Full => 204.,
        })
    }

    pub(super) fn shows_labels(self) -> bool {
        self != Self::Icons
    }

    // Keep the rail itself at the same width. The all-label medium layout
    // buys room for wider platform fonts from the row's own gutters.
    pub(super) fn row_padding(self) -> Pixels {
        px(match self {
            Self::Icons => 0.,
            Self::Labels => 2.,
            Self::Full => 6.,
        })
    }

    pub(super) fn row_icon_gap(self) -> Pixels {
        px(if self == Self::Labels { 6. } else { 10. })
    }

    pub(super) fn padding(self) -> Pixels {
        px(match self {
            Self::Icons => 8.,
            Self::Labels => 5.,
            Self::Full => 12.,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{SidebarLayout, px};

    #[test]
    fn names_stay_visible_at_practical_window_widths() {
        use SidebarLayout::{Full, Icons, Labels};
        for (viewport, expected, width, labels) in [
            (640., Icons, 62., false),
            (709., Icons, 62., false),
            (710., Icons, 62., false),
            (747., Icons, 62., false),
            (748., Labels, 176., true),
            (760., Labels, 176., true),
            (819., Labels, 176., true),
            (820., Full, 204., true),
            (1120., Full, 204., true),
        ] {
            let actual = SidebarLayout::for_viewport(px(viewport));
            assert_eq!(actual, expected);
            assert_eq!(actual.width(), px(width));
            assert_eq!(actual.shows_labels(), labels);
            if actual == Labels {
                let icon = px(18.);
                let border = px(1.);
                let label_budget = actual.width()
                    - actual.padding() * 2.
                    - actual.row_padding() * 2.
                    - actual.row_icon_gap()
                    - icon
                    - border;
                assert_eq!(label_budget, px(137.));
            }
            // Even just above each width jump the content remains usable.
            assert!(px(viewport) - actual.width() - px(32.) >= px(500.));
        }
    }
}

#[cfg(all(test, feature = "visual-test", target_os = "linux"))]
mod native_tests {
    use super::super::{Page, open};
    use crate::preferences::Preferences;
    use gpui_kit::{
        TestAppContext, px, size,
        test::{TestEventExt, TestQueryExt, TestWindowExt},
    };
    use meow_paw::i18n::Locale;

    extern crate gpui_kit as gpui;

    #[gpui_kit::test]
    fn navigation_reorders_without_switching_and_can_return_to_auto_width(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (_, ui) = cx.add_window_view(|window, cx| {
            let paw = open(
                None,
                None,
                (Page::Overview, Locale::En),
                false,
                (Preferences::discover(false).0, None),
                window,
                cx,
            );
            gpui_kit::base::Root::new(paw, window, cx)
        });
        ui.simulate_resize(size(px(1120.), px(738.)));
        ui.update(|window, cx| {
            window.activate_window();
            window.render_frame(cx);
            let logs = ("paw-nav", Page::Logs as usize);
            let proxies = ("paw-nav", Page::Proxies as usize);
            window.drag_to(logs, proxies, cx);
            assert!(window.find(logs).bounds().origin.y < window.find(proxies).bounds().origin.y);
            assert!(window.find(("paw-page", Page::Overview as usize)).visible());
        });
        for (action, expected_width) in [
            ("Collapse sidebar", 62.),
            ("Use automatic sidebar width", 204.),
        ] {
            ui.run_until_parked();
            ui.update(|window, cx| {
                window.click("sidebar-options", cx);
                let point = window.find_by_label(action).bounds().center();
                window.pointer_down(point, gpui_kit::MouseButton::Left, cx);
                window.pointer_up(point, gpui_kit::MouseButton::Left, cx);
                window.render_frame(cx);
                assert_eq!(
                    window.find("paw-sidebar").bounds().size.width,
                    px(expected_width)
                );
            });
        }
    }

    #[gpui_kit::test]
    fn narrow_navigation_keeps_labels_and_client_content_separate(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        for locale in [Locale::En, Locale::ZhCn] {
            let (_, ui) = cx.add_window_view(move |window, cx| {
                let app = open(
                    None,
                    None,
                    (Page::Overview, locale),
                    false,
                    (Preferences::discover(false).0, None),
                    window,
                    cx,
                );
                gpui_kit::base::Root::new(app, window, cx)
            });
            // Compare each rendered label with its unrestricted wide layout,
            // including both the longest English label and short CJK labels.
            let mut wide_label_widths = [px(0.); Page::ALL.len()];
            for (viewport, expected_width, labelled) in [
                (1120., 204., true),
                (640., 62., false),
                (800., 176., true),
                (760., 176., true),
                (820., 204., true),
            ] {
                ui.simulate_resize(size(px(viewport), px(738.)));
                ui.update(|window, cx| {
                    window.activate_window();
                    window.render_frame(cx);
                    let sidebar = window.find("paw-sidebar").bounds();
                    let page = window.find(("paw-page", Page::Overview as usize)).bounds();
                    assert_eq!(sidebar.size.width, px(expected_width));
                    assert!(sidebar.origin.x + sidebar.size.width <= page.origin.x);
                    for (index, destination) in Page::ALL.into_iter().enumerate() {
                        let text = locale.message(destination.message());
                        let label = window.try_find(("paw-nav-label", index));
                        let context =
                            format!("viewport={viewport} locale={locale:?} label={text:?}");
                        assert_eq!(label.is_some(), labelled, "{context}");
                        if let Some(label) = label {
                            let label = label.bounds();
                            eprintln!("{context} rect={label:?} sidebar={sidebar:?}");
                            assert!(
                                label.size.width > px(0.) && label.size.height > px(0.),
                                "{context}"
                            );
                            assert!(label.origin.x >= sidebar.origin.x, "{context}");
                            assert!(label.origin.y >= sidebar.origin.y, "{context}");
                            assert!(
                                label.origin.y + label.size.height
                                    <= sidebar.origin.y + sidebar.size.height,
                                "{context}"
                            );
                            assert!(
                                label.origin.x + label.size.width
                                    <= sidebar.origin.x + sidebar.size.width,
                                "{context}"
                            );
                            if viewport == 1120. {
                                wide_label_widths[index] = label.size.width;
                            } else {
                                assert_eq!(label.size.width, wide_label_widths[index], "{context}");
                            }
                        }
                    }
                });
            }
        }
    }
}
