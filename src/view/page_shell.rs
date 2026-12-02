//! Fixed page actions and filters above an independently scrollable workspace.
use super::*;

#[derive(Clone, Copy, Default, Eq, PartialEq)]
pub(super) enum BodyMode {
    #[default]
    Scrollable,
    FullBleed,
}

#[derive(Default)]
pub(super) struct PageTools {
    pub(super) actions: Option<AnyElement>,
    pub(super) toolbar: Option<AnyElement>,
    pub(super) body_mode: BodyMode,
    pub(super) scroll_top: Option<AnyElement>,
}

pub(super) fn header(
    title: &'static str,
    palette: Palette,
    actions: AnyElement,
) -> impl IntoElement + Styled {
    div()
        .id("page-header")
        .test_support()
        .min_h(px(58.))
        .py_2()
        .flex_shrink_0()
        .bg(rgb(palette.chrome))
        .border_b_1()
        .border_color(rgb(palette.divider))
        .px_4()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            typography::page_title(title)
                .id("page-title")
                .flex_shrink_0()
                .test_support(),
        )
        .child(div().min_w_0().max_w_full().child(actions))
}

pub(super) fn toolbar(content: AnyElement, palette: Palette) -> impl IntoElement + Styled {
    div()
        .id("page-toolbar")
        .test_support()
        .flex_shrink_0()
        .bg(rgb(palette.canvas))
        .border_b_1()
        .border_color(rgb(palette.divider))
        .px_4()
        .py_2()
        .child(content)
}

pub(super) fn search_field(
    id: &'static str,
    input: &Entity<InputState>,
) -> impl IntoElement + Styled {
    div()
        .id(id)
        .test_support()
        .flex_1()
        .min_w(px(132.))
        .child(Input::new(input).cleanable(true))
}

impl Paw {
    pub(super) fn active_page_scroll(&self) -> ScrollHandle {
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if self.page == Page::Proxies {
            return self.proxy_group_scroll.clone();
        }
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if self.page == Page::Rules && self.snapshot.rules.is_some() {
            return self.rules_scroll.0.borrow().base_handle.clone();
        }
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if self.page == Page::Connections {
            return self.connections_scroll.0.borrow().base_handle.clone();
        }
        self.body_scroll[self.page as usize].clone()
    }
}

pub(super) fn scroll_top_button(
    visible: bool,
    locale: Locale,
    palette: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Option<AnyElement> {
    if !visible {
        return None;
    }
    let label = locale.message(Message::BackToTop);
    Some(
        div()
            .absolute()
            .right_3()
            .bottom_3()
            .child(themed_secondary_button(palette, "page-scroll-top", label).on_click(on_click))
            .into_any_element(),
    )
}

pub(super) fn scroll_top(
    scroll: &ScrollHandle,
    locale: Locale,
    palette: Palette,
    cx: &mut Context<Paw>,
) -> Option<AnyElement> {
    let scroll = scroll.clone();
    scroll_top_button(
        scroll.offset().y < px(-120.),
        locale,
        palette,
        cx.listener(move |_, _, _, cx| {
            scroll.set_offset(point(px(0.), px(0.)));
            cx.notify();
        }),
    )
}

/// Check the shell a newly registered page inherits, using the real painted frame.
#[cfg(all(test, feature = "visual-test", target_os = "linux"))]
mod tests {
    extern crate gpui_kit as gpui;
    use crate::{
        preferences::Preferences,
        view::{Locale, Page, open, seed_proxy_fixture},
    };
    use gpui_kit::{
        ElementId, Role, TestAppContext, Window, base::test_support, px, size, test::TestWindowExt,
    };
    use std::{cell::RefCell, rc::Rc};

    fn assert_actions_fit(window: &Window, area: &'static str, context: &str) {
        let Some(surface) = window.try_find(area) else {
            return;
        };
        let surface = surface.bounds();
        let ancestor = ElementId::from(area);
        let entries = test_support::snapshots(window);
        let buttons: Vec<_> = entries
            .iter()
            .filter(|element| {
                element.visible()
                    && element.role() == Some(Role::Button)
                    && element.path().contains(&ancestor)
            })
            .collect();
        for (index, button) in buttons.iter().enumerate() {
            let bounds = button.bounds();
            if area == "page-header" {
                let overlap = bounds.intersect(&window.find("page-title").bounds());
                assert!(
                    overlap.size.width <= px(1.) || overlap.size.height <= px(1.),
                    "{context} title and header button {:?} overlap",
                    button.label()
                );
            }
            assert!(
                bounds.size.width > px(0.)
                    && bounds.size.height > px(0.)
                    && bounds.left() >= surface.left() - px(1.)
                    && bounds.right() <= surface.right() + px(1.)
                    && bounds.top() >= surface.top() - px(1.)
                    && bounds.bottom() <= surface.bottom() + px(1.),
                "{context} {area} {:?} lies outside its toolbar: {bounds:?} vs {surface:?}",
                button.label()
            );
            for other in &buttons[..index] {
                if button.path().starts_with(other.path())
                    || other.path().starts_with(button.path())
                {
                    continue;
                }
                let intersect = bounds.intersect(&other.bounds());
                assert!(
                    intersect.size.width <= px(1.) || intersect.size.height <= px(1.),
                    "{context} {area} sibling buttons {:?} and {:?} overlap by {intersect:?}",
                    button.label(),
                    other.label()
                );
            }
        }
    }

    #[gpui_kit::test]
    fn every_page_keeps_its_header_and_fixed_actions_inside_the_workspace(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        for locale in [Locale::En, Locale::ZhCn] {
            for dark in [false, true] {
                let captured = Rc::new(RefCell::new(None));
                let owner = captured.clone();
                let (_, ui) = cx.add_window_view(move |window, cx| {
                    let paw = open(
                        None,
                        None,
                        (Page::Overview, locale),
                        false,
                        (Preferences::default(), None),
                        window,
                        cx,
                    );
                    paw.update(cx, |paw, cx| paw.set_dark_preview(dark, cx));
                    owner.replace(Some(paw.clone()));
                    gpui_kit::base::Root::new(paw, window, cx)
                });
                let paw = captured.take().unwrap();
                for populated in [false, true] {
                    if populated {
                        ui.update(|_, cx| {
                            use meow_paw::engine::controller::{Connection, Rule};
                            seed_proxy_fixture(&paw, cx);
                            paw.update(cx, |paw, cx| {
                                paw.snapshot.logs = Some(Default::default());
                                paw.snapshot.connections = Some(
                                    vec![Connection {
                                        id: "layout-connection".into(),
                                        ..Default::default()
                                    }]
                                    .into(),
                                );
                                paw.snapshot.rules = Some(
                                    vec![Rule {
                                        kind: "Domain".into(),
                                        payload: "example.test".into(),
                                        proxy: "DIRECT".into(),
                                    }]
                                    .into(),
                                );
                                cx.notify();
                            });
                        });
                    }
                    for (width, height) in [(520., 520.), (640., 600.), (760., 738.), (1120., 738.)]
                    {
                        ui.simulate_resize(size(px(width), px(height)));
                        ui.update(|window, cx| {
                            window.activate_window();
                            for page in Page::ALL {
                                window.click(("paw-nav", page as usize), cx);
                                window.render_frame(cx);
                                let context = format!("{} {locale:?} dark={dark} populated={populated} {width}×{height}", page.cli_name());
                                let header = window.find("page-header").bounds();
                                let rail = window.find("paw-sidebar").bounds();
                                let body = window.find(("paw-page", page as usize)).bounds();
                                assert_eq!(header.left(), rail.right(), "{context}");
                                assert_eq!(header.right(), px(width), "{context}");
                                assert!(body.top() >= header.bottom() && body.size.height > px(0.), "{context}");
                                assert!(window.find(("paw-dark-content", usize::from(dark))).visible(), "{context}");
                                assert_actions_fit(window, "page-header", &context);
                                assert_actions_fit(window, "page-toolbar", &context);
                            }
                        });
                    }
                }
            }
        }
    }
}
