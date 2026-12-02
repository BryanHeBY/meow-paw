//! Semantic typography scale shared across page shells, cards, and notices.
//! Avoid `FontWeight::SEMIBOLD` (600) so CJK sans-serif fonts never fall back to serif.
use super::*;

pub(super) fn page_title(text: impl Into<SharedString>) -> Div {
    div()
        .min_w_0()
        .truncate()
        .text_size(px(20.))
        .line_height(px(28.))
        .font_weight(FontWeight::BOLD)
        .child(text.into())
}

pub(super) fn card_title(palette: Palette, text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(15.))
        .line_height(px(21.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(palette.text))
        .child(text.into())
}

pub(super) fn primary_value(palette: Palette, text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(14.))
        .line_height(px(20.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(palette.text))
        .child(text.into())
}

pub(super) fn list_value(palette: Palette, text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(13.))
        .line_height(px(19.))
        .font_weight(FontWeight::NORMAL)
        .text_color(rgb(palette.body))
        .child(text.into())
}

pub(super) fn list_caption(palette: Palette, text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(11.5))
        .line_height(px(16.))
        .text_color(rgb(palette.muted))
        .child(text.into())
}

pub(super) fn caption(palette: Palette, text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(12.))
        .line_height(px(17.))
        .text_color(rgb(palette.muted))
        .child(text.into())
}

pub(super) fn mono_font(cx: &App) -> SharedString {
    gpui_kit::component::Theme::global(cx)
        .mono_font_family
        .clone()
}

pub(super) fn tabular_nums() -> FontFeatures {
    FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))
}
