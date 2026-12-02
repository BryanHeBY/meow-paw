use super::*;
use meow_paw::engine::controller::RoutingMode;

impl Paw {
    pub(super) fn runtime_settings_toggle(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let palette = self.content_palette();
        let shown = self.show_runtime_settings;
        let receipt = self.snapshot.runtime_summary()?;
        let label = self.locale.message(if shown == Some(receipt.epoch) {
            Message::HideRuntimeSettings
        } else {
            Message::ShowRuntimeSettings
        });
        Some(
            semantic_secondary_button(palette, "toggle-runtime-settings", label).on_click(
                cx.listener(move |paw, event, _, cx| {
                    if matches!(event, ClickEvent::Keyboard(_)) {
                        cx.stop_propagation();
                    }
                    if paw.page == Page::Profiles
                        && paw
                            .snapshot
                            .runtime_summary()
                            .is_some_and(|current| current.epoch == receipt.epoch)
                    {
                        paw.show_runtime_settings = (paw.show_runtime_settings
                            != Some(receipt.epoch))
                        .then_some(receipt.epoch);
                        cx.notify();
                    }
                }),
            ),
        )
    }

    pub(super) fn runtime_settings_panel(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let palette = self.content_palette();
        let receipt = self.snapshot.runtime_summary()?;
        if self.show_runtime_settings != Some(receipt.epoch) {
            return None;
        }
        let mode = self.locale.message(match receipt.mode {
            Some(RoutingMode::Rule) => Message::ModeRule,
            Some(RoutingMode::Global) => Message::ModeGlobal,
            Some(RoutingMode::Direct) => Message::ModeDirect,
            _ => Message::Unavailable,
        });
        let active_name = self
            .snapshot
            .profile
            .as_deref()
            .map(|p| self.display_profile_name(p))
            .unwrap_or_else(|| "—".into());
        let rules_count = self
            .snapshot
            .rules
            .as_ref()
            .map(|r| r.len().to_string())
            .unwrap_or_else(|| "—".into());
        let (groups_count, nodes_count, groups_summary) = self
            .snapshot
            .inventory
            .as_ref()
            .map(|inv| {
                let mut summary: Vec<(String, String)> = inv
                    .groups
                    .iter()
                    .filter(|(_, g)| !g.hidden)
                    .map(|(name, g)| (name.clone(), g.kind.clone()))
                    .collect();
                summary.sort_by(|a, b| a.0.cmp(&b.0));
                (
                    summary.len().to_string(),
                    inv.nodes.len().to_string(),
                    summary,
                )
            })
            .unwrap_or_else(|| ("—".into(), "—".into(), Vec::new()));
        let core_version = self
            .snapshot
            .core_version
            .clone()
            .unwrap_or_else(|| "—".into());
        let row = |label, value: String| {
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .text_sm()
                .child(self.locale.message(label))
                .child(div().font_weight(FontWeight::MEDIUM).child(value))
        };
        let locale = self.locale;
        let preview_lines = {
            let mut lines = vec![
                format!(
                    "{}: {}",
                    locale.message(Message::RuntimeActiveProfile),
                    active_name
                ),
                format!(
                    "{}: 127.0.0.1:{}",
                    locale.message(Message::LocalListener),
                    receipt.mixed_port
                ),
                format!("{}: {}", locale.message(Message::RuntimeRoutingMode), mode),
                format!(
                    "{}: {}",
                    locale.message(Message::TunMode),
                    locale.message(Message::RuntimeTunDisabled)
                ),
                format!(
                    "{}: {}",
                    locale.message(Message::HomeCoreVersion),
                    core_version
                ),
                format!(
                    "{}: {}",
                    locale.message(Message::HomeRulesCount),
                    rules_count
                ),
                format!(
                    "{}: {}",
                    locale.message(Message::RuntimeGroupsCount),
                    groups_count
                ),
                format!(
                    "{}: {}",
                    locale.message(Message::RuntimeNodesCount),
                    nodes_count
                ),
            ];
            for (group, kind) in groups_summary.into_iter().take(40) {
                lines.push(format!("  - {group} ({kind})"));
            }
            lines.join("\n")
        };
        let open_modal = semantic_secondary_button(
            palette,
            "runtime-settings-modal-open",
            locale.message(Message::RuntimePreviewModal),
        )
        .text_xs()
        .on_click(cx.listener(move |_, event, window, cx| {
            if matches!(event, ClickEvent::Keyboard(_)) {
                cx.stop_propagation();
            }
            let body = preview_lines.clone();
            window.open_dialog(cx, move |dialog, window, cx| {
                dialog::themed(
                    dialog,
                    locale.message(Message::RuntimeSettings),
                    px(540.),
                    palette,
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(palette.muted))
                                .child(locale.message(Message::RuntimeRedactedNote)),
                        )
                        .child(
                            div()
                                .id("runtime-preview-modal-body")
                                .max_h(window.viewport_size().height * 0.5)
                                .overflow_y_scroll()
                                .rounded_md()
                                .bg(rgb(palette.canvas))
                                .border_1()
                                .border_color(rgb(palette.line))
                                .p_3()
                                .text_xs()
                                .font_family(typography::mono_font(cx))
                                .child(body.clone()),
                        ),
                )
                .footer(
                    semantic_secondary_button(
                        palette,
                        "runtime-preview-modal-close",
                        locale.message(Message::CloseConnection),
                    )
                    .on_click(|_, window, cx| window.close_dialog(cx)),
                )
            });
        }));
        let enhanced_badge = if self.snapshot.enhanced_active {
            compact_chip(
                self.locale.message(Message::EnhanceBadgeEnhanced),
                palette.accent,
                palette.accent_fill,
            )
        } else {
            compact_chip(
                self.locale.message(Message::EnhanceBadgeOriginal),
                palette.muted,
                palette.canvas,
            )
        };
        // The mixed listener bind and TUN policy are enforced by Profile::managed.
        Some(
            themed_card(palette)
                .id("runtime-settings-preview")
                .test_support()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(section_label(
                                    palette,
                                    self.locale.message(Message::RuntimeSettings),
                                ))
                                .child(enhanced_badge),
                        )
                        .child(open_modal),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(palette.muted))
                        .child(self.locale.message(Message::RuntimeSettingsPrivate)),
                )
                .child(row(Message::RuntimeActiveProfile, active_name))
                .child(row(
                    Message::LocalListener,
                    format!("127.0.0.1:{}", receipt.mixed_port),
                ))
                .child(row(Message::RuntimeRoutingMode, mode.to_owned()))
                .child(row(
                    Message::TunMode,
                    self.locale.message(Message::RuntimeTunDisabled).to_owned(),
                ))
                .child(row(Message::HomeRulesCount, rules_count))
                .child(row(Message::RuntimeGroupsCount, groups_count)),
        )
    }
}
