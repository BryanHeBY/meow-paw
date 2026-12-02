//! Visual Custom Proxies/Groups Editor (10B) and Multi-Hop Proxy Chain Builder (10C).
use super::*;
use gpui_kit::component::{
    input::{Textarea, TextareaState},
    switch::Switch,
};
use meow_paw::profile::enhance::{CustomGroup, CustomProxy, GroupKind, MAX_CHAIN_HOPS, ProxyChain};

#[derive(Clone, Copy, PartialEq, Eq)]
enum EditorTab {
    Proxies,
    Groups,
}

struct ProxiesGroupsPanel {
    owner: Entity<Paw>,
    tab: EditorTab,
    proxies: Vec<CustomProxy>,
    groups: Vec<CustomGroup>,
    proxy_name: Entity<InputState>,
    proxy_yaml: Entity<TextareaState>,
    group_name: Entity<InputState>,
    group_kind: GroupKind,
    group_members: Entity<InputState>,
    validation_error: Option<String>,
}

impl ProxiesGroupsPanel {
    fn add_proxy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.proxy_name.read(cx).value().trim().to_owned();
        let yaml = self.proxy_yaml.read(cx).value().trim().to_owned();
        if name.is_empty() || yaml.is_empty() {
            return;
        }
        self.proxies.retain(|p| p.name != name);
        self.proxies.push(CustomProxy {
            name,
            yaml,
            enabled: true,
        });
        self.proxy_name.update(cx, |input, cx| {
            input.set_value("", window, cx);
        });
        self.proxy_yaml.update(cx, |input, cx| {
            input.set_value("", window, cx);
        });
        cx.notify();
    }

    fn add_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.group_name.read(cx).value().trim().to_owned();
        let members: Vec<String> = self
            .group_members
            .read(cx)
            .value()
            .split(',')
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .map(str::to_owned)
            .collect();
        if name.is_empty() || members.is_empty() {
            return;
        }
        self.groups.retain(|g| g.name != name);
        self.groups.push(CustomGroup {
            name,
            kind: self.group_kind,
            proxies: members,
            url: None,
            interval: None,
            enabled: true,
        });
        self.group_name.update(cx, |input, cx| {
            input.set_value("", window, cx);
        });
        self.group_members.update(cx, |input, cx| {
            input.set_value("", window, cx);
        });
        cx.notify();
    }

    fn save(&mut self, reapply: bool, window: &mut Window, cx: &mut Context<Self>) {
        let mut config = self.owner.read(cx).preferences.enhance_config().clone();
        config.custom_proxies = self.proxies.clone();
        config.custom_groups = self.groups.clone();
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

impl Render for ProxiesGroupsPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paw = self.owner.read(cx);
        let palette = paw.content_palette();
        let locale = paw.locale;
        let has_running = paw.state().1.is_some();

        let tabs = div().flex().child(
            segmented_trough(palette)
                .child(
                    segmented_item(
                        palette,
                        "pg-tab-proxies",
                        format!(
                            "{} ({})",
                            locale.message(Message::EnhanceTabCustomProxies),
                            self.proxies.len()
                        ),
                        self.tab == EditorTab::Proxies,
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.tab = EditorTab::Proxies;
                        cx.notify();
                    })),
                )
                .child(
                    segmented_item(
                        palette,
                        "pg-tab-groups",
                        format!(
                            "{} ({})",
                            locale.message(Message::EnhanceTabCustomGroups),
                            self.groups.len()
                        ),
                        self.tab == EditorTab::Groups,
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.tab = EditorTab::Groups;
                        cx.notify();
                    })),
                ),
        );

        let body = match self.tab {
            EditorTab::Proxies => div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(typography::caption(
                            palette,
                            locale.message(Message::EnhanceProxyNamePlaceholder),
                        ))
                        .child(Input::new(&self.proxy_name)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(typography::caption(
                            palette,
                            locale.message(Message::EnhanceProxyYamlPlaceholder),
                        ))
                        .child(
                            Textarea::new(&self.proxy_yaml)
                                .h(px(110.))
                                .font_family(typography::mono_font(cx))
                                .text_xs(),
                        ),
                )
                .child(
                    div().flex().justify_end().child(
                        subscription_button(
                            "pg-add-proxy",
                            locale.message(Message::EnhanceAddProxy),
                            true,
                            cx,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.add_proxy(window, cx);
                        })),
                    ),
                )
                .child(
                    div()
                        .id("custom-proxies-list")
                        .max_h(window.viewport_size().height * 0.24)
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(self.proxies.iter().enumerate().map(|(index, item)| {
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
                                            Switch::new(("custom-proxy-enable", index))
                                                .checked(item.enabled)
                                                .on_change(cx.listener(
                                                    move |this, next: &bool, _, cx| {
                                                        if let Some(p) = this.proxies.get_mut(index)
                                                        {
                                                            p.enabled = *next;
                                                            cx.notify();
                                                        }
                                                    },
                                                )),
                                        )
                                        .child(
                                            div()
                                                .min_w_0()
                                                .truncate()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(item.name.clone()),
                                        ),
                                )
                                .child(
                                    ghost_icon_button(
                                        palette,
                                        ("custom-proxy-del", index),
                                        "icons/close.svg",
                                        match locale {
                                            Locale::En => "Delete",
                                            Locale::ZhCn => "删除",
                                        },
                                        false,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            if index < this.proxies.len() {
                                                this.proxies.remove(index);
                                                cx.notify();
                                            }
                                        },
                                    )),
                                )
                        })),
                )
                .into_any_element(),
            EditorTab::Groups => div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(typography::caption(
                            palette,
                            locale.message(Message::EnhanceGroupNamePlaceholder),
                        ))
                        .child(Input::new(&self.group_name)),
                )
                .child(segmented_trough(palette).flex_wrap().children(
                    GroupKind::ALL.into_iter().enumerate().map(|(idx, kind)| {
                        segmented_item(
                            palette,
                            ("pg-group-kind", idx),
                            kind.as_str(),
                            self.group_kind == kind,
                            false,
                        )
                        .px_2()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.group_kind = kind;
                            cx.notify();
                        }))
                    }),
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(typography::caption(
                            palette,
                            locale.message(Message::EnhanceGroupMembersPlaceholder),
                        ))
                        .child(Input::new(&self.group_members)),
                )
                .child(
                    div().flex().justify_end().child(
                        subscription_button(
                            "pg-add-group",
                            locale.message(Message::EnhanceAddGroup),
                            true,
                            cx,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.add_group(window, cx);
                        })),
                    ),
                )
                .child(
                    div()
                        .id("custom-groups-list")
                        .max_h(window.viewport_size().height * 0.24)
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(self.groups.iter().enumerate().map(|(index, group)| {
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
                                            Switch::new(("custom-group-enable", index))
                                                .checked(group.enabled)
                                                .on_change(cx.listener(
                                                    move |this, next: &bool, _, cx| {
                                                        if let Some(g) = this.groups.get_mut(index)
                                                        {
                                                            g.enabled = *next;
                                                            cx.notify();
                                                        }
                                                    },
                                                )),
                                        )
                                        .child(compact_chip(
                                            group.kind.as_str(),
                                            palette.accent,
                                            palette.accent_fill,
                                        ))
                                        .child(div().min_w_0().truncate().text_xs().child(
                                            format!(
                                                "{} ({})",
                                                group.name,
                                                group.proxies.join(", ")
                                            ),
                                        )),
                                )
                                .child(
                                    ghost_icon_button(
                                        palette,
                                        ("custom-group-del", index),
                                        "icons/close.svg",
                                        match locale {
                                            Locale::En => "Delete",
                                            Locale::ZhCn => "删除",
                                        },
                                        false,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            if index < this.groups.len() {
                                                this.groups.remove(index);
                                                cx.notify();
                                            }
                                        },
                                    )),
                                )
                        })),
                )
                .into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(tabs)
            .child(body)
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
                            "pg-save",
                            locale.message(Message::EnhanceSave),
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.save(false, window, cx);
                        })),
                    )
                    .when(has_running, |row| {
                        row.child(
                            subscription_button(
                                "pg-save-apply",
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

struct ProxyChainPanel {
    owner: Entity<Paw>,
    chain: ProxyChain,
    validation_error: Option<String>,
}

impl ProxyChainPanel {
    fn save(&mut self, reapply: bool, window: &mut Window, cx: &mut Context<Self>) {
        let mut config = self.owner.read(cx).preferences.enhance_config().clone();
        config.proxy_chain = self.chain.clone();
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

    fn undo_clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.chain = ProxyChain::default();
        let has_running = self.owner.read(cx).state().1.is_some();
        self.save(has_running, window, cx);
    }
}

impl Render for ProxyChainPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paw = self.owner.read(cx);
        let palette = paw.content_palette();
        let locale = paw.locale;
        let has_running = paw.state().1.is_some();

        let mut available_nodes: Vec<String> = Vec::new();
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if let Some(inv) = paw.snapshot.inventory.as_ref() {
            for node in &inv.nodes {
                // Only inline local profile proxies can have dialer-proxy wired during YAML enhancement.
                if node.origin != meow_paw::engine::controller::Origin::Local {
                    continue;
                }
                let kind = node.proxy.kind.to_ascii_lowercase();
                if !matches!(kind.as_str(), "direct" | "reject" | "rejectdrop" | "pass")
                    && !available_nodes.contains(&node.name)
                {
                    available_nodes.push(node.name.clone());
                }
            }
        }
        for custom in &paw.preferences.enhance_config().custom_proxies {
            if custom.enabled && !available_nodes.contains(&custom.name) {
                available_nodes.push(custom.name.clone());
            }
        }

        let hop_count = self.chain.hops.len();
        let hops_view =
            if self.chain.hops.is_empty() {
                div()
                    .p_3()
                    .rounded_md()
                    .bg(rgb(palette.canvas))
                    .text_xs()
                    .text_color(rgb(palette.muted))
                    .child(locale.message(Message::EnhanceProxyChainEmpty))
            } else {
                let hop_btn = |id: (&'static str, usize), text: &'static str, disabled: bool| {
                    SemanticButton::new(id)
                        .accessibility_label(text)
                        .disabled(disabled)
                        .size(px(22.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_sm()
                        .text_xs()
                        .text_color(rgb(if disabled {
                            palette.line
                        } else {
                            palette.accent
                        }))
                        .when(!disabled, |btn| {
                            btn.cursor_pointer()
                                .hover(move |s| s.bg(rgb(palette.surface)))
                        })
                        .child(text)
                };
                div().flex().flex_wrap().items_center().gap_2().children(
                    self.chain.hops.iter().enumerate().map(|(idx, hop)| {
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .border_1()
                            .border_color(rgb(palette.accent))
                            .bg(rgb(palette.accent_fill))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(palette.accent))
                                    .child(format!("{}. {hop}", idx + 1)),
                            )
                            .child(hop_btn(("chain-hop-left", idx), "←", idx == 0).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    if idx > 0 && idx < this.chain.hops.len() {
                                        this.chain.hops.swap(idx - 1, idx);
                                        cx.notify();
                                    }
                                }),
                            ))
                            .child(
                                hop_btn(("chain-hop-right", idx), "→", idx + 1 >= hop_count)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if idx + 1 < this.chain.hops.len() {
                                            this.chain.hops.swap(idx, idx + 1);
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(hop_btn(("chain-hop-rm", idx), "✕", false).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    if idx < this.chain.hops.len() {
                                        this.chain.hops.remove(idx);
                                        cx.notify();
                                    }
                                }),
                            ))
                    }),
                )
            };

        let picker = div()
            .id("chain-node-picker")
            .max_h(window.viewport_size().height * 0.25)
            .overflow_y_scroll()
            .flex()
            .flex_wrap()
            .gap_1()
            .children(
                available_nodes
                    .into_iter()
                    .take(80)
                    .enumerate()
                    .map(|(idx, name)| {
                        let already = self.chain.hops.contains(&name);
                        let full = self.chain.hops.len() >= MAX_CHAIN_HOPS;
                        let node_name = name.clone();
                        subscription_button(("chain-pick", idx), name, already, cx)
                            .px_2()
                            .py_1()
                            .disabled(already || full)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.chain.hops.contains(&node_name)
                                    && this.chain.hops.len() < MAX_CHAIN_HOPS
                                {
                                    this.chain.hops.push(node_name.clone());
                                    if this.chain.hops.len() >= 2 {
                                        this.chain.enabled = true;
                                    }
                                    cx.notify();
                                }
                            }))
                    }),
            );

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(palette.muted))
                    .child(locale.message(Message::EnhanceProxyChainHint)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child(locale.message(Message::EnhanceProxyChainEnable)),
                    )
                    .child(
                        Switch::new("proxy-chain-enable")
                            .checked(self.chain.enabled)
                            .on_change(cx.listener(|this, next: &bool, _, cx| {
                                this.chain.enabled = *next;
                                cx.notify();
                            })),
                    ),
            )
            .child(hops_view)
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(palette.muted))
                    .child(locale.message(Message::EnhanceProxyChainAvailable)),
            )
            .child(picker)
            .child(
                div()
                    .pt_3()
                    .border_t_1()
                    .border_color(rgb(palette.divider))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        danger_button(
                            palette,
                            "chain-undo-clear",
                            locale.message(Message::EnhanceProxyChainUndo),
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.undo_clear(window, cx);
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
                                    "chain-save",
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
                                        "chain-save-apply",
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
    pub(super) fn open_proxies_groups_editor_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let palette = self.content_palette();
        let locale = self.locale;
        let owner = cx.entity();
        let cfg = self.preferences.enhance_config().clone();
        let proxy_name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(locale.message(Message::EnhanceProxyNamePlaceholder))
        });
        let proxy_yaml = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(locale.message(Message::EnhanceProxyYamlPlaceholder))
        });
        let group_name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(locale.message(Message::EnhanceGroupNamePlaceholder))
        });
        let group_members = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(locale.message(Message::EnhanceGroupMembersPlaceholder))
        });
        let panel = cx.new(|_| ProxiesGroupsPanel {
            owner,
            tab: EditorTab::Proxies,
            proxies: cfg.custom_proxies,
            groups: cfg.custom_groups,
            proxy_name,
            proxy_yaml,
            group_name,
            group_kind: GroupKind::Select,
            group_members,
            validation_error: None,
        });
        let title = locale.message(Message::EnhanceProxiesGroupsEditor);
        window.open_dialog(cx, move |dialog, _, _| {
            dialog::themed(dialog, title, px(640.), palette).child(panel.clone())
        });
    }

    pub(super) fn open_proxy_chain_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let palette = self.content_palette();
        let locale = self.locale;
        let owner = cx.entity();
        let chain = self.preferences.enhance_config().proxy_chain.clone();
        let panel = cx.new(|_| ProxyChainPanel {
            owner,
            chain,
            validation_error: None,
        });
        let title = locale.message(Message::EnhanceProxyChain);
        window.open_dialog(cx, move |dialog, _, _| {
            dialog::themed(dialog, title, px(640.), palette).child(panel.clone())
        });
    }
}
