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
        .h(px(58.))
        .flex_shrink_0()
        .bg(rgb(palette.chrome))
        .border_b_1()
        .border_color(rgb(palette.divider))
        .px_5()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .child(typography::page_title(title))
        .child(actions)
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
        #[cfg(any(target_os = "linux", windows))]
        if self.page == Page::Proxies {
            return self.proxy_group_scroll.clone();
        }
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if self.page == Page::Rules && !self.rule_sets_open {
            return self.rules_scroll.0.borrow().base_handle.clone();
        }
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if self.page == Page::Connections && self.preferences.connection_table().table_mode {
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
