//! Shared dialog chrome so modal overlays follow the active Paw palette.
use super::{DARK, Palette};
use gpui_kit::component::dialog::Dialog;
use gpui_kit::{
    BoxShadow, FontWeight, ParentElement, Pixels, SharedString, Styled, div, point, px, rgb, rgba,
};

pub(super) fn themed(
    dialog: Dialog,
    title: impl Into<SharedString>,
    width: Pixels,
    palette: Palette,
) -> Dialog {
    let heading = div()
        .pr_8()
        .pb_2()
        .border_b_1()
        .border_color(rgb(palette.divider))
        .text_size(px(16.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(palette.text))
        .child(title.into());
    let shadow_color = if palette == DARK {
        rgba(0x0000_0088)
    } else {
        rgba(0x0f17_2a28)
    };
    dialog
        .title(heading)
        .w(width)
        .rounded_xl()
        .border_1()
        .border_color(rgb(palette.line))
        .bg(rgb(palette.surface))
        .text_color(rgb(palette.text))
        .shadow(vec![BoxShadow {
            color: shadow_color.into(),
            offset: point(px(0.), px(8.)),
            blur_radius: px(24.),
            spread_radius: px(0.),
            inset: false,
        }])
}
