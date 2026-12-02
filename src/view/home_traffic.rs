//! Home Traffic statistics card with multi-range GPUI Canvas line chart.
use super::*;
use crate::preferences::HomeTrafficRange;

fn range_label(range: HomeTrafficRange) -> Message {
    match range {
        HomeTrafficRange::OneMinute => Message::HomeTrafficRange1m,
        HomeTrafficRange::FiveMinutes => Message::HomeTrafficRange5m,
        HomeTrafficRange::TenMinutes => Message::HomeTrafficRange10m,
    }
}

fn compact_stat(
    palette: Palette,
    icon: &'static str,
    icon_bg: u32,
    label: &'static str,
    value: String,
    accent: u32,
) -> Div {
    div()
        .min_w(px(120.))
        .flex_1()
        .rounded_lg()
        .bg(rgb(palette.canvas))
        .px_3()
        .py(px(8.))
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .size(px(24.))
                .rounded_full()
                .flex_shrink_0()
                .bg(rgb(icon_bg))
                .flex()
                .items_center()
                .justify_center()
                .child(line_icon(icon, accent, 13.)),
        )
        .child(
            div()
                .min_w_0()
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(typography::caption(palette, label))
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::BOLD)
                        .font_features(typography::tabular_nums())
                        .text_color(rgb(accent))
                        .truncate()
                        .child(value.clone().test_text(value)),
                ),
        )
}

fn connect_samples(path: &mut PathBuilder, from: Point<Pixels>, to: Point<Pixels>, smooth: bool) {
    if smooth {
        let middle = (from.x + to.x) * 0.5;
        path.cubic_bezier_to(to, point(middle, from.y), point(middle, to.y));
    } else {
        path.line_to(to);
    }
}

impl Paw {
    pub(super) fn home_traffic_card(&self, compact: bool, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.content_palette();
        let usage_toggle = themed_secondary_button(
            palette,
            "home-toggle-usage",
            if self.show_usage {
                self.locale.message(Message::HideDetails)
            } else {
                self.locale.message(Message::ShowDetails)
            },
        )
        .aria_expanded(self.show_usage)
        .on_click(cx.listener(|this, _, _, cx| {
            this.show_usage = !this.show_usage;
            cx.notify();
        }));
        let (up, down, _) = self.traffic();
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        let (uploaded, downloaded, connections_text) = {
            let live = active_telemetry(&self.snapshot);
            let traffic = self.snapshot.traffic.as_ref().filter(|_| live);
            let count = self.snapshot.connections.as_ref().filter(|_| live);
            (
                traffic.map(|t| bytes(t.up_total)),
                traffic.map(|t| bytes(t.down_total)),
                count
                    .map(|rows| rows.len().to_string())
                    .unwrap_or_else(|| "—".into()),
            )
        };
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        let (uploaded, downloaded, connections_text): (
            Option<String>,
            Option<String>,
            String,
        ) = (None, None, "—".into());

        let memory_text = self.memory_usage_text().unwrap_or_else(|| "—".into());

        home_dashboard::card_header(
            palette,
            "home-traffic-card",
            "icons/gauge.svg",
            self.locale.message(Message::Traffic),
            Some(usage_toggle.into_any_element()),
        )
        .test_support()
        .child(
            div()
                .px_4()
                .py_3()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .id("home-traffic-rates")
                        .test_support()
                        .grid()
                        .grid_cols(if compact { 2 } else { 3 })
                        .gap_2()
                        .child(compact_stat(
                            palette,
                            "icons/arrow-down-left.svg",
                            palette.accent_fill,
                            self.locale.message(Message::Download),
                            down,
                            palette.down,
                        ))
                        .child(compact_stat(
                            palette,
                            "icons/arrow-up-right.svg",
                            palette.warn_fill,
                            self.locale.message(Message::Upload),
                            up,
                            palette.up,
                        ))
                        .child(compact_stat(
                            palette,
                            "icons/arrow-up-right.svg",
                            palette.warn_fill,
                            self.locale.message(Message::HomeTotalUpload),
                            uploaded.unwrap_or_else(|| "—".into()),
                            palette.up,
                        ))
                        .child(compact_stat(
                            palette,
                            "icons/arrow-down-left.svg",
                            palette.accent_fill,
                            self.locale.message(Message::HomeTotalDownload),
                            downloaded.unwrap_or_else(|| "—".into()),
                            palette.down,
                        ))
                        .child(compact_stat(
                            palette,
                            "icons/globe.svg",
                            palette.accent_fill,
                            self.locale.message(Message::HomeActiveConnections),
                            connections_text,
                            palette.accent,
                        ))
                        .child(compact_stat(
                            palette,
                            "icons/server.svg",
                            palette.surface,
                            self.locale.message(Message::Memory),
                            memory_text,
                            palette.text,
                        )),
                )
                .when(self.show_usage, |body| {
                    body.child(self.home_traffic_timeline(cx))
                }),
        )
        .into_any_element()
    }

    fn home_traffic_timeline(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = self.content_palette();
        let selected_range = self.preferences.home_traffic_range();
        let smooth = self.preferences.smooth_traffic();
        let range_controls = div()
            .id("home-traffic-ranges")
            .flex()
            .items_center()
            .gap_1()
            .children(
                HomeTrafficRange::ALL
                    .into_iter()
                    .enumerate()
                    .map(|(i, range)| {
                        let active = range == selected_range;
                        let label = self.locale.message(range_label(range));
                        SemanticButton::new(("home-traffic-range", i))
                            .accessibility_label(label)
                            .rounded_sm()
                            .px_2()
                            .py(px(2.))
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .cursor_pointer()
                            .bg(rgb(if active {
                                palette.accent
                            } else {
                                palette.canvas
                            }))
                            .text_color(rgb(if active {
                                palette.on_accent
                            } else {
                                palette.muted
                            }))
                            .hover(move |s| {
                                s.bg(rgb(if active {
                                    palette.accent
                                } else {
                                    palette.hover
                                }))
                            })
                            .child(label)
                            .on_click(cx.listener(move |paw, _, _, cx| {
                                let _ = paw.preferences.set_home_traffic_range(range);
                                cx.notify();
                            }))
                    }),
            );

        div()
            .id("home-traffic-timeline")
            .test_support()
            .border_t_1()
            .border_color(rgb(palette.line))
            .pt_2()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(typography::primary_value(
                                palette,
                                self.locale.message(Message::TrafficActivity),
                            ))
                            .child(range_controls)
                            .child(
                                semantic_secondary_button(
                                    palette,
                                    "home-traffic-smooth",
                                    self.locale.message(Message::HomeTrafficStyle),
                                )
                                .selected(smooth)
                                .on_click(cx.listener(
                                    move |paw, _, _, cx| {
                                        let _ = paw.preferences.set_smooth_traffic(!smooth);
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_3()
                            .child(traffic_legend(
                                palette,
                                self.locale.message(Message::Download),
                                palette.down,
                            ))
                            .child(traffic_legend(
                                palette,
                                self.locale.message(Message::Upload),
                                palette.up,
                            )),
                    ),
            )
            .child(self.home_traffic_canvas(selected_range.seconds(), 130., cx))
    }

    fn home_traffic_canvas(&self, window_secs: usize, height: f32, cx: &mut Context<Self>) -> Div {
        let palette = self.content_palette();
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if active_telemetry(&self.snapshot) {
            let samples = self.snapshot.traffic_history.recent_window(window_secs);
            if let Some(peak) = samples
                .iter()
                .flatten()
                .map(|rate| rate.up.max(rate.down))
                .max()
            {
                let smooth = self.preferences.smooth_traffic();
                let scale_peak = peak.max(1);
                let grid_color = palette.line;
                let down_color = palette.down;
                let up_color = palette.up;
                let plot_bounds = std::rc::Rc::new(std::cell::Cell::new(None));
                let measured_bounds = plot_bounds.clone();
                let selected = self.traffic_cursor.filter(|slot| *slot < window_secs);
                let pad = window_secs.saturating_sub(samples.len());
                let hover_reading = selected.and_then(|slot| {
                    let rate = samples.get(slot.checked_sub(pad)?).copied().flatten()?;
                    Some(format!(
                        "−{} s   ↑ {}/s   ↓ {}/s",
                        window_secs - 1 - slot,
                        bytes(rate.up),
                        bytes(rate.down)
                    ))
                });
                let graph = canvas(
                    move |bounds, _, _| measured_bounds.set(Some(bounds)),
                    move |bounds, _, window, _| {
                        // Subtle mid and top reference lines.
                        for fraction in [0.0_f32, 0.5_f32, 1.0_f32] {
                            let y =
                                bounds.origin.y + px(2.) + (bounds.size.height - px(4.)) * fraction;
                            let mut rule = PathBuilder::stroke(px(1.));
                            rule.move_to(point(bounds.origin.x, y));
                            rule.line_to(point(bounds.origin.x + bounds.size.width, y));
                            if let Ok(path) = rule.build() {
                                window.paint_path(path, rgb(grid_color));
                            }
                        }
                        let denom = window_secs.saturating_sub(1).max(1) as f32;
                        let step = bounds.size.width / denom;
                        if let Some(slot) = selected {
                            let x = bounds.origin.x + step * slot as f32;
                            let mut cursor = PathBuilder::stroke(px(1.));
                            cursor.move_to(point(x, bounds.origin.y));
                            cursor.line_to(point(x, bounds.origin.y + bounds.size.height));
                            if let Ok(path) = cursor.build() {
                                window.paint_path(path, rgb(palette.muted));
                            }
                        }
                        let baseline_y = bounds.origin.y + bounds.size.height - px(2.);
                        for (upload, color) in [(false, down_color), (true, up_color)] {
                            let mut stroke = PathBuilder::stroke(px(1.75));
                            let mut segment: Vec<gpui_kit::Point<Pixels>> = Vec::new();
                            let paint_fill =
                                |pts: &[gpui_kit::Point<Pixels>], window: &mut Window| {
                                    if pts.len() < 2 {
                                        return;
                                    }
                                    let mut area = PathBuilder::fill();
                                    area.move_to(point(pts[0].x, baseline_y));
                                    area.line_to(pts[0]);
                                    for pair in pts.windows(2) {
                                        connect_samples(&mut area, pair[0], pair[1], smooth);
                                    }
                                    area.line_to(point(pts[pts.len() - 1].x, baseline_y));
                                    area.close();
                                    if let Ok(path) = area.build() {
                                        window
                                            .paint_path(path, gpui_kit::rgba((color << 8) | 0x22));
                                    }
                                };
                            for (index, sample) in samples.iter().enumerate() {
                                let Some(rate) = sample else {
                                    paint_fill(&segment, window);
                                    segment.clear();
                                    continue;
                                };
                                let value = if upload { rate.up } else { rate.down };
                                let ratio = (value as f64 / scale_peak as f64) as f32;
                                let x = bounds.origin.x + step * (pad + index) as f32;
                                let y = bounds.origin.y
                                    + px(2.)
                                    + (bounds.size.height - px(4.)) * (1. - ratio);
                                let pt = point(x, y);
                                if let Some(previous) = segment.last() {
                                    connect_samples(&mut stroke, *previous, pt, smooth);
                                } else {
                                    stroke.move_to(pt);
                                }
                                segment.push(pt);
                            }
                            paint_fill(&segment, window);
                            if let Ok(path) = stroke.build() {
                                window.paint_path(path, rgb(color));
                            }
                        }
                    },
                )
                .w_full()
                .h(px(height));

                return div()
                    .mt_2()
                    .child(
                        div()
                            .id("home-traffic-plot")
                            .relative()
                            .w_full()
                            .cursor_pointer()
                            .on_click(cx.listener(move |paw, _, _, cx| {
                                let _ = paw.preferences.set_smooth_traffic(!smooth);
                                cx.notify();
                            }))
                            .child(graph)
                            .children(hover_reading.map(|value| {
                                div()
                                    .absolute()
                                    .top_1()
                                    .left_2()
                                    .px_2()
                                    .rounded_md()
                                    .bg(rgb(palette.surface))
                                    .text_xs()
                                    .text_color(rgb(palette.text))
                                    .child(value)
                            }))
                            .on_mouse_move(cx.listener(
                                move |paw, event: &MouseMoveEvent, _, cx| {
                                    if let Some(bounds) = plot_bounds.get() {
                                        let ratio = ((event.position.x - bounds.origin.x)
                                            / bounds.size.width)
                                            .clamp(0., 1.);
                                        let slot =
                                            (ratio * (window_secs - 1) as f32).round() as usize;
                                        if paw.traffic_cursor != Some(slot) {
                                            paw.traffic_cursor = Some(slot);
                                            cx.notify();
                                        }
                                    }
                                },
                            ))
                            .on_hover(cx.listener(|paw, over: &bool, _, cx| {
                                if !*over && paw.traffic_cursor.take().is_some() {
                                    cx.notify();
                                }
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .justify_between()
                            .gap_2()
                            .mt_1()
                            .text_xs()
                            .text_color(rgb(palette.muted))
                            .child(
                                self.locale
                                    .traffic_chart_history(window_secs.saturating_sub(1)),
                            )
                            .child(
                                self.locale
                                    .traffic_chart_peak(&format!("{}/s", bytes(peak))),
                            ),
                    );
            }
        }
        let _ = (window_secs, height, cx);
        div()
            .mt_2()
            .text_xs()
            .text_color(rgb(palette.muted))
            .child(self.locale.message(Message::TrafficNoSamples))
    }
}
