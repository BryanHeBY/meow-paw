//! Fixed page actions and filters above an independently scrollable workspace.
use super::*;

#[derive(Default)]
pub(super) struct PageTools {
    pub(super) actions: Option<AnyElement>,
    pub(super) toolbar: Option<AnyElement>,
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
        .border_color(rgb(palette.line))
        .px_4()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_xl()
                .font_weight(FontWeight::BOLD)
                .child(title),
        )
        .child(actions)
}

pub(super) fn toolbar(content: AnyElement, palette: Palette) -> impl IntoElement + Styled {
    div()
        .id("page-toolbar")
        .test_support()
        .flex_shrink_0()
        .bg(rgb(palette.canvas))
        .border_b_1()
        .border_color(rgb(palette.line))
        .px_3()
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
    pub(super) fn active_page_scroll(&self) -> &ScrollHandle {
        #[cfg(any(target_os = "linux", windows))]
        if self.page == Page::Proxies {
            return &self.proxy_group_scroll;
        }
        &self.body_scroll[self.page as usize]
    }
}

pub(super) fn scroll_top(
    scroll: &ScrollHandle,
    locale: Locale,
    palette: Palette,
    cx: &mut Context<Paw>,
) -> Option<Div> {
    if scroll.offset().y >= px(-120.) {
        return None;
    }
    let label = match locale {
        Locale::En => "Back to top",
        Locale::ZhCn => "回到顶部",
    };
    let scroll = scroll.clone();
    Some(div().absolute().right_3().bottom_3().child(
        themed_secondary_button(palette, "page-scroll-top", label).on_click(cx.listener(
            move |_, _, _, cx| {
                scroll.set_offset(point(px(0.), px(0.)));
                cx.notify();
            },
        )),
    ))
}
