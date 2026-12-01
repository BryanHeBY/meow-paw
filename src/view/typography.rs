//! Four-level semantic typography shared across page shells, cards, and notices.
use super::*;

pub(super) fn page_title(text: impl Into<SharedString>) -> Div {
    div()
        .min_w_0()
        .truncate()
        .text_xl()
        .font_weight(FontWeight::BOLD)
        .child(text.into())
}

pub(super) fn card_title(palette: Palette, text: impl Into<SharedString>) -> Div {
    div()
        .text_base()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(palette.text))
        .child(text.into())
}

pub(super) fn primary_value(palette: Palette, text: impl Into<SharedString>) -> Div {
    div()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(palette.text))
        .child(text.into())
}

pub(super) fn caption(palette: Palette, text: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .text_color(rgb(palette.muted))
        .child(text.into())
}
