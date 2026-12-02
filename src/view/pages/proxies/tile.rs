use super::*;
use meow_paw::app::{ProxyProbeSource, ProxyProbeStatus};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Layout {
    List,
    Grid,
}

impl Layout {
    pub(super) fn for_columns(columns: usize) -> Self {
        if columns == 1 { Self::List } else { Self::Grid }
    }

    pub(super) fn height(self) -> f32 {
        match self {
            Self::List => 40.,
            Self::Grid => 56.,
        }
    }
}

const ROW_PAD: f32 = 15.;
const METRIC_PAD: f32 = 12.;
const METRIC_WIDTH: f32 = 64.;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Metric {
    Empty,
    Waiting,
    Testing,
    Failed,
    Delay(u32),
}

impl Metric {
    pub(super) fn resolve(
        waiting: bool,
        measured: Option<(ProxyProbeSource, ProxyProbeStatus)>,
        history: Option<u16>,
    ) -> (Self, Option<ProxyProbeSource>) {
        if waiting {
            return (Self::Waiting, Some(ProxyProbeSource::Comparison));
        }
        if let Some((source, status)) = measured {
            let metric = match status {
                ProxyProbeStatus::Running => Self::Testing,
                ProxyProbeStatus::Measured(ms) => Self::Delay(ms),
                ProxyProbeStatus::Unavailable => Self::Failed,
            };
            return (metric, Some(source));
        }
        (
            history.map_or(Self::Empty, |ms| Self::Delay(ms.into())),
            None,
        )
    }

    fn text(self, locale: Locale) -> String {
        match self {
            Self::Delay(ms) => ms.to_string(),
            Self::Empty => "—".into(),
            Self::Waiting => localized_proxy_tool(locale, "Queued", "等待").into(),
            Self::Testing => localized_proxy_tool(locale, "Testing…", "测试中…").into(),
            Self::Failed => localized_proxy_tool(locale, "Failed", "失败").into(),
        }
    }

    fn color(self, palette: Palette) -> u32 {
        match self {
            Self::Delay(ms) => proxy_feedback_color(palette, Some(ms)),
            Self::Failed => palette.error,
            Self::Testing => palette.accent,
            Self::Waiting | Self::Empty => palette.muted,
        }
    }
}

pub(super) struct Card<'a> {
    pub layout: Layout,
    pub group: &'a str,
    pub index: usize,
    pub name: &'a str,
    pub caption: String,
    pub selected: bool,
    pub fixed: bool,
    pub details: Option<RouteDetails<'a>>,
    pub hide_details: bool,
    pub selectable: bool,
    pub probe_busy: bool,
    pub metric: Metric,
    pub source: Option<ProxyProbeSource>,
    pub sorted_by_group: bool,
}

impl Card<'_> {
    fn id(&self, part: &str) -> SharedString {
        format!("{part}:{}:{}", self.group, self.index).into()
    }

    fn badges(&self) -> impl Iterator<Item = &str> {
        self.details.into_iter().flat_map(|d| {
            [
                Some(d.kind),
                d.udp.then_some("UDP"),
                d.tfo.then_some("TFO"),
                d.xudp.then_some("XUDP"),
                d.mptcp.then_some("MPTCP"),
                d.smux.then_some("SMUX"),
            ]
            .into_iter()
            .flatten()
        })
    }

    fn selection_label(&self) -> String {
        std::iter::once(self.caption.as_str())
            .chain(self.details.and_then(|d| d.current))
            .chain(self.badges())
            .collect::<Vec<_>>()
            .join(" · ")
    }

    fn text_color(&self, palette: Palette, tone: u32) -> u32 {
        if self.selected {
            palette.selected_text(tone)
        } else {
            tone
        }
    }

    fn badge_row(&self, palette: Palette) -> impl IntoElement {
        div()
            .id(self.id("proxy-badges"))
            .test_support()
            .flex()
            .map(|row| match self.layout {
                Layout::List => row.max_w(relative(0.50)).flex_shrink_0(),
                Layout::Grid => row.w_full(),
            })
            .min_w_0()
            .items_center()
            .gap(px(4.))
            .overflow_hidden()
            .children(self.badges().enumerate().map(|(i, name)| {
                div()
                    .id(self.id(&format!("proxy-badge-{i}")))
                    .test_support()
                    .flex_shrink_0()
                    .h(px(17.))
                    .px(px(4.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(if palette == DARK {
                        rgb(0xcccccc)
                    } else {
                        rgb(palette.text).opacity(0.58)
                    })
                    .flex()
                    .items_center()
                    .text_color(rgb(palette.text))
                    .text_size(px(10.))
                    .line_height(px(13.))
                    .child(name.to_owned())
            }))
            .when_some(self.details.and_then(|d| d.current), |row, current| {
                row.child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_xs()
                        .text_color(rgb(self.text_color(palette, palette.muted)))
                        .child(current.to_owned()),
                )
            })
    }

    fn metric_label(&self, locale: Locale) -> String {
        let text = match self.metric {
            Metric::Empty => return locale.message(Message::Test).into(),
            Metric::Delay(ms) => format!("{ms} ms"),
            metric => metric.text(locale),
        };
        proxy_feedback_label(locale, self.source, &text, self.sorted_by_group)
    }

    pub(super) fn render(
        self,
        palette: Palette,
        locale: Locale,
        anchor: Option<ScrollAnchor>,
        select: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        probe: Option<impl Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
    ) -> impl IntoElement {
        let hover = if self.selected {
            // Move a selected hover away from the text's luminance.
            if palette == DARK {
                palette.canvas
            } else {
                palette.chrome
            }
        } else {
            palette.accent
        };
        let selection = SemanticButton::new(self.id("proxy"))
            .accessibility_label(self.selection_label())
            .aria_toggled(if self.selected {
                gpui_kit::accesskit::Toggled::True
            } else {
                gpui_kit::accesskit::Toggled::False
            })
            .disabled(!self.selectable)
            .styles(|styles| styles.disabled(|state| state.opacity(1.)))
            .h_full()
            .flex_1()
            .min_w_0()
            .pl(px(ROW_PAD))
            .pr(px(4.))
            .flex()
            .map(|button| match self.layout {
                Layout::List => button.items_center().justify_start().gap_2(),
                Layout::Grid => button.flex_col().justify_center().items_start().gap(px(3.)),
            })
            .focus_visible(move |s| s.border_1().border_color(rgb(palette.focus)))
            .when(self.selectable, |button| {
                button
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(hover).opacity(0.09)))
                    .on_click(select)
            })
            .child(
                div()
                    .flex()
                    .when(self.layout == Layout::Grid, |row| row.w_full())
                    .min_w_0()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .id(self.id("proxy-name"))
                            .test_support()
                            .min_w_0()
                            .truncate()
                            .text_size(px(14.))
                            .line_height(px(18.))
                            .text_color(rgb(palette.text))
                            .child(self.caption.clone()),
                    )
                    .when(self.fixed, |row| {
                        row.child(compact_chip(
                            locale.message(Message::ProxyPinned),
                            palette.accent,
                            palette.accent_fill,
                        ))
                    }),
            )
            .when(!self.hide_details && self.details.is_some(), |button| {
                button.child(self.badge_row(palette))
            });
        let description = self.metric_label(locale);
        let metric_text = self.metric.text(locale);
        let metric = div()
            .id(self.id("proxy-feedback"))
            .test_support()
            .role(Role::Label)
            .aria_label(description.clone())
            .min_w_0()
            .truncate()
            .text_size(px(14.))
            .line_height(px(19.))
            .font_features(typography::tabular_nums())
            .text_color(rgb(self.text_color(palette, self.metric.color(palette))))
            .child(metric_text.clone().test_text(metric_text));
        let mut tile = div()
            .id(self.id("proxy-tile"))
            .test_support()
            .relative()
            .w_full()
            .min_w_0()
            .h(px(self.layout.height()))
            .bg(rgb(palette.surface))
            .rounded(px(6.))
            .overflow_hidden()
            .flex()
            .items_center()
            .when(self.selected, |card| {
                card.bg(rgb(palette.selection)).anchor_scroll(anchor)
            })
            .child(selection);
        if let Some(probe) = probe {
            let hint = format!(
                "{}: {} · {description}",
                locale.message(Message::Test),
                self.name
            );
            tile = tile.child(
                SemanticButton::new(self.id("probe"))
                    .accessibility_label(hint.clone())
                    .disabled(self.probe_busy)
                    .styles(|styles| styles.disabled(|state| state.opacity(1.)))
                    .h_full()
                    .w(px(METRIC_WIDTH))
                    .max_w(relative(0.42))
                    .flex_shrink_0()
                    .pr(px(METRIC_PAD))
                    .pl(px(3.))
                    .flex()
                    .items_center()
                    .justify_end()
                    .tooltip(move |window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(hint.clone()).build(window, cx)
                    })
                    .focus_visible(move |s| s.border_1().border_color(rgb(palette.focus)))
                    .when(!self.probe_busy, |button| {
                        button
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(hover).opacity(0.09)))
                    })
                    .child(metric)
                    .on_click(probe),
            );
        } else {
            tile = tile.child(
                div()
                    .w(px(METRIC_WIDTH))
                    .max_w(relative(0.42))
                    .pr(px(METRIC_PAD))
                    .flex_shrink_0()
                    .flex()
                    .justify_end()
                    .child(metric),
            );
        }
        tile.when(self.selected, |card| {
            card.child(
                div()
                    .id(self.id("proxy-selected-mark"))
                    .test_support()
                    .absolute()
                    .inset_0()
                    .rounded(px(6.))
                    .border_l(px(3.))
                    .border_color(rgb(palette.focus)),
            )
        })
    }
}

#[cfg(all(test, feature = "visual-test", target_os = "linux"))]
mod tests {
    use super::{Card, Metric, ProxyProbeSource, RouteDetails};
    use crate::view::{DARK, LIGHT, Palette};
    use gpui_kit::{
        App, AppContext, ClickEvent, Context, InteractiveElement, IntoElement, ParentElement,
        Render, SharedString, Styled, TestAppContext, Window, div, px, rgb,
    };
    use meow_paw::i18n::Locale;
    extern crate gpui_kit as gpui;
    use gpui::test::TestWindowExt;
    use std::cell::Cell;
    use std::rc::Rc;

    struct Samples(Palette, Rc<Cell<usize>>);

    impl Render for Samples {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let states = [
                Metric::Delay(366),
                Metric::Testing,
                Metric::Failed,
                Metric::Waiting,
            ];
            div().size_full().tab_group().bg(rgb(self.0.canvas)).child(
                div().w(px(189.)).flex().flex_col().gap(px(4.)).children(
                    states.into_iter().enumerate().map(|(index, metric)| {
                        let calls = self.1.clone();
                        Card {
                            layout: super::Layout::Grid,
                            group: "sample",
                            index,
                            name: "Route",
                            caption: "Route".into(),
                            selected: index == 0,
                            fixed: false,
                            selectable: false,
                            probe_busy: index % 2 == 1,
                            details: Some(RouteDetails {
                                kind: "Trojan",
                                udp: true,
                                tfo: false,
                                xudp: false,
                                mptcp: false,
                                smux: false,
                                current: None,
                            }),
                            hide_details: false,
                            metric,
                            source: Some(ProxyProbeSource::Comparison),
                            sorted_by_group: false,
                        }
                        .render(
                            self.0,
                            Locale::ZhCn,
                            None,
                            |_, _, _| (),
                            Some(move |_: &ClickEvent, _: &mut Window, _: &mut App| {
                                calls.set(calls.get() + 1)
                            }),
                        )
                    }),
                ),
            )
        }
    }

    #[gpui_kit::test]
    fn status_changes_preserve_alignment_and_retest_is_keyboard_accessible(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui::init);
        for palette in [LIGHT, DARK] {
            let count = Rc::new(Cell::new(0));
            let calls = count.clone();
            let (_, ui) = cx.add_window_view(move |window, cx| {
                let samples = cx.new(|_| Samples(palette, calls));
                gpui::base::Root::new(samples, window, cx)
            });
            ui.update(|window, cx| {
                window.activate_window();
                window.render_frame(cx);
                let measured = window.find("proxy-feedback:sample:0").bounds();
                for (i, label) in ["366 ms", "测试中…", "失败", "等待"]
                    .into_iter()
                    .enumerate()
                {
                    let metric =
                        window.find(SharedString::from(format!("proxy-feedback:sample:{i}")));
                    assert!(metric.label().unwrap().ends_with(label));
                    assert_eq!(metric.bounds().right(), measured.right());
                    let tap = window
                        .find(SharedString::from(format!("probe:sample:{i}")))
                        .bounds();
                    assert_eq!(tap.size.width, px(64.));
                    let row = window
                        .find(SharedString::from(format!("proxy-tile:sample:{i}")))
                        .bounds();
                    assert!((metric.bounds().center().y - row.center().y).abs() <= px(1.));
                }
                let strings = gpui::base::test_support::texts(window);
                assert!(
                    strings
                        .iter()
                        .any(|text| text.visible() && text.text() == "366")
                );
                assert!(
                    !strings
                        .iter()
                        .any(|text| text.visible() && text.text() == "366 ms")
                );
                window.hover("probe:sample:0", cx);
                window.render_frame(cx);
                assert_eq!(window.find("proxy-feedback:sample:0").bounds(), measured);
                window.press("tab", cx);
                assert_eq!(window.find("probe:sample:0").focused(), Some(true));
                window.press("enter", cx);
                window.press("tab", cx);
                assert_eq!(window.find("probe:sample:2").focused(), Some(true));
                window.press("space", cx);
                assert_eq!(count.get(), 2);
            });
        }
    }
}
