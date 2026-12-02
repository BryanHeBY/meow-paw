//! YAML Merge editor, Visual Rules Editor, and Create-Rule-from-Connection dialogs.
use super::*;
use gpui_kit::component::{
    input::{Textarea, TextareaState},
    switch::Switch,
};
use meow_paw::profile::{
    Profile,
    enhance::{
        CustomRule, EnhanceConfig, EnhanceFailure, EnhanceReport, LogLevel, RuleKind,
        apply_enhancements,
    },
};

#[derive(Clone)]
pub(super) enum MergeEditorTarget {
    Global,
    Dns,
    Profile(String, String),
    Script,
}

struct MergeEditorPanel {
    owner: Entity<Paw>,
    target: MergeEditorTarget,
    textarea: Entity<TextareaState>,
    preview: Option<Result<EnhanceReport, EnhanceFailure>>,
}

impl MergeEditorPanel {
    fn draft_config(&self, cx: &App) -> EnhanceConfig {
        let mut config = self.owner.read(cx).preferences.enhance_config().clone();
        let text = self.textarea.read(cx).value().to_string();
        match &self.target {
            MergeEditorTarget::Global => config.global_merge = text,
            MergeEditorTarget::Dns => config.dns_override = text,
            MergeEditorTarget::Profile(key, _) => config.set_profile_merge(key.clone(), text),
            MergeEditorTarget::Script => config.script = text,
        }
        config
    }

    fn run_validation(&mut self, cx: &mut Context<Self>) {
        let config = self.draft_config(cx);
        let profile_path = match &self.target {
            MergeEditorTarget::Profile(p, _) => Some(PathBuf::from(p)),
            MergeEditorTarget::Global | MergeEditorTarget::Dns | MergeEditorTarget::Script => {
                self.owner.read(cx).profile.clone()
            }
        };
        let base = profile_path
            .as_deref()
            .and_then(|path| load_profile_for_preview(self.owner.read(cx), path))
            .unwrap_or_else(|| {
                Profile::parse("mode: rule\nrules:\n  - MATCH,DIRECT\n")
                    .expect("synthetic preview profile")
            });
        let key_str = profile_path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned());
        self.preview = Some(
            apply_enhancements(&base, key_str.as_deref(), &config, true).map(|(_, report)| report),
        );
        cx.notify();
    }

    fn save(&mut self, reapply: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.run_validation(cx);
        if matches!(self.preview, Some(Err(_))) {
            return;
        }
        let config = self.draft_config(cx);
        let ok = self.owner.update(cx, |paw, cx| {
            paw.save_enhance_config(config, reapply, window, cx)
        });
        if ok {
            window.close_dialog(cx);
        }
    }
}

fn load_profile_for_preview(paw: &Paw, path: &Path) -> Option<Profile> {
    if let Some((store, id)) = paw.subscription_for(path) {
        let record = store.read(id).ok()?;
        return Profile::parse(record.yaml()).ok();
    }
    let raw = std::fs::read_to_string(path).ok()?;
    Profile::parse(&raw).ok()
}

impl Render for MergeEditorPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paw = self.owner.read(cx);
        let palette = paw.content_palette();
        let locale = paw.locale;
        let has_running = paw.state().1.is_some();

        let log_view = match &self.preview {
            None => None,
            Some(Ok(report)) => Some(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(compact_chip(
                                format!(
                                    "{}: {} -> {}",
                                    locale.message(Message::Rules),
                                    report.base_rules,
                                    report.final_rules
                                ),
                                palette.good,
                                palette.good_fill,
                            ))
                            .when(!report.merged_keys.is_empty(), |el| {
                                el.child(compact_chip(
                                    report.merged_keys.join(", "),
                                    palette.accent,
                                    palette.accent_fill,
                                ))
                            }),
                    )
                    .child(render_enhance_log(palette, locale, &report.log))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(palette.muted))
                            .child(locale.message(Message::EnhancePreviewTitle)),
                    )
                    .child(
                        div()
                            .id("enhance-redacted-preview")
                            .max_h(window.viewport_size().height * 0.24)
                            .overflow_y_scroll()
                            .rounded_md()
                            .border_1()
                            .border_color(rgb(palette.line))
                            .bg(rgb(palette.canvas))
                            .p_2()
                            .text_xs()
                            .font_family(typography::mono_font(cx))
                            .child(report.redacted_preview.clone()),
                    ),
            ),
            Some(Err(failure)) => Some(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .p_2()
                            .rounded_md()
                            .bg(rgb(palette.error_fill))
                            .text_xs()
                            .text_color(rgb(palette.error))
                            .child(format!("[{}] {}", failure.stage, failure.message)),
                    )
                    .child(render_enhance_log(palette, locale, &failure.log)),
            ),
        };

        let editing_dns = matches!(self.target, MergeEditorTarget::Dns);
        let hint = match self.target {
            MergeEditorTarget::Script => locale.message(Message::EnhanceScriptHint),
            MergeEditorTarget::Dns => locale.message(Message::SettingsDnsHint),
            MergeEditorTarget::Global | MergeEditorTarget::Profile(_, _) => {
                locale.message(Message::EnhanceMergeHint)
            }
        };

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(div().text_xs().text_color(rgb(palette.muted)).child(hint))
            .child(
                div().id("enhance-text-editor").test_support().child(
                    Textarea::new(&self.textarea)
                        .when(editing_dns, |input| {
                            input.aria_label(locale.message(Message::SettingsDns))
                        })
                        .h(px(200.))
                        .font_family(typography::mono_font(cx))
                        .text_xs(),
                ),
            )
            .child(
                div()
                    .pt_3()
                    .border_t_1()
                    .border_color(rgb(palette.divider))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        semantic_secondary_button(
                            palette,
                            "enhance-merge-validate",
                            locale.message(Message::EnhanceValidatePreview),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.run_validation(cx);
                        })),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                semantic_secondary_button(
                                    palette,
                                    "enhance-merge-save",
                                    locale.message(Message::EnhanceSave),
                                )
                                .on_click(cx.listener(
                                    |this, _, window, cx| {
                                        this.save(false, window, cx);
                                    },
                                )),
                            )
                            .when(has_running, |row| {
                                row.child(
                                    subscription_button(
                                        "enhance-merge-save-apply",
                                        locale.message(Message::EnhanceSaveAndApply),
                                        true,
                                        cx,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, window, cx| {
                                            this.save(true, window, cx);
                                        },
                                    )),
                                )
                            }),
                    ),
            )
            .children(log_view)
    }
}

fn render_enhance_log(
    palette: Palette,
    locale: Locale,
    entries: &[meow_paw::profile::enhance::EnhanceLogEntry],
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(palette.muted))
                .child(locale.message(Message::EnhanceLogTitle)),
        )
        .children(entries.iter().map(|entry| {
            let color = match entry.level {
                LogLevel::Info => palette.muted,
                LogLevel::Warn => palette.up,
                LogLevel::Error => palette.error,
            };
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_xs()
                .text_color(rgb(color))
                .child(compact_chip(entry.stage, color, palette.canvas))
                .child(entry.message.clone())
        }))
}

struct RulesEditorPanel {
    owner: Entity<Paw>,
    rules: Vec<CustomRule>,
    kind: RuleKind,
    payload: Entity<InputState>,
    target: String,
    prepend: bool,
    no_resolve: bool,
    quick_candidates: Vec<(RuleKind, String)>,
    validation_error: Option<String>,
}

impl RulesEditorPanel {
    fn add_current_rule(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let payload = self.payload.read(cx).value().trim().to_owned();
        let candidate = CustomRule {
            kind: self.kind,
            payload,
            target: self.target.clone(),
            no_resolve: self.no_resolve && self.kind.supports_no_resolve(),
            prepend: self.prepend,
            enabled: true,
        };
        if candidate.format_rule().is_some() {
            self.rules.push(candidate);
            self.payload.update(cx, |input, cx| {
                input.set_value("", window, cx);
            });
            cx.notify();
        }
    }

    fn save(&mut self, reapply: bool, window: &mut Window, cx: &mut Context<Self>) {
        // If user typed a rule but clicked Save directly without Add, include it when valid.
        let pending_payload = self.payload.read(cx).value().trim().to_owned();
        if !pending_payload.is_empty() {
            let candidate = CustomRule {
                kind: self.kind,
                payload: pending_payload,
                target: self.target.clone(),
                no_resolve: self.no_resolve && self.kind.supports_no_resolve(),
                prepend: self.prepend,
                enabled: true,
            };
            if candidate.format_rule().is_some() && !self.rules.contains(&candidate) {
                self.rules.push(candidate);
            }
        }
        let mut config = self.owner.read(cx).preferences.enhance_config().clone();
        config.custom_rules = self.rules.clone();
        if let Err(err) = self.owner.read(cx).validate_enhance_config(&config) {
            self.validation_error = Some(err);
            cx.notify();
            return;
        }
        self.validation_error = None;
        let ok = self.owner.update(cx, |paw, cx| {
            paw.save_enhance_config(config, reapply, window, cx)
        });
        if ok {
            window.close_dialog(cx);
        }
    }
}

impl Render for RulesEditorPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paw = self.owner.read(cx);
        let palette = paw.content_palette();
        let locale = paw.locale;
        let has_running = paw.state().1.is_some();

        let mut targets = vec!["DIRECT".to_owned(), "REJECT".to_owned()];
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if let Some(inv) = paw.snapshot.inventory.as_ref() {
            let mut groups: Vec<String> = inv
                .groups
                .iter()
                .filter(|(_, g)| !g.hidden)
                .map(|(name, _)| name.clone())
                .collect();
            groups.sort();
            for group in groups.into_iter().take(8) {
                if !targets.contains(&group) {
                    targets.push(group);
                }
            }
        }

        let quick_row =
            (!self.quick_candidates.is_empty()).then(|| {
                div().flex().flex_wrap().gap_1().children(
                    self.quick_candidates
                        .iter()
                        .enumerate()
                        .map(|(idx, (k, p))| {
                            let kind = *k;
                            let payload = p.clone();
                            let active = self.kind == kind
                                && self.payload.read(cx).value().trim() == payload;
                            subscription_button(
                                ("conn-rule-candidate", idx),
                                format!("{}: {}", kind.as_str(), payload),
                                active,
                                cx,
                            )
                            .px_2()
                            .py_1()
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.kind = kind;
                                    this.no_resolve = kind.supports_no_resolve();
                                    let val = payload.clone();
                                    this.payload.update(cx, |input, cx| {
                                        input.set_value(val, window, cx);
                                    });
                                    cx.notify();
                                },
                            ))
                        }),
                )
            });

        let rule_count = self.rules.len();
        let list_body = if self.rules.is_empty() {
            div()
                .p_3()
                .rounded_md()
                .bg(rgb(palette.canvas))
                .text_xs()
                .text_color(rgb(palette.muted))
                .child(locale.message(Message::EnhanceRuleEmpty))
                .into_any_element()
        } else {
            div()
                .id("enhance-rules-list")
                .max_h(window.viewport_size().height * 0.28)
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_1()
                .children(self.rules.iter().enumerate().map(|(index, rule)| {
                    let formatted = rule
                        .format_rule()
                        .unwrap_or_else(|| format!("{},{}", rule.kind.as_str(), rule.payload));
                    let enabled = rule.enabled;
                    let pos_label = locale.message(if rule.prepend {
                        Message::EnhanceRulePrepend
                    } else {
                        Message::EnhanceRuleAppend
                    });
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .border_1()
                        .border_color(rgb(palette.divider))
                        .bg(rgb(palette.canvas))
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    Switch::new(("custom-rule-enable", index))
                                        .checked(enabled)
                                        .on_change(cx.listener(move |this, next: &bool, _, cx| {
                                            if let Some(item) = this.rules.get_mut(index) {
                                                item.enabled = *next;
                                                cx.notify();
                                            }
                                        })),
                                )
                                .child(compact_chip(pos_label, palette.muted, palette.surface))
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_xs()
                                        .font_family(typography::mono_font(cx))
                                        .text_color(rgb(if enabled {
                                            palette.text
                                        } else {
                                            palette.muted
                                        }))
                                        .child(formatted),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    semantic_secondary_button(
                                        palette,
                                        ("custom-rule-up", index),
                                        "↑",
                                    )
                                    .disabled(index == 0)
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            if index > 0 && index < this.rules.len() {
                                                this.rules.swap(index - 1, index);
                                                cx.notify();
                                            }
                                        },
                                    )),
                                )
                                .child(
                                    semantic_secondary_button(
                                        palette,
                                        ("custom-rule-down", index),
                                        "↓",
                                    )
                                    .disabled(index + 1 >= rule_count)
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            if index + 1 < this.rules.len() {
                                                this.rules.swap(index, index + 1);
                                                cx.notify();
                                            }
                                        },
                                    )),
                                )
                                .child(
                                    ghost_icon_button(
                                        palette,
                                        ("custom-rule-del", index),
                                        "icons/close.svg",
                                        match locale {
                                            Locale::En => "Delete",
                                            Locale::ZhCn => "删除",
                                        },
                                        false,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            if index < this.rules.len() {
                                                this.rules.remove(index);
                                                cx.notify();
                                            }
                                        },
                                    )),
                                ),
                        )
                }))
                .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .gap_3()
            .children(quick_row)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(section_label(
                        palette,
                        locale.message(Message::RuleTypeColumn),
                    ))
                    .child(div().flex().flex_wrap().gap_1().children(
                        RuleKind::ALL.into_iter().enumerate().map(|(idx, kind)| {
                            subscription_button(
                                ("rule-kind", idx),
                                kind.as_str(),
                                self.kind == kind,
                                cx,
                            )
                            .px_2()
                            .py_1()
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.kind = kind;
                                    if !kind.supports_no_resolve() {
                                        this.no_resolve = false;
                                    }
                                    cx.notify();
                                },
                            ))
                        }),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .min_w(px(220.))
                            .flex_1()
                            .child(Input::new(&self.payload)),
                    )
                    .child(
                        subscription_button(
                            "rule-pos-toggle",
                            locale.message(if self.prepend {
                                Message::EnhanceRulePrepend
                            } else {
                                Message::EnhanceRuleAppend
                            }),
                            false,
                            cx,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.prepend = !this.prepend;
                            cx.notify();
                        })),
                    )
                    .when(self.kind.supports_no_resolve(), |row| {
                        row.child(
                            subscription_button(
                                "rule-no-resolve",
                                locale.message(Message::EnhanceRuleNoResolve),
                                self.no_resolve,
                                cx,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.no_resolve = !this.no_resolve;
                                cx.notify();
                            })),
                        )
                    })
                    .child(
                        subscription_button(
                            "rule-add-btn",
                            locale.message(Message::EnhanceRuleAdd),
                            true,
                            cx,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.add_current_rule(window, cx);
                        })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(section_label(
                        palette,
                        locale.message(Message::RulePolicyColumn),
                    ))
                    .child(div().flex().flex_wrap().gap_1().children(
                        targets.into_iter().enumerate().map(|(idx, target)| {
                            let selected = self.target == target;
                            let target_val = target.clone();
                            subscription_button(("rule-target", idx), target, selected, cx)
                                .px_2()
                                .py_1()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.target = target_val.clone();
                                    cx.notify();
                                }))
                        }),
                    )),
            )
            .child(list_body)
            .child(
                div()
                    .pt_3()
                    .border_t_1()
                    .border_color(rgb(palette.divider))
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .child(
                        semantic_secondary_button(
                            palette,
                            "enhance-rules-save",
                            locale.message(Message::EnhanceSave),
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.save(false, window, cx);
                        })),
                    )
                    .when(has_running, |row| {
                        row.child(
                            subscription_button(
                                "enhance-rules-save-apply",
                                locale.message(Message::EnhanceSaveAndApply),
                                true,
                                cx,
                            )
                            .on_click(cx.listener(
                                |this, _, window, cx| {
                                    this.save(true, window, cx);
                                },
                            )),
                        )
                    }),
            )
            .when_some(self.validation_error.as_ref(), |el, err| {
                el.child(
                    div()
                        .text_xs()
                        .text_color(rgb(palette.error))
                        .child(err.clone()),
                )
            })
    }
}

impl Paw {
    pub(super) fn validate_enhance_config(&self, config: &EnhanceConfig) -> Result<(), String> {
        let profile_path = self.profile.clone();
        let base = profile_path
            .as_deref()
            .and_then(|path| load_profile_for_preview(self, path))
            .unwrap_or_else(|| {
                Profile::parse("mode: rule\nrules:\n  - MATCH,DIRECT\n")
                    .expect("synthetic preview profile")
            });
        let key_str = profile_path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned());
        apply_enhancements(&base, key_str.as_deref(), config, true)
            .map(|_| ())
            .map_err(|failure| format!("{}: {}", failure.stage, failure.message))
    }

    pub(super) fn save_enhance_config(
        &mut self,
        config: EnhanceConfig,
        reapply: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.validate_enhance_config(&config).is_err() {
            notice::report(
                "enhance-save",
                self.locale,
                Err(Message::EnhanceSaveFailed),
                window,
                cx,
            );
            cx.notify();
            return false;
        }
        let previous = self.preferences.enhance_config().clone();
        if self.preferences.set_enhance_config(config.clone()).is_err() {
            notice::report(
                "enhance-save",
                self.locale,
                Err(Message::EnhanceSaveFailed),
                window,
                cx,
            );
            cx.notify();
            return false;
        }
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if let Some(desktop) = &self.desktop {
            desktop.set_enhance_config(config);
            if reapply && let Some(active) = self.snapshot.profile.clone() {
                let apply_result = if let Some((store, id)) = self.subscription_for(&active) {
                    desktop.apply_subscription(store, id)
                } else {
                    desktop.apply_profile(active)
                };
                if apply_result.is_err() {
                    let _ = self.preferences.set_enhance_config(previous.clone());
                    desktop.set_enhance_config(previous);
                    notice::report(
                        "enhance-save",
                        self.locale,
                        Err(Message::EnhanceSaveFailed),
                        window,
                        cx,
                    );
                    cx.notify();
                    return false;
                }
            }
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        let _ = (reapply, previous);
        notice::report(
            "enhance-save",
            self.locale,
            Ok(Message::EnhanceSaved),
            window,
            cx,
        );
        cx.notify();
        true
    }

    pub(super) fn open_merge_editor_dialog(
        &mut self,
        profile_target: Option<(String, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = match profile_target {
            None => MergeEditorTarget::Global,
            Some((key, name)) => MergeEditorTarget::Profile(key, name),
        };
        self.open_enhance_text_dialog(target, window, cx);
    }

    pub(super) fn open_dns_merge_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_enhance_text_dialog(MergeEditorTarget::Dns, window, cx);
    }

    pub(super) fn open_script_editor_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_enhance_text_dialog(MergeEditorTarget::Script, window, cx);
    }

    fn open_enhance_text_dialog(
        &mut self,
        target: MergeEditorTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let palette = self.content_palette();
        let locale = self.locale;
        let owner = cx.entity();
        let initial_text = match &target {
            MergeEditorTarget::Global => self.preferences.enhance_config().global_merge.clone(),
            MergeEditorTarget::Dns => self.preferences.enhance_config().dns_override.clone(),
            MergeEditorTarget::Profile(key, _) => self
                .preferences
                .enhance_config()
                .profile_merge(key)
                .to_owned(),
            MergeEditorTarget::Script => self.preferences.enhance_config().script.clone(),
        };
        let title = match &target {
            MergeEditorTarget::Global => locale.message(Message::EnhanceGlobalMerge).to_owned(),
            MergeEditorTarget::Dns => locale.message(Message::SettingsDns).to_owned(),
            MergeEditorTarget::Profile(_, name) => {
                format!("{}: {name}", locale.message(Message::EnhanceProfileMerge))
            }
            MergeEditorTarget::Script => locale.message(Message::EnhanceScriptEditor).to_owned(),
        };
        let focus_dns = matches!(target, MergeEditorTarget::Dns);
        let textarea = cx.new(|cx| TextareaState::new(window, cx).default_value(initial_text));
        let editor_focus = textarea.focus_handle(cx);
        let panel = cx.new(|_| MergeEditorPanel {
            owner,
            target,
            textarea,
            preview: None,
        });
        window.open_dialog(cx, move |dialog, _, _| {
            dialog::themed(dialog, title.clone(), px(640.), palette).child(panel.clone())
        });
        if focus_dns {
            window.on_next_frame(move |window, cx| editor_focus.focus(window, cx));
        }
    }

    pub(super) fn open_rules_editor_dialog(
        &mut self,
        quick_candidates: Vec<(RuleKind, String)>,
        title_msg: Message,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let palette = self.content_palette();
        let locale = self.locale;
        let owner = cx.entity();
        let rules = self.preferences.enhance_config().custom_rules.clone();
        let (initial_kind, initial_payload) = quick_candidates
            .first()
            .cloned()
            .unwrap_or((RuleKind::DomainSuffix, String::new()));
        let payload = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(locale.message(Message::EnhanceRulePayloadPlaceholder))
                .default_value(initial_payload)
        });
        let panel = cx.new(|_| RulesEditorPanel {
            owner,
            rules,
            kind: initial_kind,
            payload,
            target: "DIRECT".to_owned(),
            prepend: true,
            no_resolve: initial_kind.supports_no_resolve(),
            quick_candidates,
            validation_error: None,
        });
        let title = locale.message(title_msg);
        window.open_dialog(cx, move |dialog, _, _| {
            dialog::themed(dialog, title, px(640.), palette).child(panel.clone())
        });
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    pub(super) fn open_rule_from_connection(
        &mut self,
        conn: &meow_paw::engine::controller::Connection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        const MULTI_PART_TLDS: &[&str] = &[
            "co.uk", "org.uk", "ac.uk", "gov.uk", "com.cn", "net.cn", "org.cn", "gov.cn", "edu.cn",
            "co.jp", "ne.jp", "or.jp", "ac.jp", "com.au", "net.au", "org.au", "com.hk", "com.tw",
            "org.tw", "com.sg", "co.kr", "com.br", "co.nz",
        ];
        let mut candidates: Vec<(RuleKind, String)> = Vec::new();
        let mut push_unique = |kind: RuleKind, val: String| {
            if !val.is_empty() && !candidates.iter().any(|(k, v)| *k == kind && v == &val) {
                candidates.push((kind, val));
            }
        };
        for raw_host in [conn.metadata.host.trim(), conn.metadata.sniff_host.trim()] {
            if !raw_host.is_empty() && raw_host != "—" {
                push_unique(RuleKind::Domain, raw_host.to_owned());
                let parts: Vec<&str> = raw_host.split('.').collect();
                if parts.len() >= 2 {
                    let last2 = format!("{}.{}", parts[parts.len() - 2], parts[parts.len() - 1])
                        .to_ascii_lowercase();
                    let suffix = if MULTI_PART_TLDS.contains(&last2.as_str()) {
                        if parts.len() >= 3 {
                            Some(format!(
                                "{}.{}.{}",
                                parts[parts.len() - 3],
                                parts[parts.len() - 2],
                                parts[parts.len() - 1]
                            ))
                        } else {
                            None
                        }
                    } else {
                        Some(format!(
                            "{}.{}",
                            parts[parts.len() - 2],
                            parts[parts.len() - 1]
                        ))
                    };
                    if let Some(suffix) = suffix
                        && suffix != raw_host
                    {
                        push_unique(RuleKind::DomainSuffix, suffix);
                    }
                }
            }
        }
        let clean_ip = conn.metadata.destination_ip.trim();
        if !clean_ip.is_empty() && clean_ip != "—" {
            let cidr = if clean_ip.contains(':') {
                format!("{clean_ip}/128")
            } else {
                format!("{clean_ip}/32")
            };
            let kind = if clean_ip.contains(':') {
                RuleKind::IpCidr6
            } else {
                RuleKind::IpCidr
            };
            push_unique(kind, cidr);
        }
        let clean_src = conn.metadata.source_ip.trim();
        if !clean_src.is_empty() && clean_src != "—" && !clean_src.contains(':') {
            push_unique(RuleKind::SrcIpCidr, format!("{clean_src}/32"));
        }
        let clean_port = match &conn.metadata.destination_port {
            serde_json::Value::String(s) => s.trim().to_owned(),
            serde_json::Value::Number(n) => n.to_string(),
            _ => String::new(),
        };
        if !clean_port.is_empty() && clean_port.chars().all(|c| c.is_ascii_digit()) {
            push_unique(RuleKind::DstPort, clean_port);
        }
        let clean_proc = conn.metadata.process.trim();
        if !clean_proc.is_empty() && clean_proc != "—" {
            push_unique(RuleKind::ProcessName, clean_proc.to_owned());
        }
        self.open_rules_editor_dialog(candidates, Message::EnhanceConnRuleTitle, window, cx);
    }
}
