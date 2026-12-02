//! Rules and Rule Sets workspace page.
use super::super::*;
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
use gpui_kit::component::menu::{ContextMenuExt, PopupMenuItem};

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
const RULE_COLUMNS_MIN_WIDTH: Pixels = px(700.);

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn rule_row(
    line: impl IntoElement + Styled,
    kind: impl IntoElement + Styled,
    payload: impl IntoElement + Styled,
    policy: impl IntoElement + Styled,
) -> Div {
    div()
        .w_full()
        .flex()
        .gap_2()
        .px_3()
        .items_center()
        .text_sm()
        .child(line.w(px(42.)).flex_shrink_0().text_right())
        .child(kind.w(px(120.)).min_w_0().flex_shrink_0())
        .child(payload.flex_1().min_w_0())
        .child(policy.w(gpui_kit::relative(0.30)).min_w_0().flex_shrink_0())
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn policy_badge_colors(palette: Palette, proxy: &str) -> (u32, u32) {
    let upper = proxy.trim().to_ascii_uppercase();
    if upper == "DIRECT" {
        return (palette.good, palette.good_fill);
    }
    if upper.starts_with("REJECT") {
        return (palette.error, palette.error_fill);
    }
    let hash = proxy.bytes().fold(0u32, |acc, b| {
        acc.wrapping_mul(31).wrapping_add(u32::from(b))
    });
    match hash % 4 {
        0 => (palette.accent, palette.accent_fill),
        1 => (palette.good, palette.good_fill),
        2 => (palette.up, palette.warn_fill),
        _ => (palette.text, palette.canvas),
    }
}

impl Paw {
    pub(in crate::view) fn rules(
        &self,
        width: Pixels,
        tools: &mut PageTools,
        cx: &mut Context<Self>,
    ) -> Div {
        let palette = self.content_palette();
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if active_telemetry(&self.snapshot) {
            let button = semantic_secondary_button(
                palette,
                "refresh-rules",
                self.locale.message(Message::RefreshRules),
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.read_rules();
                cx.notify();
            }));
            let providers = semantic_secondary_button(
                palette,
                "rule-providers",
                self.locale.message(Message::RuleSets),
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.open_rule_providers(window, cx);
            }));
            let page = div().flex().flex_col().gap_3();
            let actions = div()
                .id("rules-toolbar")
                .flex()
                .items_center()
                .gap_2()
                .child(providers);
            return match &self.snapshot.rules {
                Some(rules) => {
                    let value = self.rule_filter.read(cx).value();
                    let pattern = self.search_pattern(Page::Rules, &value);
                    let results: Vec<(usize, usize)> = match &pattern {
                        page_search::Pattern::Plain(_) => rules
                            .iter()
                            .enumerate()
                            .filter(|(_, rule)| {
                                pattern.matches(&rule.payload)
                                    || pattern.matches(&rule.proxy)
                                    || pattern.matches(&rule.kind)
                            })
                            .map(|(index, _)| (index + 1, index))
                            .collect(),
                        page_search::Pattern::Advanced(regex) => rules
                            .iter()
                            .enumerate()
                            .filter(|(_, rule)| {
                                regex.is_match(&rule.payload)
                                    || regex.is_match(&rule.proxy)
                                    || regex.is_match(&rule.kind)
                            })
                            .map(|(index, _)| (index + 1, index))
                            .collect(),
                        page_search::Pattern::Invalid => Vec::new(),
                    };
                    let filter = div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap_2()
                        .child(page_shell::search_field(
                            "rules-payload-search",
                            &self.rule_filter,
                        ))
                        .child(page_search::options_menu(self, Page::Rules, cx))
                        .child(chip(
                            self.locale.rule_match_count(results.len(), rules.len()),
                            palette.accent,
                            palette.accent_fill,
                        ));
                    let rules_editor_btn = semantic_secondary_button(
                        palette,
                        "rules-open-custom-editor",
                        self.locale.message(Message::EnhanceRulesEditor),
                    )
                    .on_click(cx.listener(|paw, _, window, cx| {
                        paw.open_rules_editor_dialog(
                            Vec::new(),
                            Message::EnhanceRulesEditor,
                            window,
                            cx,
                        );
                    }));
                    tools.actions = Some(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(rules_editor_btn)
                            .child(button)
                            .into_any_element(),
                    );
                    tools.toolbar = Some(actions.child(filter).into_any_element());
                    if matches!(pattern, page_search::Pattern::Invalid) {
                        return page.child(page_search::invalid_message(
                            self.locale,
                            self.content_palette(),
                        ));
                    }
                    if results.is_empty() {
                        let (title, detail) = rule_empty_copy(rules.len());
                        return page.child(empty_state::centered_panel(
                            palette,
                            if rules.is_empty() {
                                EmptyArt::NoTelemetry
                            } else {
                                EmptyArt::NoMatches
                            },
                            self.locale.message(title),
                            self.locale.message(detail),
                            None,
                        ));
                    }
                    tools.body_mode = page_shell::BodyMode::FullBleed;
                    let scrolled = self.rules_scroll.0.borrow().base_handle.offset().y < px(-120.);
                    tools.scroll_top = page_shell::scroll_top_button(
                        scrolled,
                        self.locale,
                        self.chrome_palette(),
                        cx.listener(|this, _, _, cx| {
                            this.reset_rules_scroll();
                            cx.notify();
                        }),
                    );
                    let rules = std::sync::Arc::clone(rules);
                    let wide = width >= RULE_COLUMNS_MIN_WIDTH;
                    let total = results.len();
                    let locale = self.locale;
                    let list = uniform_list("rules-virtual-list", total, move |range, _, _| {
                        range
                            .map(|slot| {
                                let (line, index) = results[slot];
                                let rule = &rules[index];
                                let (policy_fg, policy_bg) =
                                    policy_badge_colors(palette, &rule.proxy);
                                let copy_text = if rule.payload.is_empty() {
                                    format!("{},{}", rule.kind, rule.proxy)
                                } else {
                                    format!("{},{},{}", rule.kind, rule.payload, rule.proxy)
                                };
                                let line = div()
                                    .font_features(typography::tabular_nums())
                                    .text_xs()
                                    .text_color(rgb(palette.muted))
                                    .child(line.to_string());
                                let kind = div()
                                    .min_w_0()
                                    .truncate()
                                    .text_xs()
                                    .text_color(rgb(palette.muted))
                                    .child(rule.kind.clone());
                                let payload = div()
                                    .id(("rule-row-payload", index))
                                    .test_support()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(if rule.payload.is_empty() {
                                        palette.muted
                                    } else {
                                        palette.text
                                    }))
                                    .child(if rule.payload.is_empty() {
                                        "—".into()
                                    } else {
                                        rule.payload.clone()
                                    });
                                let policy = div()
                                    .id(("rule-row-policy", index))
                                    .test_support()
                                    .min_w_0()
                                    .truncate()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(policy_fg))
                                    .child(rule.proxy.clone());
                                let row = if wide {
                                    rule_row(line, kind, payload, policy).h(px(34.))
                                } else {
                                    div()
                                        .w_full()
                                        .h(px(48.))
                                        .px_3()
                                        .flex()
                                        .items_center()
                                        .text_sm()
                                        .gap_3()
                                        .child(line.w(px(42.)).flex_shrink_0().text_right())
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .flex()
                                                .flex_col()
                                                .child(payload)
                                                .child(
                                                    div()
                                                        .flex()
                                                        .gap_2()
                                                        .items_center()
                                                        .child(kind)
                                                        .child(
                                                            div()
                                                                .size(px(4.))
                                                                .flex_shrink_0()
                                                                .rounded_full()
                                                                .bg(rgb(policy_bg)),
                                                        )
                                                        .child(policy.flex_1()),
                                                ),
                                        )
                                };
                                row.id(("rule-row", index))
                                    .test_support()
                                    .border_b_1()
                                    .border_color(rgb(palette.divider))
                                    .hover(move |s| s.bg(rgb(palette.hover)))
                                    .context_menu(move |menu, _, _| {
                                        let copy_text = copy_text.clone();
                                        menu.item(
                                            PopupMenuItem::new(locale.message(Message::Copy))
                                                .on_click(move |_, window, cx| {
                                                    notice::copy(
                                                        copy_text.clone(),
                                                        locale,
                                                        Message::LogCopied,
                                                        window,
                                                        cx,
                                                    );
                                                }),
                                        )
                                    })
                            })
                            .collect()
                    })
                    .flex_1()
                    .min_h_0()
                    .track_scroll(&self.rules_scroll);
                    let table = card_surface(palette)
                        .overflow_hidden()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .when(wide, |table| {
                            table.child(
                                rule_row(
                                    section_label(
                                        palette,
                                        self.locale.message(Message::RuleLineColumn),
                                    ),
                                    section_label(
                                        palette,
                                        self.locale.message(Message::RuleTypeColumn),
                                    ),
                                    section_label(
                                        palette,
                                        self.locale.message(Message::RuleMatchColumn),
                                    ),
                                    section_label(
                                        palette,
                                        self.locale.message(Message::RulePolicyColumn),
                                    )
                                    .id("rules-policy-column")
                                    .test_support(),
                                )
                                .id("rules-table-header")
                                .test_support()
                                .flex_shrink_0()
                                .py_2()
                                .bg(rgb(palette.chrome))
                                .border_b_1()
                                .border_color(rgb(palette.divider)),
                            )
                        })
                        .child(list);
                    page.flex_1().min_h_0().child(table)
                }
                None => {
                    let rules_editor_btn = semantic_secondary_button(
                        palette,
                        "rules-open-custom-editor",
                        self.locale.message(Message::EnhanceRulesEditor),
                    )
                    .on_click(cx.listener(|paw, _, window, cx| {
                        paw.open_rules_editor_dialog(
                            Vec::new(),
                            Message::EnhanceRulesEditor,
                            window,
                            cx,
                        );
                    }));
                    tools.actions = Some(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(rules_editor_btn)
                            .child(button)
                            .into_any_element(),
                    );
                    tools.toolbar = Some(actions.into_any_element());
                    page.child(empty_state::centered_panel(
                        palette,
                        EmptyArt::Unavailable,
                        self.locale.message(Message::NoRuleSnapshot),
                        self.locale.message(Message::RefreshRulesDetail),
                        None,
                    ))
                }
            };
        }
        let _ = (width, tools, cx);
        self.telemetry_placeholder(Message::NoRunningSession, Message::StartToViewRules)
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn open_rule_providers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        struct RuleProviders(Entity<Paw>);
        impl Render for RuleProviders {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let panel = self.0.update(cx, |paw, cx| paw.rule_sets(cx));
                div()
                    .id("rule-providers-dialog")
                    .test_support()
                    .max_h(window.viewport_size().height * 0.62)
                    .overflow_y_scroll()
                    .child(panel)
            }
        }

        self.rule_sets_open = true;
        self.rule_sets_read_failed = false;
        self.request_rule_sets_once();
        let owner = cx.entity();
        let panel = cx.new(|cx| {
            cx.observe(&owner, |_: &mut RuleProviders, _, cx| cx.notify())
                .detach();
            RuleProviders(owner.clone())
        });
        let palette = self.content_palette();
        let title = self.locale.message(Message::RuleSets);
        window.open_dialog(cx, move |dialog, _, _| {
            let owner = owner.clone();
            dialog::themed(dialog, title, px(560.), palette)
                .on_close(move |_, _, cx| {
                    owner.update(cx, |paw, cx| {
                        paw.rule_sets_open = false;
                        cx.notify();
                    });
                })
                .child(panel.clone())
        });
        cx.notify();
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn rule_sets(&self, cx: &mut Context<Self>) -> Div {
        let palette = self.content_palette();
        let pending = self.snapshot.rule_provider_pending;
        let refreshing = matches!(
            self.snapshot.rule_provider_refresh,
            meow_paw::app::RuleProviderRefresh::Queued(_)
                | meow_paw::app::RuleProviderRefresh::Running(_)
        ) || !self.rule_set_refresh_queue.is_empty();
        let read = semantic_secondary_button_state(
            palette,
            "read-rule-sets",
            self.locale.message(if pending {
                Message::ReadingRuleSets
            } else {
                Message::ReadRuleSets
            }),
            pending || refreshing,
        )
        .track_focus(&self.rule_sets_read_focus)
        .on_click(cx.listener(|this, _, _, cx| {
            if this.snapshot.rule_provider_pending {
                return;
            }
            this.rule_sets_read_failed = this
                .desktop
                .as_ref()
                .is_none_or(|desktop| desktop.read_rule_providers().is_err());
            cx.notify();
        }));
        let epoch = self.snapshot.probe_epoch;
        let eligible_names: Vec<String> = self
            .snapshot
            .rule_providers
            .as_ref()
            .map(|providers| {
                providers
                    .keys()
                    .filter(|name| self.snapshot.can_refresh_rule_provider(epoch, name))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let batch_active = !self.rule_set_refresh_queue.is_empty()
            || (self.rule_set_refresh_epoch.is_some() && refreshing);
        let refresh_all = (!eligible_names.is_empty() && self.desktop.is_some()).then(|| {
            if batch_active {
                semantic_secondary_button(
                    palette,
                    "rule-sets-refresh-cancel",
                    self.locale.message(Message::CloseMatchingCancel),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.rule_set_refresh_queue.clear();
                    this.rule_set_refresh_epoch = None;
                    cx.notify();
                }))
            } else {
                semantic_secondary_button(
                    palette,
                    "rule-sets-refresh-all",
                    self.locale.message(Message::RuleRefreshAll),
                )
                .disabled(pending || refreshing)
                .on_click(cx.listener(move |this, event, _, cx| {
                    if matches!(event, ClickEvent::Keyboard(_)) {
                        cx.stop_propagation();
                    }
                    if this.page == Page::Rules && this.rule_sets_open {
                        let total = eligible_names.len();
                        this.rule_set_refresh_queue = eligible_names.iter().cloned().collect();
                        this.rule_set_refresh_epoch = Some(epoch);
                        this.rule_set_refresh_batch = Some((total, 0, 0, 0));
                        this.advance_rule_set_refresh_queue();
                        cx.notify();
                    }
                }))
            }
        });
        let batch_summary = self.rule_set_refresh_batch.map(|(total, done, ok, fail)| {
            let text = match self.locale {
                Locale::ZhCn => format!("批量更新：{done}/{total}（成功 {ok}，失败 {fail}）"),
                Locale::En => format!("Batch update: {done}/{total} ({ok} ok, {fail} failed)"),
            };
            let (fg, bg) = if fail > 0 {
                (palette.error, palette.error_fill)
            } else if done >= total {
                (palette.good, palette.good_fill)
            } else {
                (palette.accent, palette.accent_fill)
            };
            compact_chip(text, fg, bg)
        });
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .children(batch_summary)
                    .children(refresh_all)
                    .child(read),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(self.locale.message(Message::RuleSetRefreshScope)),
            );
        if self.rule_sets_read_failed || self.snapshot.rule_provider_error.is_some() {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.error))
                    .child(self.locale.message(Message::RuleSetsUnavailable)),
            );
        }
        match &self.snapshot.rule_providers {
            None if !pending
                && !self.rule_sets_read_failed
                && self.snapshot.rule_provider_error.is_none() =>
            {
                panel.child(
                    div()
                        .text_sm()
                        .text_color(rgb(palette.muted))
                        .child(self.locale.message(Message::RuleSetsNotLoaded)),
                )
            }
            None => panel,
            Some(providers) if providers.is_empty() => panel.child(
                div()
                    .text_sm()
                    .text_color(rgb(palette.muted))
                    .child(self.locale.message(Message::RuleSetsEmpty)),
            ),
            Some(providers) => panel.children(providers.iter().enumerate().map(
                |(index, (name, provider))| {
                    let hidden = self.locale.message(Message::RuleSetRedacted);
                    let safe = |value: &str| safe_rule_set_text(value, hidden);
                    let mut details = format!(
                        "{} / {} · {}: {}",
                        safe(&provider.behavior),
                        safe(&provider.format),
                        self.locale.message(Message::RuleSetSource),
                        safe(&provider.vehicle_type)
                    );
                    if let Some(count) = provider.rule_count {
                        details.push_str(&format!(
                            " · {}: {}",
                            self.locale.message(Message::RuleSetCount),
                            count
                        ));
                    }
                    if let Some(updated) = &provider.updated_at {
                        let formatted =
                            super::connections::format_relative_time(updated, self.locale);
                        details.push_str(&format!(
                            " · {}: {}",
                            self.locale.message(Message::RuleSetUpdated),
                            safe(&formatted)
                        ));
                    }
                    let label = safe(name);
                    let refresh = self.rule_set_refresh(name, &label, index, cx);
                    div()
                        .border_t_1()
                        .border_color(rgb(palette.divider))
                        .pt_2()
                        .min_w_0()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .justify_between()
                                .gap_2()
                                .child(div().min_w_0().font_weight(FontWeight::MEDIUM).child(label))
                                .child(refresh),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(rgb(palette.muted))
                                .child(details),
                        )
                        .children(self.rule_set_refresh_feedback(name))
                },
            )),
        }
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    pub(in crate::view) fn advance_rule_set_refresh_queue(&mut self) {
        if self.snapshot.rule_provider_pending
            || matches!(
                self.snapshot.rule_provider_refresh,
                meow_paw::app::RuleProviderRefresh::Queued(_)
                    | meow_paw::app::RuleProviderRefresh::Running(_)
            )
        {
            return;
        }
        let Some(desktop) = self.desktop.as_ref() else {
            self.rule_set_refresh_queue.clear();
            return;
        };
        let epoch = self.snapshot.probe_epoch;
        if self.rule_set_refresh_epoch.is_some_and(|e| e != epoch) {
            self.rule_set_refresh_queue.clear();
            self.rule_set_refresh_epoch = None;
            self.rule_set_refresh_batch = None;
            return;
        }
        while let Some(next) = self.rule_set_refresh_queue.pop_front() {
            if self.snapshot.can_refresh_rule_provider(epoch, &next) {
                if let Err(err) = desktop.refresh_rule_provider(epoch, &next) {
                    self.error = Some(err.to_string());
                    self.rule_set_refresh_queue.clear();
                    self.rule_set_refresh_epoch = None;
                }
                break;
            }
        }
    }
}
