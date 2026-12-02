//! Logs workspace page with variable-height virtual list, tail-following, copy, and persisted filters.
use super::super::*;
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
use gpui_kit::{
    base::{
        TextSelection,
        input::Copy,
        text::{TextView, TextViewState, TextViewStyle},
    },
    component::menu::{ContextMenuExt, DropdownMenu, PopupMenuItem},
};
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
use {meow_paw::engine::controller::LogEntry, std::sync::Arc};

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn log_level_colors(palette: Palette, level: &str) -> (u32, Option<u32>) {
    match level.to_ascii_lowercase().as_str() {
        "error" | "err" => (palette.error, Some(palette.error_fill)),
        "warn" | "warning" => (palette.warn, Some(palette.warn_fill)),
        "info" | "inf" => (palette.accent, None),
        _ => (palette.muted, None),
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn format_log_entry(entry: &LogEntry) -> String {
    format!("[{}] [{}] {}", entry.time, entry.level, entry.message)
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
impl LogLevelFilter {
    pub(in crate::view) fn from_saved(saved: Option<&str>) -> Self {
        match saved {
            Some("debug") => Self::Debug,
            Some("info") => Self::Info,
            Some("warn") => Self::Warn,
            Some("error") => Self::Error,
            _ => Self::All,
        }
    }

    pub(in crate::view) fn saved_name(self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::Debug => Some("debug"),
            Self::Info => Some("info"),
            Self::Warn => Some("warn"),
            Self::Error => Some("error"),
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn update_log_rows(state: &ListState, old: &[u64], new: &[u64], order: LogOrder) {
    if old == new {
        return;
    }
    let anchor = state.logical_scroll_top();
    let at_top = anchor.item_ix == 0 && anchor.offset_in_item == px(0.);
    // Compare the last measured row to the viewport, including a small margin
    // for a reader who has scrolled back to the newest messages.
    let near_tail = order == LogOrder::OldestFirst
        && (state.is_following_tail()
            || old
                .len()
                .checked_sub(1)
                .and_then(|last| state.bounds_for_item(last))
                .is_some_and(|bounds| {
                    bounds.bottom() <= state.viewport_bounds().bottom() + px(20.)
                }));

    // The ring drops its oldest end and appends at its newest end. Applying
    // a fixed filter leaves surviving sequence IDs contiguous in both views.
    match order {
        LogOrder::OldestFirst => {
            let drop = new
                .first()
                .and_then(|first| old.iter().position(|id| id == first))
                .unwrap_or(old.len());
            let keep = old.len() - drop;
            if drop > 0 {
                state.splice(0..drop, 0);
            }
            if new.len() > keep {
                state.splice(keep..keep, new.len() - keep);
            }
            if near_tail {
                state.set_follow_mode(FollowMode::Tail);
            } else if keep == 0 {
                state.scroll_to(ListOffset {
                    item_ix: 0,
                    offset_in_item: px(0.),
                });
            }
        }
        LogOrder::NewestFirst => {
            let add = old
                .first()
                .and_then(|first| new.iter().position(|id| id == first))
                .unwrap_or(new.len());
            let keep = new.len() - add;
            if old.len() > keep {
                state.splice(keep..old.len(), 0);
            }
            if add > 0 {
                state.splice(0..0, add);
            }
            if at_top {
                state.scroll_to(ListOffset {
                    item_ix: 0,
                    offset_in_item: px(0.),
                });
            }
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn log_message_html(text: &str) -> String {
    // The code block leaves spaces and tabs intact. Its parser strips a final
    // LF, so add one here to preserve any trailing line breaks in the message.
    let mut html = String::from("<pre><code>");
    for character in text.chars() {
        match character {
            '&' => html.push_str("&amp;"),
            '<' => html.push_str("&lt;"),
            '>' => html.push_str("&gt;"),
            '\r' => html.push_str("&#13;"),
            _ => html.push(character),
        }
    }
    html.push_str("\n</code></pre>");
    html
}

impl Paw {
    pub(in crate::view) fn logs(
        &mut self,
        viewport: Pixels,
        tools: &mut PageTools,
        cx: &mut Context<Self>,
    ) -> Div {
        let palette = self.content_palette();
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if active_telemetry(&self.snapshot)
            && let Some(history) = self.snapshot.logs.as_ref()
        {
            let snapshot = self.log_review.snapshot(|| history.snapshot());
            let entry_count = snapshot.entries.len();
            let total_pushed = snapshot.total_pushed;
            let clear_gen = snapshot.clear_generation;
            let query = self.log_filter.read(cx).value();
            let pattern = self.search_pattern(Page::Logs, &query);
            let visible = Arc::new(self.log_review.visible(snapshot, &pattern, self.log_level));
            let paused = self.log_review.paused.is_some();
            let guidance = log_stream_guidance(history.state(), self.locale);
            let retry_context = self.snapshot.clone();
            let retry_history = history.clone();
            let retry = subscription_button(
                "retry-logs",
                match self.locale {
                    Locale::En => "Retry",
                    Locale::ZhCn => "重试",
                },
                false,
                cx,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.refresh();
                if !log_review_context_changed(&retry_context, &this.snapshot)
                    && let Some(desktop) = &this.desktop
                {
                    this.error = desktop
                        .retry_logs(retry_context.probe_epoch, retry_history.clone())
                        .err()
                        .map(|e| e.to_string());
                }
                cx.notify();
            }));
            let compact_actions = viewport < px(460.);
            let pause_context = self.snapshot.clone();
            let pause = if paused {
                subscription_button(
                    "log-pause",
                    self.locale.message(Message::ResumeLogs),
                    true,
                    cx,
                )
                .when(compact_actions, |button| button.px_2())
                .track_focus(&self.log_pause_focus)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.log_pause_focus.focus(window, cx);
                    this.refresh();
                    if !log_review_context_changed(&pause_context, &this.snapshot)
                        && let Some(history) = this.snapshot.logs.as_ref()
                    {
                        this.log_review.toggle_pause(|| history.snapshot());
                    }
                    cx.notify();
                }))
                .into_any_element()
            } else {
                semantic_secondary_button(
                    palette,
                    "log-pause",
                    self.locale.message(Message::PauseLogs),
                )
                .when(compact_actions, |button| button.px_2())
                .track_focus(&self.log_pause_focus)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.log_pause_focus.focus(window, cx);
                    this.refresh();
                    if !log_review_context_changed(&pause_context, &this.snapshot)
                        && let Some(history) = this.snapshot.logs.as_ref()
                    {
                        this.log_review.toggle_pause(|| history.snapshot());
                    }
                    cx.notify();
                }))
                .into_any_element()
            };
            let order = semantic_secondary_button(
                palette,
                "log-order",
                self.locale.message(self.log_review.order.label()),
            )
            .when(compact_actions, |button| button.px_2())
            .track_focus(&self.log_order_focus)
            .on_click(cx.listener(|this, _, window, cx| {
                this.log_order_focus.focus(window, cx);
                this.log_review.order.toggle();
                let oldest = this.log_review.order == LogOrder::OldestFirst;
                let _ = this.preferences.set_log_oldest_first(oldest);
                cx.notify();
            }));
            let clear_context = self.snapshot.clone();
            let clear = danger_button(
                palette,
                "clear-logs",
                self.locale.message(if paused {
                    Message::ClearLiveLogs
                } else {
                    Message::ClearLogs
                }),
            )
            .when(compact_actions, |button| button.px_2())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.refresh();
                if !log_review_context_changed(&clear_context, &this.snapshot)
                    && let Some(history) = this.snapshot.logs.as_ref()
                {
                    history.clear();
                }
                cx.notify();
            }));
            let copy_all_btn = (!visible.is_empty()).then(|| {
                let entries = Arc::clone(&visible);
                let locale = self.locale;
                controls::icon_button(
                    palette,
                    "copy-all-logs",
                    UiIcon::Copy,
                    locale.message(Message::CopyFilteredLogs),
                    false,
                )
                .bg(gpui_kit::transparent_black())
                .border_color(gpui_kit::transparent_black())
                .on_click(move |_, window, cx| {
                    let text = entries
                        .iter()
                        .map(|(_, entry)| format_log_entry(entry))
                        .collect::<Vec<_>>()
                        .join("\n");
                    notice::copy(text, locale, Message::LogCopied, window, cx);
                })
            });
            tools.actions = Some(
                controls::row()
                    .when(compact_actions, |row| row.gap_1())
                    .child(pause)
                    .child(order)
                    .children(copy_all_btn)
                    .child(clear)
                    .into_any_element(),
            );
            let panel = div()
                .flex()
                .flex_col()
                .gap_3()
                .when(paused, |panel| {
                    panel.child(
                        div()
                            .text_sm()
                            .text_color(rgb(palette.muted))
                            .child(self.locale.message(Message::LogsPausedCaption)),
                    )
                })
                .when_some(guidance, |panel, (title, detail)| {
                    panel.child(telemetry_empty_state(palette, title, detail))
                })
                .when(
                    history.state() == meow_paw::app::LogStreamState::Unavailable,
                    |panel| panel.child(retry),
                );
            let locale = self.locale;
            let selected = self.log_level;
            let owner = cx.weak_entity();
            let level_menu =
                controls::menu_button("log-level-menu", locale.message(selected.label()))
                    .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
                        LogLevelFilter::ALL.into_iter().fold(menu, |menu, level| {
                            let owner = owner.clone();
                            menu.item(
                                PopupMenuItem::new(locale.message(level.label()))
                                    .checked(selected == level)
                                    .on_click(move |_, _, cx| {
                                        let _ = owner.update(cx, |paw, cx| {
                                            paw.log_level = level;
                                            let _ =
                                                paw.preferences.set_log_level(level.saved_name());
                                            cx.notify();
                                        });
                                    }),
                            )
                        })
                    });
            tools.toolbar = Some(
                div()
                    .id("log-filters-toolbar")
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(level_menu)
                    .child(page_shell::search_field(
                        "logs-filter-field",
                        &self.log_filter,
                    ))
                    .child(page_search::options_menu(self, Page::Logs, cx))
                    .when(viewport >= px(440.), |row| {
                        row.child(chip(
                            self.locale.visible_log_count(visible.len(), entry_count),
                            palette.accent,
                            palette.accent_fill,
                        ))
                    })
                    .into_any_element(),
            );
            let stacked = stack_log_entry_metadata(viewport);
            let oldest_first = self.log_review.order == LogOrder::OldestFirst;
            let filter_sig = {
                use std::hash::{Hash, Hasher};
                let mut hash = std::collections::hash_map::DefaultHasher::new();
                query.hash(&mut hash);
                (self.log_level as u8).hash(&mut hash);
                self.search_options(Page::Logs).hash(&mut hash);
                self.snapshot.probe_epoch.hash(&mut hash);
                hash.finish()
            };
            let visible_ids = visible.iter().map(|(id, _)| *id).collect::<Vec<_>>();
            if self.logs_last_order != self.log_review.order
                || self.logs_last_clear_gen != clear_gen
                || self.logs_last_filter_sig != filter_sig
            {
                self.logs_list_state.reset(visible_ids.len());
                self.logs_list_state.set_follow_mode(if oldest_first {
                    FollowMode::Tail
                } else {
                    FollowMode::Normal
                });
            } else {
                update_log_rows(
                    &self.logs_list_state,
                    &self.logs_visible_ids,
                    &visible_ids,
                    self.log_review.order,
                );
                if self.logs_last_stacked != stacked {
                    self.logs_list_state.remeasure();
                }
            }
            self.logs_visible_ids = visible_ids;
            self.logs_last_order = self.log_review.order;
            self.logs_last_clear_gen = clear_gen;
            self.logs_last_pushed = total_pushed;
            self.logs_last_filter_sig = filter_sig;
            self.logs_last_stacked = stacked;

            if matches!(pattern, page_search::Pattern::Invalid) {
                return panel.child(page_search::invalid_message(self.locale, palette));
            }
            if entry_count == 0 && (paused || guidance.is_none()) {
                return panel.child(empty_state::centered_panel(
                    palette,
                    if paused {
                        EmptyArt::NoLogs
                    } else {
                        EmptyArt::Waiting
                    },
                    self.locale.message(if paused {
                        Message::PausedLogsEmpty
                    } else {
                        Message::WaitingForLogs
                    }),
                    self.locale.message(if paused {
                        Message::PausedLogsEmptyDetail
                    } else {
                        Message::WaitingForLogsDetail
                    }),
                    None,
                ));
            }
            if entry_count == 0 {
                return panel;
            }
            if visible.is_empty() {
                return panel.child(empty_state::centered_panel(
                    palette,
                    EmptyArt::NoMatches,
                    self.locale.message(Message::NoMatchingLogs),
                    self.locale.message(Message::LogFilterDetail),
                    None,
                ));
            }

            let chrome = self.chrome_palette();
            tools.body_mode = page_shell::BodyMode::FullBleed;
            let list_state_for_jump = self.logs_list_state.clone();
            if oldest_first {
                let away_from_tail = !self.logs_list_state.is_following_tail()
                    && self.logs_list_state.is_scrolled_to_end() != Some(true);
                if away_from_tail {
                    let label = self.locale.message(Message::LogJumpToLatest);
                    tools.scroll_top = Some(
                        div()
                            .absolute()
                            .right_3()
                            .bottom_3()
                            .child(
                                themed_secondary_button(chrome, "logs-jump-latest", label)
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        list_state_for_jump.set_follow_mode(FollowMode::Tail);
                                        list_state_for_jump.scroll_to_end();
                                        cx.notify();
                                    })),
                            )
                            .into_any_element(),
                    );
                }
            } else {
                let scrolled_down = self.logs_list_state.logical_scroll_top().item_ix > 0
                    || self.logs_list_state.logical_scroll_top().offset_in_item > px(120.);
                tools.scroll_top = page_shell::scroll_top_button(
                    scrolled_down,
                    self.locale,
                    chrome,
                    cx.listener(move |_, _, _, cx| {
                        list_state_for_jump.scroll_to(ListOffset {
                            item_ix: 0,
                            offset_in_item: px(0.),
                        });
                        cx.notify();
                    }),
                );
            }

            let query_norm = query.trim().to_lowercase();
            let pattern = Arc::new(pattern);
            let locale = self.locale;
            let mono_font = typography::mono_font(cx);
            let code_style = div()
                .p_0()
                .border_0()
                .bg(gpui_kit::transparent_black())
                .font_family(mono_font.clone())
                .text_size(px(12.5))
                .line_height(relative(1.6))
                .style()
                .clone();
            let message_style = TextViewStyle::default()
                .with_foreground(rgb(palette.text).into())
                .with_selection(rgb(palette.selection).into())
                .with_code_block(code_style);
            let stream_id = SharedString::from(format!(
                "log-message-selection:{}",
                self.snapshot.probe_epoch
            ));
            let render_row = move |index: usize, window: &mut Window, cx: &mut App| {
                let Some((sequence, entry)) = visible.get(index) else {
                    return div().into_any_element();
                };
                let (fg, bg) = log_level_colors(palette, entry.level.as_str());
                let [time_matches, level_matches, message_matches] = match pattern.as_ref() {
                    page_search::Pattern::Advanced(regex) => {
                        page_search::log_highlights(regex, entry)
                    }
                    _ => log_match_ranges(entry, &query_norm),
                };
                let entries = Arc::clone(&visible);
                let copy_label = locale.message(Message::CopyLogLine);
                let metadata = div()
                    .id(("log-entry-metadata", index))
                    .test_support()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap_2()
                    .when(!stacked, |metadata| metadata.w(px(142.)))
                    .child(
                        div()
                            .font_features(typography::tabular_nums())
                            .when(!stacked, |time| time.w(px(68.)))
                            .font_family(mono_font.clone())
                            .text_xs()
                            .text_color(rgb(palette.muted))
                            .child(highlighted_log_text(
                                palette,
                                entry.time.clone(),
                                time_matches,
                            )),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .min_w(px(52.))
                            .text_center()
                            .rounded_full()
                            .px_2()
                            .py(px(1.))
                            .text_xs()
                            .text_color(rgb(fg))
                            .when_some(bg, |level, bg| {
                                level.font_weight(FontWeight::MEDIUM).bg(rgb(bg))
                            })
                            .child(highlighted_log_text(
                                palette,
                                entry.level.clone(),
                                level_matches,
                            )),
                    );
                let state =
                    window.use_keyed_state((stream_id.clone(), *sequence as usize), cx, |_, cx| {
                        TextViewState::html(&log_message_html(&entry.message), cx)
                    });
                let body = TextView::new(&state).style(message_style.clone());
                let body = if message_matches.is_empty() {
                    body
                } else {
                    body.code_block_highlighter(move |_| {
                        message_matches
                            .iter()
                            .cloned()
                            .map(|range| {
                                (
                                    range,
                                    HighlightStyle {
                                        color: Some(rgb(palette.accent).into()),
                                        background_color: Some(rgb(palette.accent_fill).into()),
                                        ..Default::default()
                                    },
                                )
                            })
                            .collect()
                    })
                };
                let message = div()
                    .id(("log-entry-message", index))
                    .test_support()
                    // Rich-text Copy trims the selected text. Preserve its original
                    // whitespace while removing the separator added by its code block.
                    .capture_action(move |_: &Copy, window, cx| {
                        let mut value = TextSelection::selected_text(window, cx);
                        if value.is_empty() {
                            value = state.read(cx).selected_text();
                        }
                        if value.ends_with('\n') {
                            value.pop();
                        }
                        if !value.is_empty() {
                            cx.write_to_clipboard(ClipboardItem::new_string(value));
                            cx.stop_propagation();
                        }
                    })
                    .min_w_0()
                    .when(stacked, |message| message.w_full())
                    .when(!stacked, |message| message.flex_1())
                    .child(body);
                div()
                    .id(("log-row", index))
                    .w_full()
                    .flex()
                    .when(stacked, |row| row.flex_col().gap_1())
                    .when(!stacked, |row| row.items_start().gap_2())
                    .px_3()
                    .py_1()
                    .border_b_1()
                    .border_color(rgb(palette.divider))
                    .hover(move |s| s.bg(rgb(palette.hover)))
                    .child(metadata)
                    .child(message)
                    .context_menu(move |menu, _, _| {
                        let entries = Arc::clone(&entries);
                        menu.item(
                            PopupMenuItem::new(copy_label).on_click(move |_, window, cx| {
                                notice::copy(
                                    format_log_entry(&entries[index].1),
                                    locale,
                                    Message::LogCopied,
                                    window,
                                    cx,
                                );
                            }),
                        )
                    })
                    .into_any_element()
            };
            let list_view = gpui_kit::list(self.logs_list_state.clone(), render_row)
                .flex_1()
                .min_h_0()
                .w_full();

            return panel.flex_1().min_h_0().child(
                card_surface(palette)
                    .overflow_hidden()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(list_view),
            );
        }
        let _ = (viewport, tools, cx);
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if active_telemetry(&self.snapshot) {
            return empty_state::centered_panel(
                palette,
                EmptyArt::Waiting,
                self.locale.message(Message::WaitingForLogs),
                self.locale.message(Message::WaitingForLogsDetail),
                None,
            );
        }
        self.telemetry_placeholder(Message::NoRunningSession, Message::StartToViewLogs)
    }
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos", windows)))]
mod tests {
    use super::{LogOrder, update_log_rows};
    use gpui_kit::{FollowMode, ListAlignment, ListOffset, ListState, px};

    #[test]
    fn log_severity_highlights_warnings_and_errors_only() {
        for palette in [super::LIGHT, super::DARK] {
            assert_eq!(
                super::log_level_colors(palette, "info"),
                (palette.accent, None)
            );
            assert_eq!(
                super::log_level_colors(palette, "DEBUG"),
                (palette.muted, None)
            );
            assert_eq!(
                super::log_level_colors(palette, "warn"),
                (palette.warn, Some(palette.warn_fill))
            );
            assert_eq!(
                super::log_level_colors(palette, "ERROR"),
                (palette.error, Some(palette.error_fill))
            );
        }
    }

    #[test]
    fn selectable_log_text_escapes_markup_and_preserves_source_spacing() {
        assert_eq!(
            super::log_message_html("  <&>猫\t\nnext\r\n"),
            "<pre><code>  &lt;&amp;&gt;猫\t\nnext&#13;\n\n</code></pre>",
        );
    }

    fn at(index: usize, offset: f32) -> ListOffset {
        ListOffset {
            item_ix: index,
            offset_in_item: px(offset),
        }
    }

    #[test]
    fn log_updates_preserve_filtered_rows_and_intra_row_position_in_both_orders() {
        for order in [LogOrder::NewestFirst, LogOrder::OldestFirst] {
            // One expired match, two arrivals, and unmatched intervening sequence numbers.
            let mut old = vec![101, 96, 92, 81];
            let mut new = vec![108, 105, 101, 96, 92];
            if order == LogOrder::OldestFirst {
                old.reverse();
                new.reverse();
            }
            let state = ListState::new(old.len(), ListAlignment::Top, px(200.));
            let anchor = old.iter().position(|id| *id == 96).unwrap();
            state.scroll_to(at(anchor, 7.));
            update_log_rows(&state, &old, &new, order);
            let top = state.logical_scroll_top();
            assert_eq!(new[top.item_ix], 96);
            assert_eq!(top.offset_in_item, px(7.));
            assert_eq!(state.item_count(), new.len());
            update_log_rows(&state, &new, &new, order);
            assert_eq!(state.logical_scroll_top(), top);
        }
    }

    #[test]
    fn log_updates_follow_newest_until_reader_leaves_in_both_orders() {
        let state = ListState::new(3, ListAlignment::Top, px(200.));
        state.scroll_to(at(0, 0.));
        update_log_rows(&state, &[10, 9, 8], &[11, 10, 9], LogOrder::NewestFirst);
        assert_eq!(state.logical_scroll_top(), at(0, 0.));
        state.scroll_to(at(0, 6.));
        update_log_rows(&state, &[11, 10, 9], &[12, 11, 10], LogOrder::NewestFirst);
        assert_eq!(state.logical_scroll_top(), at(1, 6.));

        state.set_follow_mode(FollowMode::Tail);
        update_log_rows(
            &state,
            &[10, 11, 12],
            &[11, 12, 13, 14],
            LogOrder::OldestFirst,
        );
        assert!(state.is_following_tail());
        assert_eq!(state.logical_scroll_top(), at(4, 0.));
        state.scroll_to(at(1, 3.));
        update_log_rows(
            &state,
            &[11, 12, 13, 14],
            &[12, 13, 14, 15],
            LogOrder::OldestFirst,
        );
        assert!(!state.is_following_tail());
        assert_eq!(state.logical_scroll_top(), at(0, 3.));
        state.set_follow_mode(FollowMode::Tail);
        update_log_rows(&state, &[12, 13, 14, 15], &[16, 17], LogOrder::OldestFirst);
        assert!(state.is_following_tail());
        assert_eq!(state.logical_scroll_top(), at(2, 0.));
    }

    #[test]
    fn log_resume_after_complete_rollover_clamps_expired_reading_position() {
        for order in [LogOrder::NewestFirst, LogOrder::OldestFirst] {
            let state = ListState::new(3, ListAlignment::Top, px(200.));
            state.scroll_to(at(1, 8.));
            let (old, new) = match order {
                LogOrder::NewestFirst => ([3, 2, 1], [8, 7, 6]),
                LogOrder::OldestFirst => ([1, 2, 3], [6, 7, 8]),
            };
            update_log_rows(&state, &old, &new, order);
            let expected = if order == LogOrder::OldestFirst {
                0
            } else {
                new.len()
            };
            assert_eq!(state.logical_scroll_top(), at(expected, 0.));
            update_log_rows(&state, &new, &[], order);
            assert_eq!(state.item_count(), 0);
            update_log_rows(&state, &[], &new, order);
            assert_eq!(state.item_count(), new.len());
        }
    }
}

#[cfg(all(test, feature = "visual-test", target_os = "linux"))]
mod ui_tests {
    use super::{Locale, Message, Page, Preferences, open};
    use gpui_kit::{
        MouseButton, TestAppContext, px, size,
        test::{ClickOptions, TestEventExt, TestQueryExt, TestWindowExt},
    };
    use meow_paw::{
        app::{EngineStatus, LogSnapshot},
        engine::controller::LogEntry,
    };

    extern crate gpui_kit as gpui;

    #[gpui_kit::test]
    fn long_log_copy_keeps_bulk_and_single_entry_actions_distinct(cx: &mut TestAppContext) {
        const OTHER: &str = "[12:30:45] [debug] Other entry";
        const START: &str = "[12:30:46] [warn] ";
        let diagnostic = "  diagnostic long segment <tag> with tabs\tand spaces\n".repeat(9);
        let message = diagnostic.clone();
        cx.update(gpui_kit::init);
        let (_, ui) = cx.add_window_view(move |window, cx| {
            let paw = open(
                None,
                None,
                (Page::Logs, Locale::En),
                false,
                (Preferences::default(), None),
                window,
                cx,
            );
            paw.update(cx, |paw, _| {
                paw.snapshot.engine = EngineStatus::Running { mixed_port: 17890 };
                paw.snapshot.logs = Some(Default::default());
                paw.log_review.toggle_pause(|| LogSnapshot {
                    entries: vec![
                        LogEntry {
                            time: "12:30:46".into(),
                            level: "warn".into(),
                            message,
                        },
                        LogEntry {
                            time: "12:30:45".into(),
                            level: "debug".into(),
                            message: "Other entry".into(),
                        },
                    ],
                    total_pushed: 2,
                    clear_generation: 0,
                });
            });
            gpui_kit::base::Root::new(paw, window, cx)
        });
        ui.simulate_resize(size(px(520.), px(520.)));
        ui.update(|window, cx| {
            window.activate_window();
            window.render_frame(cx);
            let bulk = window.find("copy-all-logs");
            assert_eq!(
                bulk.label(),
                Some(Locale::En.message(Message::CopyFilteredLogs))
            );
            assert_eq!(bulk.bounds().size, size(px(32.), px(32.)));
            assert!(bulk.bounds().right() <= px(520.));

            let single = format!("{START}{diagnostic}");
            let read_clipboard = |cx: &gpui_kit::App| {
                cx.read_from_clipboard()
                    .and_then(|item| item.text())
                    .unwrap()
            };
            window.click("copy-all-logs", cx);
            assert_eq!(read_clipboard(cx), format!("{single}\n{OTHER}"));

            window.click_with_options(
                ("log-entry-message", 0usize),
                ClickOptions::new()
                    .with_offset(gpui_kit::point(px(20.), px(8.)))
                    .with_button(MouseButton::Right),
                cx,
            );
        });
        ui.run_until_parked();
        ui.update(|window, cx| {
            window.render_frame(cx);
            let menu = window.find_by_label(Locale::En.message(Message::CopyLogLine));
            assert!(menu.visible());
            let pointer = menu.bounds().center();
            window.pointer_down(pointer, MouseButton::Left, cx);
            window.pointer_up(pointer, MouseButton::Left, cx);
            let entry = cx
                .read_from_clipboard()
                .and_then(|item| item.text())
                .unwrap();
            assert_eq!(entry, format!("{START}{diagnostic}"));

            window.press("ctrl-f", cx);
            window.input("Other entry", cx);
            window.render_frame(cx);
            window.click("copy-all-logs", cx);
            let filtered = cx
                .read_from_clipboard()
                .and_then(|item| item.text())
                .unwrap();
            assert_eq!(filtered, OTHER);
        });
    }
}
