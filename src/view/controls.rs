//! Native action controls share sizing, visual states, and keyboard hit areas.
use super::*;

#[derive(Clone, Copy)]
pub(super) enum Density {
    Standard,
    Compact,
}

impl Density {
    fn height(self) -> Pixels {
        match self {
            Self::Standard => HEIGHT,
            Self::Compact => px(26.),
        }
    }

    fn padding(self) -> Pixels {
        match self {
            Self::Standard => px(12.),
            Self::Compact => px(8.),
        }
    }

    fn label_size(self) -> Pixels {
        match self {
            Self::Standard => px(14.),
            Self::Compact => px(13.),
        }
    }
}

pub(super) const HEIGHT: Pixels = px(32.);
const ICON_SIZE: f32 = 15.;

pub(super) fn row() -> Div {
    div().flex().items_center().gap_2()
}

fn size<T: Styled>(element: T, density: Density) -> T {
    element
        .h(density.height())
        .min_w(density.height())
        .px(density.padding())
        .flex_shrink_0()
        .rounded_md()
        .text_size(density.label_size())
        .line_height(px(20.))
        .font_weight(FontWeight::MEDIUM)
}

fn surface(palette: Palette, id: impl Into<ElementId>, density: Density) -> SemanticButton {
    size(SemanticButton::new(id), density)
        .flex()
        .items_center()
        .justify_center()
        .gap_1()
        .border_1()
        .border_color(rgb(palette.line))
        .bg(rgb(palette.surface))
        .text_color(rgb(palette.text))
        .cursor_pointer()
        .hover(move |style| style.bg(rgb(palette.hover)).text_color(rgb(palette.accent)))
        .focus_visible(move |style| style.border_color(rgb(palette.focus)))
        .styles(move |states| {
            states.disabled(move |style| {
                style
                    .border_color(rgb(palette.divider))
                    .bg(rgb(palette.canvas))
                    .text_color(rgb(palette.muted))
                    .cursor_default()
            })
        })
}

pub(super) fn secondary(
    palette: Palette,
    id: impl Into<ElementId>,
    caption: impl Into<SharedString>,
) -> SemanticButton {
    text(palette, id, caption, Density::Standard)
}

pub(super) fn secondary_state(
    palette: Palette,
    id: impl Into<ElementId>,
    caption: impl Into<SharedString>,
    disabled: bool,
) -> SemanticButton {
    secondary(palette, id, caption).disabled(disabled)
}

pub(super) fn text(
    palette: Palette,
    id: impl Into<ElementId>,
    caption: impl Into<SharedString>,
    density: Density,
) -> SemanticButton {
    let caption = caption.into();
    surface(palette, id, density)
        .accessibility_label(caption.clone())
        .child(caption)
}

pub(super) fn danger_button(
    palette: Palette,
    id: impl Into<ElementId>,
    caption: impl Into<SharedString>,
) -> SemanticButton {
    secondary(palette, id, caption)
        .border_color(rgb(palette.error))
        .bg(rgb(palette.error_fill))
        .text_color(rgb(palette.error))
        .hover(move |style| {
            style
                .bg(rgb(palette.error))
                .text_color(rgb(palette.on_accent))
        })
}

// The toolkit Button is the native menu trigger. Use the same geometry as a
// plain action while leaving its selected/disabled styling to the toolkit.
fn toolkit_button(id: impl Into<ElementId>, density: Density) -> Button {
    size(Button::new(id).small(), density)
}

pub(super) fn action_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    primary: bool,
) -> Button {
    let button = toolkit_button(id, Density::Standard).label(label);
    if primary { button.primary() } else { button }
}

pub(super) fn menu_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    toolkit_button(id, Density::Standard)
        .label(label)
        .dropdown_caret(true)
}

pub(super) fn icon_menu_button(
    palette: Palette,
    id: impl Into<ElementId>,
    glyph: &'static str,
    label: impl Into<SharedString>,
) -> Button {
    icon_menu(palette, id, glyph, label, Density::Standard)
}

pub(super) fn compact_icon_menu_button(
    palette: Palette,
    id: impl Into<ElementId>,
    glyph: &'static str,
    label: impl Into<SharedString>,
) -> Button {
    icon_menu(palette, id, glyph, label, Density::Compact)
}

fn icon_menu(
    palette: Palette,
    id: impl Into<ElementId>,
    glyph: &'static str,
    label: impl Into<SharedString>,
    density: Density,
) -> Button {
    let label = label.into();
    toolkit_button(id, density)
        .size(density.height())
        .px_0()
        .accessibility_label(label.clone())
        .tooltip(label)
        .child(line_icon(glyph, palette.muted, ICON_SIZE))
}

pub(super) fn icon_button(
    palette: Palette,
    id: impl Into<ElementId>,
    glyph: &'static str,
    label: impl Into<SharedString>,
    disabled: bool,
) -> SemanticButton {
    icon(palette, id, glyph, label, Density::Standard, disabled)
}

pub(super) fn icon(
    palette: Palette,
    id: impl Into<ElementId>,
    glyph: &'static str,
    label: impl Into<SharedString>,
    density: Density,
    disabled: bool,
) -> SemanticButton {
    let label = label.into();
    icon_surface(palette, id, label.clone(), density)
        .disabled(disabled)
        .child(line_icon(glyph, palette.muted, ICON_SIZE))
        .tooltip(move |window, cx| {
            gpui_kit::component::tooltip::Tooltip::new(label.clone()).build(window, cx)
        })
}

pub(super) fn icon_surface(
    palette: Palette,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    density: Density,
) -> SemanticButton {
    surface(palette, id, density)
        .size(density.height())
        .px_0()
        .accessibility_label(label)
}

pub(super) fn segmented_trough(palette: Palette) -> Div {
    div()
        .rounded_lg()
        .border_1()
        .border_color(rgb(palette.divider))
        .bg(rgb(palette.canvas))
        .p(px(2.))
        .flex()
        .items_center()
        .gap(px(2.))
}

pub(super) fn segmented_item(
    palette: Palette,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    disabled: bool,
) -> SemanticButton {
    let label = label.into();
    let button = size(SemanticButton::new(id), Density::Compact)
        .accessibility_label(label.clone())
        .disabled(disabled)
        .border_1()
        .border_color(gpui_kit::transparent_black())
        .px_3()
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .text_size(px(13.))
        .line_height(px(20.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(if active {
            if disabled {
                palette.muted
            } else {
                palette.accent
            }
        } else {
            palette.muted
        }))
        .when(active, |el| {
            let el = el.bg(rgb(palette.surface));
            if palette == LIGHT {
                el.shadow(vec![BoxShadow {
                    color: rgba(0x0f17_2a12).into(),
                    offset: point(px(0.), px(1.)),
                    blur_radius: px(2.),
                    spread_radius: px(0.),
                    inset: false,
                }])
            } else {
                el.border_1().border_color(rgb(palette.line))
            }
        })
        .when(!disabled, |el| {
            el.cursor_pointer()
                .hover(move |s| {
                    if active {
                        s
                    } else {
                        s.text_color(rgb(palette.text))
                    }
                })
                .focus_visible(move |s| s.border_1().border_color(rgb(palette.focus)))
        })
        .child(label)
        .aria_toggled(if active {
            gpui_kit::accesskit::Toggled::True
        } else {
            gpui_kit::accesskit::Toggled::False
        });
    button
}
