//! Virtual connection list and table, column management, and live details.
use super::super::*;
use crate::preferences::{ConnectionColumn, ConnectionTablePrefs};
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
use gpui_kit::component::switch::Switch;
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
use std::sync::Arc;

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[derive(Clone, Copy)]
struct ColumnResize {
    col: ConnectionColumn,
    start_x: Pixels,
    start_width: u16,
    preview: u16,
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
impl ColumnResize {
    fn width_at(self, x: Pixels) -> u16 {
        let width = f32::from(self.start_width) + f32::from(x - self.start_x);
        ConnectionTablePrefs::bounded_width(width.round() as u16)
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn column_message(col: ConnectionColumn) -> Message {
    match col {
        ConnectionColumn::Host => Message::ConnectionColHost,
        ConnectionColumn::Process => Message::ConnectionColProcess,
        ConnectionColumn::Download => Message::Download,
        ConnectionColumn::Upload => Message::Upload,
        ConnectionColumn::DlSpeed => Message::ConnectionColDlSpeed,
        ConnectionColumn::UlSpeed => Message::ConnectionColUlSpeed,
        ConnectionColumn::Chains => Message::RouteColumn,
        ConnectionColumn::Rule => Message::RuleColumn,
        ConnectionColumn::Source => Message::ConnectionColSource,
        ConnectionColumn::Destination => Message::ConnectionColDestination,
        ConnectionColumn::Type => Message::ConnectionColType,
        ConnectionColumn::Start => Message::ConnectionColStart,
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn connection_rule_label(c: &meow_paw::engine::controller::Connection) -> String {
    if c.rule_payload.is_empty() {
        c.rule.clone()
    } else if c.rule.is_empty() {
        c.rule_payload.clone()
    } else {
        format!("{} ({})", c.rule, c.rule_payload)
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn connection_type_label(c: &meow_paw::engine::controller::Connection) -> String {
    let net = connection_transport(c.metadata.network.as_deref(), "");
    match (c.metadata.conn_type.is_empty(), net.is_empty()) {
        (true, true) => "—".into(),
        (false, true) => c.metadata.conn_type.clone(),
        (true, false) => net.to_owned(),
        (false, false) => format!("{} / {net}", c.metadata.conn_type),
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn connection_source_label(c: &meow_paw::engine::controller::Connection) -> String {
    destination_label(&c.metadata.source_ip, &c.metadata.source_port)
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn connection_dest_ip_label(c: &meow_paw::engine::controller::Connection) -> String {
    destination_label(&c.metadata.destination_ip, &c.metadata.destination_port)
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn parse_rfc3339_utc(raw: &str) -> Option<time::OffsetDateTime> {
    let bytes = raw.as_bytes();
    if bytes.len() < 19
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !matches!(bytes[10], b'T' | b't' | b' ')
    {
        return None;
    }
    let year: i32 = raw.get(0..4)?.parse().ok()?;
    let month: u8 = raw.get(5..7)?.parse().ok()?;
    let day: u8 = raw.get(8..10)?.parse().ok()?;
    let hour: u8 = raw.get(11..13)?.parse().ok()?;
    let min: u8 = raw.get(14..16)?.parse().ok()?;
    let sec: u8 = raw.get(17..19)?.parse().ok()?;
    let month = time::Month::try_from(month).ok()?;
    let date = time::Date::from_calendar_date(year, month, day).ok()?;
    let t = time::Time::from_hms(hour, min, sec).ok()?;
    let rest = &raw[19..];
    let tz_start = rest.find(['Z', 'z', '+', '-'])?;
    let tz = &rest[tz_start..];
    let offset = if tz.starts_with(['Z', 'z']) {
        time::UtcOffset::UTC
    } else if tz.len() >= 6 && tz.as_bytes()[3] == b':' {
        let sign: i8 = if tz.starts_with('-') { -1 } else { 1 };
        let oh: i8 = tz.get(1..3)?.parse().ok()?;
        let om: i8 = tz.get(4..6)?.parse().ok()?;
        time::UtcOffset::from_hms(sign * oh, sign * om, 0).ok()?
    } else {
        time::UtcOffset::UTC
    };
    Some(time::OffsetDateTime::new_in_offset(date, t, offset))
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
pub(in crate::view) fn format_relative_time(raw: &str, locale: Locale) -> String {
    let trimmed = raw.trim();
    let Some(parsed) = parse_rfc3339_utc(trimmed) else {
        return trimmed.to_owned();
    };
    let delta = (time::OffsetDateTime::now_utc() - parsed)
        .whole_seconds()
        .max(0);
    match locale {
        Locale::ZhCn => {
            if delta < 60 {
                format!("{delta}秒前")
            } else if delta < 3_600 {
                format!("{}分钟前", delta / 60)
            } else if delta < 86_400 {
                format!("{}小时前", delta / 3_600)
            } else {
                format!("{}天前", delta / 86_400)
            }
        }
        Locale::En => {
            if delta < 60 {
                format!("{delta}s ago")
            } else if delta < 3_600 {
                format!("{}m ago", delta / 60)
            } else if delta < 86_400 {
                format!("{}h ago", delta / 3_600)
            } else {
                format!("{}d ago", delta / 86_400)
            }
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn column_cell_text(
    col: ConnectionColumn,
    c: &meow_paw::engine::controller::Connection,
    destination: &str,
    route: &str,
    rate: Option<meow_paw::app::ConnectionRate>,
    locale: Locale,
) -> (String, Option<u32>, bool) {
    // Returns (text, custom_color_kind: None=text/muted, Some(0)=down, Some(1)=up, right_aligned)
    let fallback = |s: &str| {
        if s.is_empty() || s == "—" {
            "—".to_owned()
        } else {
            s.to_owned()
        }
    };
    match col {
        ConnectionColumn::Host => (fallback(destination), None, false),
        ConnectionColumn::Process => (fallback(&c.metadata.process), None, false),
        ConnectionColumn::Download => (
            c.download.map(bytes).unwrap_or_else(|| "—".into()),
            c.download.map(|_| 0),
            true,
        ),
        ConnectionColumn::Upload => (
            c.upload.map(bytes).unwrap_or_else(|| "—".into()),
            c.upload.map(|_| 1),
            true,
        ),
        ConnectionColumn::DlSpeed => (
            rate.map(|r| format!("{}/s", bytes(r.download)))
                .unwrap_or_else(|| "—".into()),
            rate.map(|_| 0),
            true,
        ),
        ConnectionColumn::UlSpeed => (
            rate.map(|r| format!("{}/s", bytes(r.upload)))
                .unwrap_or_else(|| "—".into()),
            rate.map(|_| 1),
            true,
        ),
        ConnectionColumn::Chains => (fallback(route), None, false),
        ConnectionColumn::Rule => (fallback(&connection_rule_label(c)), None, false),
        ConnectionColumn::Source => (fallback(&connection_source_label(c)), None, false),
        ConnectionColumn::Destination => (fallback(&connection_dest_ip_label(c)), None, false),
        ConnectionColumn::Type => (connection_type_label(c), None, false),
        ConnectionColumn::Start => (
            c.start
                .as_deref()
                .map(|s| format_relative_time(s, locale))
                .map(|s| fallback(&s))
                .unwrap_or_else(|| "—".into()),
            None,
            false,
        ),
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
struct ColumnsDialog {
    owner: Entity<Paw>,
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
impl Render for ColumnsDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.owner.read(cx);
        let palette = state.content_palette();
        let locale = state.locale;
        let prefs = state.preferences.connection_table().clone();
        let ordered = prefs.ordered_columns();
        let visible_count = prefs.visible_columns().len();
        let owner = self.owner.clone();

        div()
            .id("connections-columns-dialog")
            .test_support()
            .flex()
            .flex_col()
            .max_h(px(420.))
            .overflow_y_scroll()
            .children(ordered.into_iter().enumerate().map(|(idx, col)| {
                let owner_vis = owner.clone();
                let owner_up = owner.clone();
                let owner_down = owner.clone();
                let owner_narrow = owner.clone();
                let owner_wide = owner.clone();
                let label = locale.message(column_message(col));
                let visible = prefs.is_visible(col);
                let lock_last_visible = visible && visible_count <= 1;
                let width = prefs.width(col);
                let is_first = idx == 0;
                let is_last = idx + 1 == ConnectionColumn::ALL.len();
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .py_2()
                    .when(idx > 0, |row| {
                        row.border_t_1().border_color(rgb(palette.divider))
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .min_w_0()
                            .flex_1()
                            .child(
                                Switch::new(("conn-col-vis", idx))
                                    .accessibility_label(label)
                                    .checked(visible)
                                    .disabled(lock_last_visible)
                                    .on_click(move |checked, _, cx| {
                                        if lock_last_visible && !*checked {
                                            return;
                                        }
                                        owner_vis.update(cx, |paw, cx| {
                                            let _ = paw.preferences.update_connection_table(|t| {
                                                t.set_visible(col, *checked);
                                            });
                                            cx.notify();
                                        });
                                    }),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_sm()
                                    .text_color(rgb(palette.text))
                                    .child(label),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap_1()
                            .child(
                                semantic_secondary_button(
                                    palette,
                                    SharedString::from(format!("conn-col-w-minus:{idx}")),
                                    "−",
                                )
                                .text_xs()
                                .px_2()
                                .on_click(move |_, _, cx| {
                                    owner_narrow.update(cx, |paw, cx| {
                                        let _ = paw
                                            .preferences
                                            .update_connection_table(|t| t.adjust_width(col, -20));
                                        cx.notify();
                                    });
                                }),
                            )
                            .child(
                                div()
                                    .font_features(typography::tabular_nums())
                                    .w(px(44.))
                                    .text_xs()
                                    .text_center()
                                    .text_color(rgb(palette.muted))
                                    .child(format!("{width}px")),
                            )
                            .child(
                                semantic_secondary_button(
                                    palette,
                                    SharedString::from(format!("conn-col-w-plus:{idx}")),
                                    "+",
                                )
                                .text_xs()
                                .px_2()
                                .on_click(move |_, _, cx| {
                                    owner_wide.update(cx, |paw, cx| {
                                        let _ = paw
                                            .preferences
                                            .update_connection_table(|t| t.adjust_width(col, 20));
                                        cx.notify();
                                    });
                                }),
                            )
                            .child(
                                semantic_secondary_button(
                                    palette,
                                    SharedString::from(format!("conn-col-up:{idx}")),
                                    "↑",
                                )
                                .text_xs()
                                .px_2()
                                .disabled(is_first)
                                .on_click(move |_, _, cx| {
                                    owner_up.update(cx, |paw, cx| {
                                        let _ = paw
                                            .preferences
                                            .update_connection_table(|t| t.move_column(col, true));
                                        cx.notify();
                                    });
                                }),
                            )
                            .child(
                                semantic_secondary_button(
                                    palette,
                                    SharedString::from(format!("conn-col-down:{idx}")),
                                    "↓",
                                )
                                .text_xs()
                                .px_2()
                                .disabled(is_last)
                                .on_click(move |_, _, cx| {
                                    owner_down.update(cx, |paw, cx| {
                                        let _ = paw
                                            .preferences
                                            .update_connection_table(|t| t.move_column(col, false));
                                        cx.notify();
                                    });
                                }),
                            ),
                    )
            }))
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[derive(Clone)]
struct TableRowData {
    index: usize,
    connection: meow_paw::engine::controller::Connection,
    destination: String,
    route: String,
    rate: Option<meow_paw::app::ConnectionRate>,
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn transfer_amount(palette: Palette, arrow: &str, amount: Option<String>, color: u32) -> Div {
    let ink = if amount.is_some() {
        palette.text
    } else {
        palette.muted
    };
    let text = SharedString::from(format!("{arrow} {}", amount.unwrap_or_else(|| "—".into())));
    div()
        .text_size(px(13.))
        .line_height(px(17.))
        .text_color(rgb(ink))
        .font_features(typography::tabular_nums())
        .child(
            StyledText::new(text.clone())
                .with_highlights([(
                    0..arrow.len(),
                    HighlightStyle {
                        color: Some(rgb(color).into()),
                        ..Default::default()
                    },
                )])
                .test_text(text),
        )
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn live_detail_index(
    captured: &meow_paw::engine::controller::Connection,
    current: &[meow_paw::engine::controller::Connection],
) -> Option<usize> {
    if captured.id.is_empty() {
        return None;
    }
    let mut matches = current
        .iter()
        .enumerate()
        .filter(|(_, row)| row.id == captured.id);
    let (index, row) = matches.next()?;
    (matches.next().is_none() && same_connection_identity(captured, row)).then_some(index)
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
pub(in crate::view) fn rich_connection_detail_fields(
    palette: Palette,
    connection: &meow_paw::engine::controller::Connection,
    destination: &str,
    route: &str,
    rate: Option<meow_paw::app::ConnectionRate>,
    closed: bool,
    locale: Locale,
) -> Div {
    let unknown = locale.message(Message::UnknownValue);
    let field = |label: &'static str, value: String| {
        div()
            .flex()
            .gap_3()
            .items_start()
            .text_sm()
            .child(
                div()
                    .w(px(124.))
                    .flex_shrink_0()
                    .text_color(rgb(palette.muted))
                    .child(label),
            )
            .child({
                let text = SharedString::from(value);
                div().flex_1().min_w_0().child(text.clone().test_text(text))
            })
    };
    let value = |text: &str| {
        if text.is_empty() || text == "—" {
            unknown.to_owned()
        } else {
            text.to_owned()
        }
    };
    let mut rows = div()
        .flex()
        .flex_col()
        .gap_1()
        .child(field(
            locale.message(Message::DestinationColumn),
            value(destination),
        ))
        .child(field(locale.message(Message::RouteColumn), value(route)))
        .child(field(
            locale.message(Message::RuleColumn),
            value(&connection.rule),
        ));
    if !connection.rule_payload.is_empty() {
        rows = rows.child(field(
            locale.message(Message::ConnectionFieldRulePayload),
            connection.rule_payload.clone(),
        ));
    }
    rows = rows
        .child(field(
            locale.message(Message::Transport),
            value(&connection_type_label(connection)),
        ))
        .child(field(
            locale.message(Message::ConnectionColSource),
            value(&connection_source_label(connection)),
        ))
        .child(field(
            locale.message(Message::ConnectionColDestination),
            value(&connection_dest_ip_label(connection)),
        ));
    if !connection.metadata.sniff_host.is_empty() {
        rows = rows.child(field(
            locale.message(Message::ConnectionFieldSniffHost),
            connection.metadata.sniff_host.clone(),
        ));
    }
    if !connection.metadata.remote_destination.is_empty() {
        rows = rows.child(field(
            locale.message(Message::ConnectionFieldRemoteDestination),
            connection.metadata.remote_destination.clone(),
        ));
    }
    if !connection.metadata.process.is_empty() {
        rows = rows.child(field(
            locale.message(Message::ConnectionColProcess),
            connection.metadata.process.clone(),
        ));
    }
    if !connection.metadata.process_path.is_empty() {
        rows = rows.child(field(
            locale.message(Message::ConnectionFieldProcessPath),
            connection.metadata.process_path.clone(),
        ));
    }
    if !connection.metadata.dns_mode.is_empty() {
        rows = rows.child(field(
            locale.message(Message::ConnectionFieldDnsMode),
            connection.metadata.dns_mode.clone(),
        ));
    }
    if let Some(start) = connection.start.as_deref() {
        rows = rows.child(field(
            locale.message(Message::ConnectionColStart),
            start.to_owned(),
        ));
    }
    if let Some(rate) = rate
        && !closed
    {
        rows = rows
            .child(field(
                locale.message(Message::ConnectionColDlSpeed),
                format!("{}/s", bytes(rate.download)),
            ))
            .child(field(
                locale.message(Message::ConnectionColUlSpeed),
                format!("{}/s", bytes(rate.upload)),
            ));
    }
    rows.child(
        div()
            .mt_1()
            .text_xs()
            .text_color(rgb(palette.muted))
            .child(locale.message(if closed {
                Message::ClosedSampleTotals
            } else {
                Message::CurrentSampleTotals
            })),
    )
    .child(field(
        locale.message(Message::Upload),
        connection_total(connection.upload, locale),
    ))
    .child(field(
        locale.message(Message::Download),
        connection_total(connection.download, locale),
    ))
}

impl Paw {
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn open_connection_columns_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let palette = self.content_palette();
        let locale = self.locale;
        let owner = cx.entity();
        let panel = cx.new(|cx| {
            cx.observe(&owner, |_: &mut ColumnsDialog, _, cx| cx.notify())
                .detach();
            ColumnsDialog {
                owner: owner.clone(),
            }
        });
        window.open_dialog(cx, move |dialog, _, _| {
            let owner = owner.clone();
            dialog::themed(
                dialog,
                locale.message(Message::ConnectionsColumns),
                px(460.),
                palette,
            )
            .child(panel.clone())
            .footer(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        semantic_secondary_button(
                            palette,
                            "connections-columns-reset",
                            locale.message(Message::ConnectionsColumnsReset),
                        )
                        .on_click(move |_, _, cx| {
                            owner.update(cx, |paw, cx| {
                                let _ = paw.preferences.update_connection_table(|t| {
                                    let mode = t.table_mode;
                                    *t = ConnectionTablePrefs {
                                        table_mode: mode,
                                        ..ConnectionTablePrefs::default()
                                    };
                                });
                                cx.notify();
                            });
                        }),
                    )
                    .child(
                        semantic_secondary_button(
                            palette,
                            "connections-columns-close",
                            locale.message(Message::CloseDetails),
                        )
                        .on_click(|_, window, cx| window.close_dialog(cx)),
                    ),
            )
        });
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn open_connection_detail_modal(
        &mut self,
        row: TableRowData,
        closed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let palette = self.content_palette();
        let locale = self.locale;
        let epoch = self.snapshot.probe_epoch;
        let owner = cx.entity();
        struct LiveConnectionDetail {
            owner: Entity<Paw>,
            fallback: TableRowData,
            closed: bool,
            epoch: u64,
        }
        impl Render for LiveConnectionDetail {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let paw = self.owner.read(cx);
                let palette = paw.content_palette();
                let locale = paw.locale;
                let same_epoch = paw.snapshot.probe_epoch == self.epoch;
                let live_hit = (!self.closed && same_epoch)
                    .then(|| {
                        let rows = paw.snapshot.connections.as_deref()?;
                        let index = live_detail_index(&self.fallback.connection, rows)?;
                        let rate = paw
                            .snapshot
                            .connection_direction_rates
                            .get(index)
                            .copied()
                            .flatten();
                        Some((rows[index].clone(), rate))
                    })
                    .flatten();
                let (connection, rate, is_closed) = match live_hit {
                    Some((live_conn, live_rate)) => (live_conn, live_rate, false),
                    None => (self.fallback.connection.clone(), self.fallback.rate, true),
                };
                let can_close = !is_closed
                    && paw.desktop.is_some()
                    && paw.snapshot.can_close_active_connection(self.epoch)
                    && !connection.id.is_empty();
                let body = rich_connection_detail_fields(
                    palette,
                    &connection,
                    &self.fallback.destination,
                    &self.fallback.route,
                    rate,
                    is_closed,
                    locale,
                );
                let conn_for_rule = connection.clone();
                let conn_id = connection.id.clone();
                let epoch = self.epoch;
                let owner_rule = self.owner.clone();
                let owner_close = self.owner.clone();
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .id("connection-detail-modal-body")
                            .max_h(window.viewport_size().height * 0.55)
                            .overflow_y_scroll()
                            .child(body),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_wrap()
                            .justify_between()
                            .gap_2()
                            .child(
                                semantic_secondary_button(
                                    palette,
                                    "connection-detail-modal-add-rule",
                                    locale.message(Message::EnhanceAddRuleFromConn),
                                )
                                .on_click(move |_, window, cx| {
                                    let c = conn_for_rule.clone();
                                    window.close_dialog(cx);
                                    owner_rule.update(cx, |paw, cx| {
                                        paw.open_rule_from_connection(&c, window, cx);
                                    });
                                }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .when(can_close, |footer| {
                                        footer.child(
                                            danger_button(
                                                palette,
                                                "connection-detail-modal-kill",
                                                locale.message(Message::CloseConnection),
                                            )
                                            .on_click(
                                                move |_, window, cx| {
                                                    owner_close.update(cx, |paw, cx| {
                                                        if let Some(desktop) = paw.desktop.as_ref()
                                                        {
                                                            paw.error = desktop
                                                                .close_connection(
                                                                    epoch,
                                                                    conn_id.clone(),
                                                                )
                                                                .err()
                                                                .map(|e| e.to_string());
                                                        }
                                                        cx.notify();
                                                    });
                                                    window.close_dialog(cx);
                                                },
                                            ),
                                        )
                                    })
                                    .child(
                                        semantic_secondary_button(
                                            palette,
                                            "connection-detail-modal-close",
                                            locale.message(Message::CloseDetails),
                                        )
                                        .on_click(|_, window, cx| window.close_dialog(cx)),
                                    ),
                            ),
                    )
            }
        }
        let panel = cx.new(|cx| {
            cx.observe(&owner, |_: &mut LiveConnectionDetail, _, cx| cx.notify())
                .detach();
            LiveConnectionDetail {
                owner,
                fallback: row,
                closed,
                epoch,
            }
        });
        window.open_dialog(cx, move |dialog, _, _| {
            dialog::themed(
                dialog,
                locale.message(Message::ConnectionDetails),
                px(540.),
                palette,
            )
            .child(panel.clone())
        });
    }

    pub(in crate::view) fn connections(
        &self,
        viewport: Pixels,
        window: &mut Window,
        tools: &mut PageTools,
        cx: &mut Context<Self>,
    ) -> Div {
        let palette = self.content_palette();
        let chrome = self.chrome_palette();
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if active_telemetry(&self.snapshot) {
            let table_prefs = self.preferences.connection_table();
            let table_mode = table_prefs.table_mode;

            let (conn_down, conn_up) = {
                let mut down = 0u64;
                let mut up = 0u64;
                if let Some(live) = self.snapshot.connections.as_deref() {
                    for c in live {
                        down = down.saturating_add(c.download.unwrap_or(0));
                        up = up.saturating_add(c.upload.unwrap_or(0));
                    }
                }
                (down, up)
            };
            let (down_total, up_total) = if let Some(traffic) = self.snapshot.traffic.as_ref() {
                (
                    traffic.down_total.max(conn_down),
                    traffic.up_total.max(conn_up),
                )
            } else {
                (conn_down, conn_up)
            };

            let totals_pill = controls::row()
                .id("connections-transfer-totals")
                .test_support()
                .flex_shrink_0()
                .child(transfer_amount(
                    chrome,
                    "↓",
                    Some(bytes(down_total)),
                    chrome.down,
                ))
                .child(transfer_amount(
                    chrome,
                    "↑",
                    Some(bytes(up_total)),
                    chrome.up,
                ));
            let (header_totals, toolbar_totals) = if viewport < px(500.) {
                (None, Some(totals_pill))
            } else {
                (Some(totals_pill), None)
            };
            let view_toggle = controls::header_action(
                chrome,
                "connections-view-mode",
                self.locale.message(if table_mode {
                    Message::ConnectionsViewList
                } else {
                    Message::ConnectionsViewTable
                }),
                false,
            )
            .on_click(cx.listener(move |paw, _, _, cx| {
                let _ = paw
                    .preferences
                    .update_connection_table(|t| t.table_mode = !table_mode);
                cx.notify();
            }));

            let columns_btn = table_mode.then(|| {
                controls::header_action(
                    chrome,
                    "connections-columns-btn",
                    self.locale.message(Message::ConnectionsColumns),
                    false,
                )
                .on_click(cx.listener(|paw, _, window, cx| {
                    paw.open_connection_columns_dialog(window, cx);
                }))
            });

            let has_active = self
                .snapshot
                .connections
                .as_ref()
                .is_some_and(|list| !list.is_empty());
            let has_closed = self.snapshot.connection_history.recent().len() > 0;
            let epoch = self.snapshot.probe_epoch;
            let can_close_all = !self.closed_connections_open
                && has_active
                && self.desktop.is_some()
                && self.snapshot.can_close_active_connection(epoch);

            let bulk_action = if self.closed_connections_open {
                has_closed.then(|| {
                    controls::header_action(
                        chrome,
                        "connections-clear-closed",
                        self.locale.message(Message::ConnectionsClearClosed),
                        true,
                    )
                    .on_click(cx.listener(|paw, _, _, cx| {
                        if let Some(desktop) = paw.desktop.as_ref() {
                            desktop.clear_closed_connections();
                        }
                        cx.notify();
                    }))
                })
            } else {
                can_close_all.then(|| {
                    let locale = self.locale;
                    let owner = cx.entity();
                    controls::header_action(
                        chrome,
                        "connections-close-all",
                        locale.message(Message::ConnectionsCloseAll),
                        true,
                    )
                    .on_click(cx.listener(move |_, _, window, cx| {
                        let owner = owner.clone();
                        window.open_dialog(cx, move |dialog, _, _| {
                            let owner = owner.clone();
                            dialog::themed(
                                dialog,
                                locale.message(Message::ConnectionsCloseAll),
                                px(380.),
                                palette,
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(palette.text))
                                    .child(locale.message(Message::ConnectionsCloseAllConfirm)),
                            )
                            .footer(
                                div()
                                    .w_full()
                                    .flex()
                                    .justify_end()
                                    .gap_2()
                                    .child(
                                        semantic_secondary_button(
                                            palette,
                                            "connections-close-all-cancel",
                                            locale.message(Message::CancelSubscription),
                                        )
                                        .on_click(|_, window, cx| window.close_dialog(cx)),
                                    )
                                    .child(
                                        danger_button(
                                            palette,
                                            "connections-close-all-confirm",
                                            locale.message(Message::ConnectionsCloseAll),
                                        )
                                        .on_click(
                                            move |_, window, cx| {
                                                owner.update(cx, |paw, cx| {
                                                    if let Some(desktop) = paw.desktop.as_ref() {
                                                        paw.error = desktop
                                                            .close_all_connections(epoch)
                                                            .err()
                                                            .map(|e| e.to_string());
                                                    }
                                                    cx.notify();
                                                });
                                                window.close_dialog(cx);
                                            },
                                        ),
                                    ),
                            )
                        });
                    }))
                })
            };

            tools.actions = Some(
                controls::row()
                    .children(header_totals)
                    .child(view_toggle)
                    .children(columns_btn)
                    .children(bulk_action)
                    .into_any_element(),
            );

            let active_label = self.locale.message(Message::ActiveTab);
            let active_label = self.snapshot.connections.as_ref().map_or_else(
                || active_label.to_owned(),
                |live| format!("{active_label} {}", live.len()),
            );
            let closed_count = self.snapshot.connection_history.recent().len();
            let active_tab = segmented_item(
                palette,
                "connections-active-tab",
                active_label,
                !self.closed_connections_open,
                false,
            )
            .track_focus(&self.active_connections_tab_focus)
            .on_click(cx.listener(|this, _, window, cx| {
                this.active_connections_tab_focus.focus(window, cx);
                if this.closed_connections_open {
                    this.connection_close_review = None;
                    this.connections_scroll
                        .scroll_to_item(0, ScrollStrategy::Top);
                }
                this.closed_connections_open = false;
                cx.notify();
            }));
            let closed_tab = segmented_item(
                palette,
                "connections-closed-tab",
                format!("{} {closed_count}", self.locale.message(Message::ClosedTab)),
                self.closed_connections_open,
                false,
            )
            .track_focus(&self.closed_connections_tab_focus)
            .on_click(cx.listener(|this, _, window, cx| {
                this.closed_connections_tab_focus.focus(window, cx);
                if !this.closed_connections_open {
                    this.connection_close_review = None;
                    this.connections_scroll
                        .scroll_to_item(0, ScrollStrategy::Top);
                }
                this.closed_connections_open = true;
                if this.connection_order == ConnectionOrder::LiveRate {
                    this.connection_order = ConnectionOrder::TotalData;
                }
                cx.notify();
            }));
            let toolbar = div()
                .id("connections-toolbar")
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2();
            let tabs = segmented_trough(palette)
                .flex_shrink_0()
                .child(active_tab)
                .child(closed_tab);
            let page = div().flex().flex_col().gap_3();
            let rows: Vec<_> = if self.closed_connections_open {
                self.snapshot
                    .connection_history
                    .recent_keyed()
                    .map(|(key, row)| (Some(key), row))
                    .collect()
            } else if let Some(list) = &self.snapshot.connections {
                list.iter().map(|row| (None, row)).collect()
            } else {
                tools.toolbar = Some(toolbar.child(tabs).into_any_element());
                return page.child(empty_state::centered_panel(
                    palette,
                    EmptyArt::Unavailable,
                    self.locale.message(Message::LiveConnectionsUnavailable),
                    self.locale
                        .message(Message::LiveConnectionsUnavailableDetail),
                    None,
                ));
            };
            let value = self.connection_filter.read(cx).value();
            let query = value.trim();
            let pattern = self.search_pattern(Page::Connections, &value);
            let mut results = matching_connections(
                rows.iter().map(|(_, row)| *row),
                &pattern,
                self.connection_order,
                self.connection_protocol,
            );
            if self.connection_order == ConnectionOrder::LiveRate && !self.closed_connections_open {
                connection_order::sort_live_rates(&mut results, &self.snapshot.connection_rates);
            }
            let filtered_count = (!query.is_empty()
                || self.connection_protocol != ConnectionProtocol::All)
                .then(|| {
                    if self.closed_connections_open {
                        self.locale
                            .closed_connection_count(results.len(), rows.len(), true)
                    } else {
                        self.locale
                            .connection_match_count(results.len(), rows.len())
                    }
                });
            let locale = self.locale;
            let closed = self.closed_connections_open;
            let selected_order = self.connection_order;
            let selected_protocol = self.connection_protocol;
            let order_owner = cx.weak_entity();
            let order =
                controls::menu_button("connection-order", locale.message(selected_order.message()))
                    .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
                        ConnectionOrder::options(closed).iter().copied().fold(
                            menu,
                            |menu, order| {
                                let owner = order_owner.clone();
                                menu.item(
                                    PopupMenuItem::new(locale.message(order.message()))
                                        .checked(order == selected_order)
                                        .on_click(move |_, _, cx| {
                                            let _ = owner.update(cx, |paw, cx| {
                                                paw.connection_order = order;
                                                paw.connections_scroll
                                                    .scroll_to_item(0, ScrollStrategy::Top);
                                                cx.notify();
                                            });
                                        }),
                                )
                            },
                        )
                    });
            let protocol_owner = cx.weak_entity();
            let protocol =
                controls::menu_button("connection-protocol", selected_protocol.label(locale))
                    .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
                        ConnectionProtocol::ALL
                            .into_iter()
                            .fold(menu, |menu, protocol| {
                                let owner = protocol_owner.clone();
                                menu.item(
                                    PopupMenuItem::new(protocol.label(locale))
                                        .checked(protocol == selected_protocol)
                                        .on_click(move |_, _, cx| {
                                            let _ = owner.update(cx, |paw, cx| {
                                                paw.connection_protocol = protocol;
                                                paw.connection_close_review = None;
                                                paw.connections_scroll
                                                    .scroll_to_item(0, ScrollStrategy::Top);
                                                cx.notify();
                                            });
                                        }),
                                )
                            })
                    });
            let search_and_tabs = div()
                .flex()
                .flex_1()
                .min_w(viewport.min(px(328.)))
                .items_center()
                .gap_2()
                .child(tabs)
                .child(page_shell::search_field(
                    "connections-filter-field",
                    &self.connection_filter,
                ))
                .child(page_search::options_menu(self, Page::Connections, cx));
            let filter_actions = div()
                .flex()
                .min_w_0()
                .flex_wrap()
                .items_center()
                .gap_2()
                .when_some(filtered_count, |toolbar, count| {
                    toolbar.child(chip(count, palette.accent, palette.accent_fill))
                })
                .child(protocol)
                .child(order)
                .children(toolbar_totals);
            let toolbar = toolbar
                .child(search_and_tabs)
                .child(filter_actions)
                .when(
                    query.is_empty()
                        && self.connection_protocol != ConnectionProtocol::All
                        && !self.closed_connections_open,
                    |toolbar| {
                        toolbar.child(div().text_xs().text_color(rgb(palette.muted)).child(
                            match self.locale {
                                Locale::En => {
                                    "Enter a search to review closing matching connections."
                                }
                                Locale::ZhCn => "输入搜索内容后可查看并关闭匹配的连接。",
                            },
                        ))
                    },
                )
                .children(self.matching_close_action(query, &results, cx));
            tools.toolbar = Some(toolbar.into_any_element());

            if matches!(pattern, page_search::Pattern::Invalid) {
                return page.child(page_search::invalid_message(self.locale, palette));
            }
            if results.is_empty() {
                let (title, detail) =
                    connection_empty_messages(self.closed_connections_open, rows.len());
                return page
                    .children(
                        self.matching_close_panel(cx)
                            .map(|panel| div().child(panel)),
                    )
                    .child(empty_state::centered_panel(
                        palette,
                        if rows.is_empty() {
                            EmptyArt::NoConnections
                        } else {
                            EmptyArt::NoMatches
                        },
                        self.locale.message(title),
                        self.locale.message(detail),
                        None,
                    ));
            }

            if table_mode {
                let visible_cols = Arc::new(table_prefs.visible_columns());
                let resize = window
                    .use_keyed_state("connection-table-resize", cx, |_, _| None::<ColumnResize>);
                let draft = *resize.read(cx);
                let widths: Arc<Vec<u16>> = Arc::new(
                    visible_cols
                        .iter()
                        .map(|&col| {
                            draft
                                .filter(|d| d.col == col)
                                .map_or_else(|| table_prefs.width(col), |d| d.preview)
                        })
                        .collect(),
                );
                let total_width: f32 = widths.iter().map(|&w| f32::from(w)).sum::<f32>() + 84.0;
                let closed = self.closed_connections_open;
                let mut rows_vec: Vec<TableRowData> = results
                    .into_iter()
                    .map(|row| TableRowData {
                        index: row.index,
                        connection: row.connection.clone(),
                        destination: row.destination,
                        route: row.route,
                        rate: (!closed)
                            .then(|| {
                                self.snapshot
                                    .connection_direction_rates
                                    .get(row.index)
                                    .copied()
                                    .flatten()
                            })
                            .flatten(),
                    })
                    .collect();
                if let Some((sort_col, desc)) = self.connection_table_sort {
                    rows_vec.sort_by(|a, b| {
                        let cmp = match sort_col {
                            ConnectionColumn::Host => a
                                .destination
                                .to_ascii_lowercase()
                                .cmp(&b.destination.to_ascii_lowercase()),
                            ConnectionColumn::Process => a
                                .connection
                                .metadata
                                .process
                                .to_ascii_lowercase()
                                .cmp(&b.connection.metadata.process.to_ascii_lowercase()),
                            ConnectionColumn::Chains => a
                                .route
                                .to_ascii_lowercase()
                                .cmp(&b.route.to_ascii_lowercase()),
                            ConnectionColumn::Rule => (
                                a.connection.rule.to_ascii_lowercase(),
                                a.connection.rule_payload.to_ascii_lowercase(),
                            )
                                .cmp(&(
                                    b.connection.rule.to_ascii_lowercase(),
                                    b.connection.rule_payload.to_ascii_lowercase(),
                                )),
                            ConnectionColumn::Download => {
                                a.connection.download.cmp(&b.connection.download)
                            }
                            ConnectionColumn::Upload => {
                                a.connection.upload.cmp(&b.connection.upload)
                            }
                            ConnectionColumn::DlSpeed => a
                                .rate
                                .map_or(0, |r| r.download)
                                .cmp(&b.rate.map_or(0, |r| r.download)),
                            ConnectionColumn::UlSpeed => a
                                .rate
                                .map_or(0, |r| r.upload)
                                .cmp(&b.rate.map_or(0, |r| r.upload)),
                            ConnectionColumn::Source => (
                                a.connection.metadata.source_ip.as_str(),
                                a.connection.metadata.source_port.as_str(),
                            )
                                .cmp(&(
                                    b.connection.metadata.source_ip.as_str(),
                                    b.connection.metadata.source_port.as_str(),
                                )),
                            ConnectionColumn::Destination => (
                                a.connection.metadata.destination_ip.as_str(),
                                a.connection.metadata.destination_port.as_str(),
                            )
                                .cmp(&(
                                    b.connection.metadata.destination_ip.as_str(),
                                    b.connection.metadata.destination_port.as_str(),
                                )),
                            ConnectionColumn::Type => (
                                a.connection.metadata.network.as_deref().unwrap_or(""),
                                a.connection.metadata.conn_type.as_str(),
                            )
                                .cmp(&(
                                    b.connection.metadata.network.as_deref().unwrap_or(""),
                                    b.connection.metadata.conn_type.as_str(),
                                )),
                            ConnectionColumn::Start => a.connection.start.cmp(&b.connection.start),
                        };
                        if desc { cmp.reverse() } else { cmp }
                    });
                }
                let data: Arc<Vec<TableRowData>> = Arc::new(rows_vec);
                let row_count = data.len();
                let finish_resize = || {
                    let resize = resize.clone();
                    cx.listener(move |paw, e: &MouseUpEvent, _, cx| {
                        let Some(drag) = *resize.read(cx) else { return };
                        let width = drag.width_at(e.position.x);
                        resize.write(cx, None);
                        if width != drag.start_width
                            && let Err(error) = paw
                                .preferences
                                .update_connection_table(|t| t.set_width(drag.col, width))
                        {
                            paw.error = Some(error.to_string());
                        }
                        cx.notify();
                    })
                };
                let header = div()
                    .id("connections-table-header")
                    .test_support()
                    .on_drag_move({
                        let resize = resize.clone();
                        move |e: &DragMoveEvent<ConnectionColumn>, _, cx| {
                            if let Some(mut drag) = *resize.read(cx)
                                && drag.col == *e.drag(cx)
                            {
                                let width = drag.width_at(e.event.position.x);
                                if width != drag.preview {
                                    drag.preview = width;
                                    resize.write(cx, Some(drag));
                                }
                            }
                        }
                    })
                    .on_mouse_up(MouseButton::Left, finish_resize())
                    .on_mouse_up_out(MouseButton::Left, finish_resize())
                    .w(px(total_width))
                    .min_w_full()
                    .flex()
                    .items_center()
                    .px_3()
                    .h(px(36.))
                    .bg(rgb(palette.chrome))
                    .border_b_1()
                    .border_color(rgb(palette.divider))
                    .children(visible_cols.iter().zip(widths.iter()).map(|(&col, &w)| {
                        let base_label = self.locale.message(column_message(col));
                        let numeric = matches!(
                            col,
                            ConnectionColumn::Download
                                | ConnectionColumn::Upload
                                | ConnectionColumn::DlSpeed
                                | ConnectionColumn::UlSpeed
                        );
                        let active_dir = self
                            .connection_table_sort
                            .filter(|(c, _)| *c == col)
                            .map(|(_, desc)| desc);
                        let label = match active_dir {
                            Some(true) => format!("{base_label} ▼"),
                            Some(false) => format!("{base_label} ▲"),
                            None => base_label.to_owned(),
                        };
                        let accessible_label = match active_dir {
                            Some(desc) => format!(
                                "{base_label} · {}",
                                self.locale.message(if desc {
                                    Message::SortDescending
                                } else {
                                    Message::SortAscending
                                })
                            ),
                            None => base_label.to_owned(),
                        };
                        let sort = SemanticButton::new(("connection-sort-column", col as usize))
                            .accessibility_label(accessible_label)
                            .h_full()
                            .justify_start()
                            .when(numeric, |b| b.justify_end())
                            .focus_visible(move |s| {
                                s.bg(rgb(palette.accent_fill))
                                    .border_b_2()
                                    .border_color(rgb(palette.focus))
                            })
                            .hover(move |s| s.bg(rgb(palette.hover)))
                            .w_full()
                            .pr_2()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(if active_dir.is_some() {
                                palette.accent
                            } else {
                                palette.muted
                            }))
                            .truncate()
                            .cursor_pointer()
                            .on_click(cx.listener(move |paw, _, _, cx| {
                                let default_desc = numeric;
                                paw.connection_table_sort = match paw.connection_table_sort {
                                    Some((c, dir)) if c == col && dir == default_desc => {
                                        Some((col, !default_desc))
                                    }
                                    Some((c, _)) if c == col => None,
                                    _ => Some((col, default_desc)),
                                };
                                paw.connections_scroll
                                    .scroll_to_item(0, ScrollStrategy::Top);
                                cx.notify();
                            }))
                            .child(div().truncate().child(label));
                        let resize = resize.clone();
                        let edge = gpui_kit::component::resizable::resize_handle(
                            ("connection-resize-column", col as usize),
                            Axis::Horizontal,
                        )
                        .inside(gpui_kit::base::HandleEdge::Trailing)
                        .on_mouse_down(MouseButton::Left, move |e, _, cx| {
                            resize.write(
                                cx,
                                Some(ColumnResize {
                                    col,
                                    start_x: e.position.x,
                                    start_width: w,
                                    preview: w,
                                }),
                            );
                        })
                        .on_drag(col, |_, _, _, cx| cx.new(|_| Empty));
                        div()
                            .relative()
                            .w(px(f32::from(w)))
                            .h_full()
                            .flex_shrink_0()
                            .child(sort)
                            .child(edge)
                    }))
                    .child(div().w(px(64.)).flex_shrink_0());

                let cols_for_list = visible_cols.clone();
                let widths_for_list = widths.clone();
                let data_for_list = data.clone();
                let can_close_row = !closed
                    && self.desktop.is_some()
                    && self.snapshot.can_close_active_connection(epoch);
                let locale = self.locale;
                let list = gpui_kit::uniform_list(
                    "connections-virtual-table",
                    row_count,
                    cx.processor(move |_paw, range: std::ops::Range<usize>, _window, cx| {
                        range
                            .map(|row_idx| {
                                let row = &data_for_list[row_idx];
                                let row_for_modal = row.clone();
                                let conn_id = row.connection.id.clone();
                                let dest_for_close = row.destination.clone();
                                div()
                                    .id(("conn-vrow", row.index))
                                    .w(px(total_width))
                                    .min_w_full()
                                    .h(px(40.))
                                    .px_3()
                                    .flex()
                                    .items_center()
                                    .border_b_1()
                                    .border_color(rgb(palette.divider))
                                    .hover(move |s| s.bg(rgb(palette.hover)))
                                    .child(
                                        controls::data_row_trigger(
                                            palette,
                                            ("connection-table-detail", row.index),
                                            format!(
                                                "{} · {}",
                                                locale.message(Message::ConnectionDetails),
                                                row.destination
                                            ),
                                        )
                                        .h_full()
                                        .flex_shrink_0()
                                        .justify_start()
                                        .on_click(cx.listener(move |paw, _, window, cx| {
                                            paw.open_connection_detail_modal(
                                                row_for_modal.clone(),
                                                closed,
                                                window,
                                                cx,
                                            );
                                        }))
                                        .children(
                                            cols_for_list.iter().zip(widths_for_list.iter()).map(
                                                |(&col, &w)| {
                                                    let (text, color_kind, right) =
                                                        column_cell_text(
                                                            col,
                                                            &row.connection,
                                                            &row.destination,
                                                            &row.route,
                                                            row.rate,
                                                            locale,
                                                        );
                                                    let color = match color_kind {
                                                        Some(0) => palette.down,
                                                        Some(1) => palette.up,
                                                        _ => palette.text,
                                                    };
                                                    let is_tabular = right
                                                        || matches!(
                                                            col,
                                                            ConnectionColumn::Source
                                                                | ConnectionColumn::Destination
                                                                | ConnectionColumn::Start
                                                        );
                                                    div()
                                                        .when(is_tabular, |d| {
                                                            d.font_features(
                                                                typography::tabular_nums(),
                                                            )
                                                        })
                                                        .w(px(f32::from(w)))
                                                        .flex_shrink_0()
                                                        .pr_2()
                                                        .text_xs()
                                                        .text_color(rgb(color))
                                                        .when(right, |d| d.text_right())
                                                        .truncate()
                                                        .child(text)
                                                },
                                            ),
                                        ),
                                    )
                                    .child(
                                        div().w(px(64.)).flex_shrink_0().flex().justify_end().when(
                                            !closed && !conn_id.is_empty(),
                                            |slot| {
                                                let id_copy = conn_id.clone();
                                                slot.child(connection_close_button(
                                                    palette,
                                                    &conn_id,
                                                    &dest_for_close,
                                                    locale,
                                                    !can_close_row,
                                                    cx.listener(move |paw, _, _, cx| {
                                                        cx.stop_propagation();
                                                        if let Some(desktop) = paw.desktop.as_ref()
                                                        {
                                                            paw.error = desktop
                                                                .close_connection(
                                                                    epoch,
                                                                    id_copy.clone(),
                                                                )
                                                                .err()
                                                                .map(|e| e.to_string());
                                                        }
                                                        cx.notify();
                                                    }),
                                                ))
                                            },
                                        ),
                                    )
                            })
                            .collect()
                    }),
                )
                .track_scroll(&self.connections_scroll)
                .h_full()
                .w_full();

                let scroll = self.connections_scroll.clone();
                tools.body_mode = page_shell::BodyMode::FullBleed;
                tools.scroll_top = page_shell::scroll_top_button(
                    self.connections_scroll.0.borrow().base_handle.offset().y < px(-120.),
                    self.locale,
                    chrome,
                    cx.listener(move |_, _, _, cx| {
                        scroll.scroll_to_item(0, ScrollStrategy::Top);
                        cx.notify();
                    }),
                );

                return div()
                    .size_full()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(
                        self.matching_close_panel(cx)
                            .map(|panel| div().child(panel)),
                    )
                    .child(
                        themed_card(palette)
                            .p_0()
                            .flex_1()
                            .min_h_0()
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .id("connections-table-xscroll")
                                    .flex_1()
                                    .min_h_0()
                                    .w_full()
                                    .overflow_x_scroll()
                                    .child(
                                        div()
                                            .w(px(total_width))
                                            .min_w_full()
                                            .h_full()
                                            .flex()
                                            .flex_col()
                                            .child(header)
                                            .child(div().flex_1().min_h_0().w_full().child(list)),
                                    ),
                            ),
                    );
            }

            let closed = self.closed_connections_open;
            let live = self.snapshot.connections.clone();
            let rates = self.snapshot.connection_direction_rates.clone();
            let closed_rows = closed.then(|| {
                rows.iter()
                    .map(|(_, row)| (*row).clone())
                    .collect::<Vec<_>>()
            });
            let order = self.connection_order;
            let locale = self.locale;
            let can_close =
                self.desktop.is_some() && self.snapshot.can_close_active_connection(epoch);
            let results: Vec<_> = results
                .into_iter()
                .map(|row| (row.index, row.destination, row.route))
                .collect();
            let list = uniform_list(
                "connections-virtual-list",
                results.len(),
                cx.processor(move |_, range: std::ops::Range<usize>, _, cx| {
                    range
                        .map(|slot| {
                            let (index, destination, route) = &results[slot];
                            let connection = closed_rows
                                .as_deref()
                                .or_else(|| live.as_deref().map(Vec::as_slice))
                                .and_then(|rows| rows.get(*index))
                                .expect("result indexes refer to the captured connection sample");
                            let rate = (!closed)
                                .then(|| rates.get(*index).copied().flatten())
                                .flatten();
                            let show_rate = order == ConnectionOrder::LiveRate
                                || rate.is_some_and(|r| r.download >= 100 || r.upload >= 100);
                            let row = TableRowData {
                                index: *index,
                                connection: connection.clone(),
                                destination: destination.clone(),
                                route: route.clone(),
                                rate,
                            };
                            let id = connection.id.clone();
                            let destination = destination.clone();
                            let rule = connection_rule_label(connection);
                            let context = [route.as_str(), rule.as_str()]
                                .into_iter()
                                .filter(|value| !value.is_empty() && *value != "—")
                                .collect::<Vec<_>>()
                                .join(" · ");
                            let transfers =
                                |arrow, total: Option<u64>, rate: Option<u64>, color| {
                                    let value = if show_rate {
                                        rate.map(|value| format!("{}/s", bytes(value)))
                                    } else {
                                        total.map(bytes)
                                    };
                                    transfer_amount(palette, arrow, value, color)
                                        .text_size(px(11.5))
                                        .line_height(px(16.))
                                        .text_color(rgb(palette.muted))
                                };
                            let detail_label = format!(
                                "{} · {destination}",
                                locale.message(Message::ConnectionDetails)
                            );
                            div()
                                .w_full()
                                .h(px(56.))
                                .px_3()
                                .flex()
                                .items_center()
                                .gap_2()
                                .border_b_1()
                                .border_color(rgb(palette.divider))
                                .hover(move |style| style.bg(rgb(palette.hover)))
                                .child(
                                    controls::data_row_trigger(
                                        palette,
                                        ("connection-list-row", *index),
                                        detail_label,
                                    )
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.))
                                            .child(
                                                typography::list_value(
                                                    palette,
                                                    destination.clone(),
                                                )
                                                .id(("connection-destination", *index))
                                                .test_support()
                                                .truncate(),
                                            )
                                            .child(
                                                typography::list_caption(palette, context)
                                                    .id(("connection-context", *index))
                                                    .test_support()
                                                    .truncate(),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .flex()
                                            .flex_col()
                                            .items_end()
                                            .gap(px(2.))
                                            .child(transfers(
                                                "↓",
                                                connection.download,
                                                rate.map(|r| r.download),
                                                palette.down,
                                            ))
                                            .child(transfers(
                                                "↑",
                                                connection.upload,
                                                rate.map(|r| r.upload),
                                                palette.up,
                                            )),
                                    )
                                    .on_click(cx.listener(
                                        move |paw, _, window, cx| {
                                            paw.open_connection_detail_modal(
                                                row.clone(),
                                                closed,
                                                window,
                                                cx,
                                            );
                                        },
                                    )),
                                )
                                .when(!closed && !id.is_empty(), |item| {
                                    let close_id = id.clone();
                                    item.child(connection_close_button(
                                        palette,
                                        &id,
                                        &destination,
                                        locale,
                                        !can_close,
                                        cx.listener(move |paw, _, _, cx| {
                                            if let Some(desktop) = paw.desktop.as_ref() {
                                                paw.error = desktop
                                                    .close_connection(epoch, close_id.clone())
                                                    .err()
                                                    .map(|error| error.to_string());
                                            }
                                            cx.notify();
                                        }),
                                    ))
                                })
                        })
                        .collect()
                }),
            )
            .track_scroll(&self.connections_scroll)
            .flex_1()
            .min_h_0()
            .w_full();

            tools.body_mode = page_shell::BodyMode::FullBleed;
            let scroll = self.connections_scroll.clone();
            tools.scroll_top = page_shell::scroll_top_button(
                scroll.0.borrow().base_handle.offset().y < px(-120.),
                locale,
                chrome,
                cx.listener({
                    let scroll = scroll.clone();
                    move |_, _, _, cx| {
                        scroll.scroll_to_item(0, ScrollStrategy::Top);
                        cx.notify();
                    }
                }),
            );
            return page
                .flex_1()
                .min_h_0()
                .children(
                    self.matching_close_panel(cx)
                        .map(|panel| div().child(panel)),
                )
                .when(closed, |page| {
                    page.child(div().text_sm().text_color(rgb(palette.muted)).child(
                        locale.closed_connection_history_detail(
                            meow_paw::app::CLOSED_CONNECTION_LIMIT,
                        ),
                    ))
                })
                .child(
                    card_surface(palette)
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .overflow_hidden()
                        .child(list),
                );
        }
        let _ = (viewport, window, tools, cx, chrome, palette);
        self.telemetry_placeholder(
            Message::NoActiveConnections,
            Message::StartToViewConnections,
        )
    }
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos", windows)))]
mod tests {
    use super::live_detail_index;
    use meow_paw::engine::controller::Connection;

    #[test]
    fn details_follow_only_a_unique_current_connection_with_the_same_identity() {
        let one = Connection {
            id: "one".into(),
            upload: Some(0),
            ..Default::default()
        };
        let mut updated = one.clone();
        updated.upload = Some(10);
        assert_eq!(
            live_detail_index(&one, std::slice::from_ref(&updated)),
            Some(0)
        );
        assert_eq!(
            live_detail_index(&one, &[updated.clone(), updated.clone()]),
            None
        );
        updated.metadata.host = "different".into();
        assert_eq!(live_detail_index(&one, &[updated]), None);
        assert_eq!(live_detail_index(&one, &[]), None);
    }
}
