//! Logs workspace page with variable-height virtual list, tail-following, copy, and persisted filters.
use super::super::*;
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
use std::sync::Arc;

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn log_level_badge_colors(palette: Palette, level: &str) -> (u32, u32) {
    match level.to_ascii_lowercase().as_str() {
        "error" | "err" => (palette.error, palette.error_fill),
        "warn" | "warning" => (palette.warn, palette.warn_fill),
        "info" | "inf" => (palette.accent, palette.accent_fill),
        "debug" => (palette.good, palette.good_fill),
        _ => (palette.muted, palette.canvas),
    }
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
            let entries = self.log_review.entries(|| history.recent());
            let query = self.log_filter.read(cx).value();
            let pattern = self.search_pattern(Page::Logs, &query);
            let visible: Vec<meow_paw::engine::controller::LogEntry> = match &pattern {
                page_search::Pattern::Plain(_) => self
                    .log_review
                    .visible(&entries, &query, self.log_level)
                    .into_iter()
                    .cloned()
                    .collect(),
                page_search::Pattern::Advanced(regex) => {
                    let mut found: Vec<_> = entries
                        .iter()
                        .filter(|entry| {
                            self.log_level.matches(&entry.level)
                                && regex.is_match(&log_row_text(entry))
                        })
                        .cloned()
                        .collect();
                    if self.log_review.order == LogOrder::OldestFirst {
                        found.reverse();
                    }
                    found
                }
                page_search::Pattern::Invalid => Vec::new(),
            };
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
            let pause_context = self.snapshot.clone();
            let pause = if paused {
                subscription_button(
                    "log-pause",
                    self.locale.message(Message::ResumeLogs),
                    true,
                    cx,
                )
                .track_focus(&self.log_pause_focus)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.log_pause_focus.focus(window, cx);
                    this.refresh();
                    if !log_review_context_changed(&pause_context, &this.snapshot)
                        && let Some(history) = this.snapshot.logs.as_ref()
                    {
                        this.log_review.toggle_pause(|| history.recent());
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
                .track_focus(&self.log_pause_focus)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.log_pause_focus.focus(window, cx);
                    this.refresh();
                    if !log_review_context_changed(&pause_context, &this.snapshot)
                        && let Some(history) = this.snapshot.logs.as_ref()
                    {
                        this.log_review.toggle_pause(|| history.recent());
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
            .track_focus(&self.log_order_focus)
            .on_click(cx.listener(|this, _, window, cx| {
                this.log_order_focus.focus(window, cx);
                this.log_review.order.toggle();
                let oldest = this.log_review.order == LogOrder::OldestFirst;
                let _ = this.preferences.set_log_oldest_first(oldest);
                this.logs_list_state.set_follow_mode(if oldest {
                    FollowMode::Tail
                } else {
                    FollowMode::Normal
                });
                if oldest {
                    this.logs_list_state.scroll_to_end();
                } else {
                    this.logs_list_state.scroll_to(ListOffset {
                        item_ix: 0,
                        offset_in_item: px(0.),
                    });
                }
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
                let text = visible
                    .iter()
                    .map(|e| format!("[{}] [{}] {}", e.time, e.level, e.message))
                    .collect::<Vec<_>>()
                    .join("\n");
                let locale = self.locale;
                semantic_secondary_button(palette, "copy-all-logs", locale.message(Message::Copy))
                    .on_click(move |_, window, cx| {
                        notice::copy(text.clone(), locale, Message::LogCopied, window, cx);
                    })
            });
            tools.actions = Some(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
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
            let level_filters = segmented_trough(palette).flex_wrap().children(
                LogLevelFilter::ALL
                    .into_iter()
                    .enumerate()
                    .map(|(index, level)| {
                        let selected = self.log_level == level;
                        segmented_item(
                            palette,
                            ("log-level-filter", index),
                            self.locale.message(level.label()),
                            selected,
                            false,
                        )
                        .px_2()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.log_level = level;
                            let _ = this.preferences.set_log_level(level.saved_name());
                            cx.notify();
                        }))
                    }),
            );
            tools.toolbar = Some(
                div()
                    .id("log-filters-toolbar")
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(level_filters)
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_w(px(175.))
                            .items_center()
                            .gap_1()
                            .when(viewport < px(740.), |row| {
                                row.flex_basis(gpui_kit::relative(1.))
                            })
                            .child(page_shell::search_field(
                                "logs-filter-field",
                                &self.log_filter,
                            ))
                            .child(page_search::options_menu(self, Page::Logs, cx)),
                    )
                    .child(chip(
                        self.locale.visible_log_count(visible.len(), entries.len()),
                        palette.accent,
                        palette.accent_fill,
                    ))
                    .into_any_element(),
            );
            if matches!(pattern, page_search::Pattern::Invalid) {
                self.logs_list_state.reset(0);
                return panel.child(page_search::invalid_message(self.locale, palette));
            }
            if entries.is_empty() && (paused || guidance.is_none()) {
                self.logs_list_state.reset(0);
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
            if entries.is_empty() {
                self.logs_list_state.reset(0);
                return panel;
            }
            if visible.is_empty() {
                self.logs_list_state.reset(0);
                return panel.child(empty_state::centered_panel(
                    palette,
                    EmptyArt::NoMatches,
                    self.locale.message(Message::NoMatchingLogs),
                    self.locale.message(Message::LogFilterDetail),
                    None,
                ));
            }

            let stacked = stack_log_entry_metadata(viewport);
            let visible_len = visible.len();
            let oldest_first = self.log_review.order == LogOrder::OldestFirst;
            let (total_pushed, clear_gen) = history.stats();
            let filter_sig = {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                query.hash(&mut h);
                (self.log_level as u8).hash(&mut h);
                paused.hash(&mut h);
                let opts = self.search_options(Page::Logs);
                opts.hash(&mut h);
                h.finish()
            };

            // Keep ListState synchronized without calling remeasure() on idle repaints
            // (which would invalidate measured heights and break is_scrolled_to_end()).
            let prev_len = self.logs_list_state.item_count();
            let structure_changed = self.logs_last_order != self.log_review.order
                || self.logs_last_stacked != stacked
                || self.logs_last_clear_gen != clear_gen
                || self.logs_last_filter_sig != filter_sig;
            if structure_changed {
                self.logs_last_order = self.log_review.order;
                self.logs_last_stacked = stacked;
                self.logs_last_clear_gen = clear_gen;
                self.logs_last_filter_sig = filter_sig;
                self.logs_last_pushed = total_pushed;
                self.logs_list_state.reset(visible_len);
                self.logs_list_state.set_follow_mode(if oldest_first {
                    FollowMode::Tail
                } else {
                    FollowMode::Normal
                });
                if oldest_first {
                    self.logs_list_state.scroll_to_end();
                }
            } else if total_pushed != self.logs_last_pushed || prev_len != visible_len {
                let delta_pushed = total_pushed.saturating_sub(self.logs_last_pushed) as usize;
                self.logs_last_pushed = total_pushed;
                if oldest_first {
                    let unfiltered = visible_len == entries.len();
                    if visible_len > prev_len && (visible_len - prev_len) == delta_pushed {
                        // Pure tail append before hitting ring capacity.
                        self.logs_list_state
                            .splice(prev_len..prev_len, delta_pushed);
                    } else if unfiltered
                        && prev_len > 0
                        && delta_pushed > 0
                        && delta_pushed < prev_len
                    {
                        // Ring buffer rolled at capacity: drop oldest front items, append newest tail.
                        let kept_after_drop = prev_len.saturating_sub(delta_pushed);
                        let tail_add = visible_len.saturating_sub(kept_after_drop);
                        self.logs_list_state.splice(0..delta_pushed, 0);
                        if tail_add > 0 {
                            self.logs_list_state
                                .splice(kept_after_drop..kept_after_drop, tail_add);
                        }
                    } else {
                        self.logs_list_state.splice(0..prev_len, visible_len);
                    }
                } else {
                    self.logs_list_state.splice(0..prev_len, visible_len);
                }
            }

            let chrome = self.chrome_palette();
            tools.body_mode = page_shell::BodyMode::FullBleed;
            let list_state_for_jump = self.logs_list_state.clone();
            if oldest_first {
                let away_from_tail = !self.logs_list_state.is_following_tail()
                    && self.logs_list_state.is_scrolled_to_end() == Some(false);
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

            let visible = Arc::new(visible);
            let query_norm = query.trim().to_lowercase();
            let pattern = Arc::new(pattern);
            let locale = self.locale;
            let mono_font = typography::mono_font(cx);
            let list_view = gpui_kit::list(self.logs_list_state.clone(), move |index, _, _| {
                let Some(entry) = visible.get(index) else {
                    return div().into_any_element();
                };
                let (fg, bg) = log_level_badge_colors(palette, entry.level.as_str());
                let [time_matches, level_matches, message_matches] = match pattern.as_ref() {
                    page_search::Pattern::Advanced(regex) => {
                        page_search::log_highlights(regex, entry)
                    }
                    _ => log_match_ranges(entry, &query_norm),
                };
                let copy_line = format!("[{}] [{}] {}", entry.time, entry.level, entry.message);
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
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(fg))
                            .bg(rgb(bg))
                            .child(highlighted_log_text(
                                palette,
                                entry.level.clone(),
                                level_matches,
                            )),
                    );
                let message = div()
                    .id(("log-entry-message", index))
                    .test_support()
                    .min_w_0()
                    .when(stacked, |message| message.w_full())
                    .when(!stacked, |message| message.flex_1())
                    .font_family(mono_font.clone())
                    .text_size(px(12.5))
                    .child(highlighted_log_text(
                        palette,
                        entry.message.clone(),
                        message_matches,
                    ));
                let copy_btn = SemanticButton::new(("log-copy", index))
                    .accessibility_label(copy_label)
                    .flex_shrink_0()
                    .rounded_sm()
                    .px_2()
                    .py(px(2.))
                    .text_xs()
                    .text_color(rgb(palette.muted))
                    .cursor_pointer()
                    .hover(move |s| s.bg(rgb(palette.hover)).text_color(rgb(palette.text)))
                    .child(locale.message(Message::Copy))
                    .on_click(move |_, window, cx| {
                        notice::copy(copy_line.clone(), locale, Message::LogCopied, window, cx);
                    });
                if stacked {
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .px_3()
                        .py(px(6.))
                        .border_b_1()
                        .border_color(rgb(palette.divider))
                        .hover(move |s| s.bg(rgb(palette.hover)))
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(metadata)
                                .child(copy_btn),
                        )
                        .child(message)
                        .into_any_element()
                } else {
                    div()
                        .w_full()
                        .flex()
                        .items_start()
                        .gap_2()
                        .px_3()
                        .py(px(6.))
                        .border_b_1()
                        .border_color(rgb(palette.divider))
                        .hover(move |s| s.bg(rgb(palette.hover)))
                        .child(metadata)
                        .child(message)
                        .child(copy_btn)
                        .into_any_element()
                }
            })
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
