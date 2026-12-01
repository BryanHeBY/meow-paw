//! Shared dialog chrome so modal overlays follow the active Paw palette.
use super::Palette;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::{Pixels, SharedString, Styled, rgb};

pub(super) fn themed(
    dialog: Dialog,
    title: impl Into<SharedString>,
    width: Pixels,
    palette: Palette,
) -> Dialog {
    dialog
        .title(title.into())
        .w(width)
        .bg(rgb(palette.surface))
        .text_color(rgb(palette.text))
}
