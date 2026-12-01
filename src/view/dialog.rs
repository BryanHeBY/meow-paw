//! Shared dialog chrome so modal overlays follow the active Paw palette.
use super::Palette;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::{Pixels, Styled, rgb};

pub(super) fn themed(
    dialog: Dialog,
    title: &'static str,
    width: Pixels,
    palette: Palette,
) -> Dialog {
    dialog
        .title(title)
        .w(width)
        .bg(rgb(palette.surface))
        .text_color(rgb(palette.text))
}
