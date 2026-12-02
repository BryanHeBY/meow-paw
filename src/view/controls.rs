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
pub(super) const HEADER_HEIGHT: Pixels = px(36.);
pub(super) const ROW_ICON_SIDE: Pixels = px(30.);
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

/// Page-level commands have more visual weight than actions repeated in each row.
pub(super) fn header_action(
    palette: Palette,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    primary: bool,
) -> SemanticButton {
    secondary(palette, id, label)
        .h(HEADER_HEIGHT)
        .px_3()
        .when(primary, |button| {
            button
                .px_4()
                .bg(rgb(palette.accent))
                .border_color(rgb(palette.accent))
                .text_color(rgb(palette.on_accent))
                .hover(move |style| {
                    style
                        .bg(rgb(palette.accent))
                        .text_color(rgb(palette.on_accent))
                        .border_color(rgb(palette.on_accent))
                })
                .focus_visible(move |style| style.border_2().border_color(rgb(palette.on_accent)))
        })
}

/// A whole row or card can receive keyboard focus without changing its content bounds.
pub(super) fn data_row_trigger(
    palette: Palette,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
) -> SemanticButton {
    SemanticButton::new(id)
        .accessibility_label(label)
        .cursor_pointer()
        .focus_visible(move |style| {
            style.bg(rgb(palette.accent_fill)).shadow(vec![BoxShadow {
                color: rgb(palette.focus).into(),
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(2.),
                inset: true,
            }])
        })
}

pub(super) fn row_icon_action(
    palette: Palette,
    id: impl Into<ElementId>,
    glyph: UiIcon,
    label: impl Into<SharedString>,
    disabled: bool,
) -> SemanticButton {
    let label = label.into();
    let clear = gpui_kit::transparent_black();
    icon_surface(palette, id, label.clone(), Density::Compact)
        .size(ROW_ICON_SIDE)
        .rounded_full()
        .bg(clear)
        .border_color(clear)
        .disabled(disabled)
        .child(line_icon(glyph, palette.muted, 16.))
        .hover(move |style| style.bg(rgb(palette.hover)))
        .focus_visible(move |style| {
            style
                .bg(rgb(palette.accent_fill))
                .border_color(rgb(palette.focus))
        })
        .styles(move |states| {
            states.disabled(move |style| style.bg(clear).border_color(clear).opacity(0.55))
        })
        .tooltip(move |window, cx| {
            gpui_kit::component::tooltip::Tooltip::new(label.clone()).build(window, cx)
        })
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
    glyph: UiIcon,
    label: impl Into<SharedString>,
) -> Button {
    icon_menu(palette, id, glyph, label, Density::Standard)
}

pub(super) fn compact_icon_menu_button(
    palette: Palette,
    id: impl Into<ElementId>,
    glyph: UiIcon,
    label: impl Into<SharedString>,
) -> Button {
    icon_menu(palette, id, glyph, label, Density::Compact)
}

fn icon_menu(
    palette: Palette,
    id: impl Into<ElementId>,
    glyph: UiIcon,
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
    glyph: UiIcon,
    label: impl Into<SharedString>,
    disabled: bool,
) -> SemanticButton {
    icon(palette, id, glyph, label, Density::Standard, disabled)
}

pub(super) fn icon(
    palette: Palette,
    id: impl Into<ElementId>,
    glyph: UiIcon,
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
    size(SemanticButton::new(id), Density::Compact)
        .accessibility_label(label.clone())
        .disabled(disabled)
        .border_1()
        .border_color(gpui_kit::transparent_black())
        .px_3()
        .flex()
        .items_center()
        .justify_center()
        .text_color(rgb(if active && !disabled {
            palette.accent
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
        })
}

#[cfg(all(test, feature = "visual-test", target_os = "linux"))]
mod tests {
    use super::super::{Locale, Page, Preferences, open};
    use super::{HEADER_HEIGHT, HEIGHT, ROW_ICON_SIDE};
    use gpui_kit::{Pixels, TestAppContext, Window, px, test::TestWindowExt};
    use meow_paw::{
        app::EngineStatus,
        engine::controller::{Connection, Metadata, Rule},
    };
    use std::{cell::RefCell, rc::Rc};

    extern crate gpui_kit as gpui;

    fn aligned(window: &Window, ids: &[&'static str], width: Pixels) {
        let center = window.find(ids[0]).bounds().center().y;
        let mut right = px(0.);
        for &id in ids {
            let bounds = window.find(id).bounds();
            assert_eq!(bounds.size.height, HEIGHT, "{id}: {bounds:?}");
            assert_eq!(
                bounds.center().y,
                center,
                "{id} does not share the control baseline"
            );
            assert!(
                bounds.origin.x >= right,
                "{id} overlaps the preceding control"
            );
            assert!(bounds.right() <= width, "{id} extends beyond the window");
            right = bounds.right();
        }
    }

    #[gpui_kit::test]
    fn page_action_rows_share_hit_heights_and_baselines_at_both_window_sizes(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui_kit::init);
        for (locale, dark) in [(Locale::En, false), (Locale::ZhCn, true)] {
            let capture = Rc::new(RefCell::new(None));
            let owner = capture.clone();
            let (_, ui) = cx.add_window_view(move |window, cx| {
                let paw = open(
                    None,
                    None,
                    (Page::Connections, locale),
                    false,
                    (Preferences::discover(false).0, None),
                    window,
                    cx,
                );
                paw.update(cx, |paw, cx| {
                    paw.set_dark_preview(dark, cx);
                    paw.snapshot.engine = EngineStatus::Running { mixed_port: 7890 };
                    paw.snapshot.rules = Some(
                        vec![Rule {
                            kind: "Domain".into(),
                            payload: "sample.example".into(),
                            proxy: "DIRECT".into(),
                        }]
                        .into(),
                    );
                    paw.snapshot.logs = Some(Default::default());
                    paw.snapshot.connections = Some(
                        vec![Connection {
                            id: "example".into(),
                            metadata: Metadata {
                                host: "loopback.example".into(),
                                destination_port: 443.into(),
                                ..Default::default()
                            },
                            chains: vec!["DIRECT".into()],
                            rule: "Match".into(),
                            download: Some(12_288),
                            upload: Some(1_024),
                            ..Default::default()
                        }]
                        .into(),
                    );
                });
                owner.replace(Some(paw.clone()));
                gpui_kit::base::Root::new(paw, window, cx)
            });
            let paw = capture.take().unwrap();

            for width in [px(520.), px(1120.)] {
                ui.simulate_resize(gpui_kit::size(width, px(640.)));
                ui.update(|window, cx| {
                    window.activate_window();
                    for page in [Page::Connections, Page::Rules, Page::Logs, Page::Unlock] {
                        paw.update(cx, |paw, cx| {
                            paw.page = page;
                            cx.notify();
                        });
                        window.render_frame(cx);
                        match page {
                            Page::Connections => {
                                aligned(
                                    window,
                                    &["connections-filter-field", "page-search-options"],
                                    width,
                                );
                                aligned(
                                    window,
                                    &["connection-protocol", "connection-order"],
                                    width,
                                );
                                let row = window.find(("connection-list-row", 0usize)).bounds();
                                let address =
                                    window.find(("connection-destination", 0usize)).bounds();
                                let context = window.find(("connection-context", 0usize)).bounds();
                                let close = window.find("connection-close:example").bounds();
                                assert_eq!(
                                    window.find("connections-view-mode").bounds().size.height,
                                    HEADER_HEIGHT
                                );
                                assert_eq!(address.size.height, px(19.));
                                assert_eq!(context.size.height, px(16.));
                                assert_eq!(address.bottom() + px(2.), context.origin.y);
                                assert_eq!(
                                    close.size,
                                    gpui_kit::size(ROW_ICON_SIDE, ROW_ICON_SIDE)
                                );
                                assert_eq!(row.center().y, close.center().y);
                                assert!(row.right() <= close.origin.x && close.right() <= width);
                            }
                            Page::Rules => {
                                aligned(
                                    window,
                                    &[
                                        "rule-providers",
                                        "rules-payload-search",
                                        "page-search-options",
                                    ],
                                    width,
                                );
                                aligned(
                                    window,
                                    &["rules-open-custom-editor", "refresh-rules"],
                                    width,
                                );
                            }
                            Page::Logs => {
                                aligned(
                                    window,
                                    &["log-level-menu", "logs-filter-field", "page-search-options"],
                                    width,
                                );
                                aligned(window, &["log-pause", "log-order", "clear-logs"], width);
                            }
                            Page::Unlock => aligned(
                                window,
                                &["media-unlock-run-all", "media-unlock-clear"],
                                width,
                            ),
                            _ => unreachable!(),
                        }
                    }
                });
            }
        }
    }
}
