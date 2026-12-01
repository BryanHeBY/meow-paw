//! Rules and Rule Sets workspace page.
use super::super::*;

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
        1 => (palette.down, palette.canvas),
        2 => (palette.up, palette.canvas),
        _ => (palette.warn, palette.canvas),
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
            let button = secondary_button(
                palette,
                "refresh-rules",
                self.locale.message(Message::RefreshRules),
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.read_rules();
                cx.notify();
            }));
            let rules_tab = subscription_button(
                "rules-tab",
                self.locale.message(Message::Rules),
                !self.rule_sets_open,
                cx,
            )
            .toggled(!self.rule_sets_open)
            .track_focus(&self.rules_tab_focus)
            .on_click(cx.listener(|this, _, window, cx| {
                this.rules_tab_focus.focus(window, cx);
                this.rule_sets_open = false;
                cx.notify();
            }));
            let rule_sets_tab = subscription_button(
                "rule-sets-tab",
                self.locale.message(Message::RuleSets),
                self.rule_sets_open,
                cx,
            )
            .toggled(self.rule_sets_open)
            .track_focus(&self.rule_sets_tab_focus)
            .on_click(cx.listener(|this, _, window, cx| {
                this.rule_sets_tab_focus.focus(window, cx);
                this.rule_sets_open = true;
                this.rule_sets_read_failed = false;
                this.request_rule_sets_once();
                cx.notify();
            }));
            let page = div().flex().flex_col().gap_3();
            // On very narrow windows keep the input useful instead of compressing it
            // between the fixed-width actions and count.
            let wrap = width < px(740.);
            let actions = div()
                .id("rules-toolbar")
                .flex()
                .when(wrap, |row| row.flex_wrap())
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_shrink_0()
                        .gap_2()
                        .child(rules_tab)
                        .child(rule_sets_tab),
                );
            if self.rule_sets_open {
                tools.toolbar = Some(actions.into_any_element());
                return page.child(self.rule_sets(cx));
            }
            return match &self.snapshot.rules {
                Some(rules) => {
                    let value = self.rule_filter.read(cx).value();
                    let pattern = self.search_pattern(Page::Rules, &value);
                    let results: Vec<(usize, usize)> = match &pattern {
                        page_search::Pattern::Plain(_) => {
                            meow_paw::rule_inspection::matching_rules(rules, &value)
                                .into_iter()
                                .map(|(line, _)| (line, line - 1))
                                .collect()
                        }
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
                        .when(wrap, |filter| filter.flex_basis(px(280.)))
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
                        return page.child(empty_state::themed_panel(
                            palette,
                            if rules.is_empty() {
                                EmptyArt::NoTelemetry
                            } else {
                                EmptyArt::NoMatches
                            },
                            self.locale.message(title),
                            self.locale.message(detail),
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
                    let total = results.len();
                    let list = uniform_list("rules-virtual-list", total, move |range, _, _| {
                        range
                            .map(|slot| {
                                let (line, index) = results[slot];
                                let rule = &rules[index];
                                let (policy_fg, policy_bg) =
                                    policy_badge_colors(palette, &rule.proxy);
                                rule_row(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(palette.muted))
                                        .child(line.to_string()),
                                    div().min_w_0().flex().items_center().child(compact_chip(
                                        rule.kind.clone(),
                                        palette.muted,
                                        palette.canvas,
                                    )),
                                    div()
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
                                        }),
                                    div().min_w_0().flex().items_center().child(compact_chip(
                                        rule.proxy.clone(),
                                        policy_fg,
                                        policy_bg,
                                    )),
                                )
                                .h(px(34.))
                                .border_b_1()
                                .border_color(rgb(palette.line))
                            })
                            .collect()
                    })
                    .flex_1()
                    .min_h_0()
                    .track_scroll(&self.rules_scroll);
                    let table = themed_card(palette)
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .child(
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
                                ),
                            )
                            .id("rules-table-header")
                            .test_support()
                            .flex_shrink_0()
                            .bg(rgb(palette.accent_fill))
                            .rounded_md(),
                        )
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
                    page.child(empty_state::themed_panel(
                        palette,
                        EmptyArt::Unavailable,
                        self.locale.message(Message::NoRuleSnapshot),
                        self.locale.message(Message::RefreshRulesDetail),
                    ))
                }
            };
        }
        let _ = (width, tools, cx);
        self.telemetry_placeholder(Message::NoRunningSession, Message::StartToViewRules)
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
        let read = subscription_button(
            "read-rule-sets",
            self.locale.message(if pending {
                Message::ReadingRuleSets
            } else {
                Message::ReadRuleSets
            }),
            false,
            cx,
        )
        .track_focus(&self.rule_sets_read_focus)
        .disabled(pending || refreshing)
        .when(pending, |read| read.opacity(0.65))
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
        let refresh_all = (!eligible_names.is_empty() && self.desktop.is_some()).then(|| {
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
                    this.rule_set_refresh_queue = eligible_names.iter().cloned().collect();
                    this.advance_rule_set_refresh_queue();
                    cx.notify();
                }
            }))
        });
        let mut panel = themed_card(palette)
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.locale.message(Message::RuleSets)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .children(refresh_all)
                            .child(read),
                    ),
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
                        details.push_str(&format!(
                            " · {}: {}",
                            self.locale.message(Message::RuleSetUpdated),
                            safe(updated)
                        ));
                    }
                    let label = safe(name);
                    let refresh = self.rule_set_refresh(name, &label, index, cx);
                    div()
                        .border_t_1()
                        .border_color(rgb(palette.line))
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
        while let Some(next) = self.rule_set_refresh_queue.pop_front() {
            if self.snapshot.can_refresh_rule_provider(epoch, &next) {
                if let Err(err) = desktop.refresh_rule_provider(epoch, &next) {
                    self.error = Some(err.to_string());
                    self.rule_set_refresh_queue.clear();
                }
                break;
            }
        }
    }
}
