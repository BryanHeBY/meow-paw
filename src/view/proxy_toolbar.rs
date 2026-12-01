//! On-demand top-level route tools. Group-local state still belongs to each row.
use super::*;

impl Paw {
    pub(super) fn clear_group_comparison_button(
        &self,
        group: &str,
        receipt: meow_paw::app::GroupProbeReceipt,
        cx: &mut Context<Self>,
    ) -> SemanticButton {
        let palette = self.content_palette();
        let label = localized_proxy_tool(self.locale, "Clear comparison results", "清除比较结果");
        semantic_secondary_button(
            palette,
            SharedString::from(format!("group-clear:{group}")),
            label,
        )
        .accessibility_label(format!("{label}: {group}"))
        .text_xs()
        .on_click(cx.listener(move |paw, _, _, cx| {
            cx.stop_propagation();
            if let Some(desktop) = &paw.desktop {
                desktop.edit_group_probe(receipt, meow_paw::app::GroupProbeAction::Clear);
            }
            cx.notify();
        }))
    }

    pub(super) fn open_proxy_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.proxy_search_open = true;
        self.proxy_group_scroll.set_offset(point(px(0.), px(0.)));
        self.search.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn close_proxy_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.proxy_search_open = false;
        self.proxy_search_focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn dismiss_proxy_search_shortcut(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        // The provider dialog, per-group editors and other pages retain their own
        // Escape behavior. Only an actual top-level search focus may close it.
        if self.page != Page::Proxies
            || !self.proxy_search_open
            || window.has_active_dialog(cx)
            || window.has_active_sheet(cx)
            || ![
                self.search.focus_handle(cx),
                self.proxy_search_focus.clone(),
                self.proxy_search_clear_focus.clone(),
            ]
            .iter()
            .any(|focus| focus.is_focused(window))
        {
            return false;
        }
        self.close_proxy_search(window, cx);
        true
    }

    pub(super) fn proxy_search_row(
        &self,
        count: usize,
        has_query: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let palette = self.content_palette();
        let close_label = self.locale.message(if has_query {
            Message::ProxySearchClear
        } else {
            Message::ProxySearchClose
        });
        div()
            .id("proxy-search-row")
            .role(Role::Group)
            .aria_label(self.locale.message(Message::ProxySearch))
            .rounded_md()
            .bg(rgb(palette.surface))
            .border_1()
            .border_color(rgb(palette.line))
            .p_2()
            .flex()
            .items_center()
            .gap_2()
            .child(line_icon("icons/search.svg", palette.muted, 15.))
            .child(div().flex_1().min_w_0().child(
                Input::new(&self.search).aria_label(self.locale.message(Message::ProxySearch)),
            ))
            .child(page_search::options_menu(self, Page::Proxies, cx))
            .child(chip(
                format!("{count} {}", self.locale.message(Message::Groups)),
                palette.accent,
                palette.accent_fill,
            ))
            .child(
                semantic_secondary_button(palette, "proxy-search-clear", close_label)
                    .track_focus(&self.proxy_search_clear_focus)
                    .flex_shrink_0()
                    .on_click(cx.listener(|paw, event, window, cx| {
                        if matches!(event, ClickEvent::Keyboard(_)) {
                            cx.stop_propagation();
                        }
                        paw.close_proxy_search(window, cx);
                    })),
            )
    }

    pub(super) fn proxy_toolbar_tools(
        &self,
        provider_count: Option<usize>,
        cx: &mut Context<Self>,
    ) -> Div {
        let palette = self.content_palette();
        let search_label = self.locale.message(Message::ProxySearch);
        let search_open = self.proxy_search_open || !self.search.read(cx).value().trim().is_empty();
        let search = proxy_tool_button(
            palette,
            "proxy-search-toggle".into(),
            search_label,
            "icons/search.svg",
            search_open,
        )
        .track_focus(&self.proxy_search_focus)
        .aria_expanded(search_open)
        .on_click(cx.listener(move |paw, event, window, cx| {
            if matches!(event, ClickEvent::Keyboard(_)) {
                cx.stop_propagation();
            }
            if search_open {
                paw.close_proxy_search(window, cx);
            } else {
                paw.open_proxy_search(window, cx);
            }
        }));
        let probe_hint = localized_proxy_tool(self.locale, "Latency test settings", "延迟测试设置");
        let probe = proxy_tool_button(
            palette,
            "proxy-probe-settings-toggle".into(),
            self.proxy_probe_caption(cx),
            "icons/settings.svg",
            self.proxy_probe_settings_open,
        )
        .aria_expanded(self.proxy_probe_settings_open)
        .on_click(cx.listener(|paw, event, _, cx| {
            if matches!(event, ClickEvent::Keyboard(_)) {
                cx.stop_propagation();
            }
            paw.proxy_probe_settings_open = !paw.proxy_probe_settings_open;
            if paw.proxy_probe_settings_open {
                paw.proxy_group_scroll.set_offset(point(px(0.), px(0.)));
            }
            cx.notify();
        }));
        let provider_hint = self.locale.message(Message::ManageProviders);
        let provider_label = provider_count.map_or_else(
            || provider_hint.to_owned(),
            |count| format!("{provider_hint} ({count})"),
        );
        let providers = proxy_tool_button(
            palette,
            "proxy-providers-toggle".into(),
            &provider_label,
            "icons/server.svg",
            false,
        )
        .track_focus(&self.proxy_providers_focus)
        .on_click(cx.listener(|paw, event, window, cx| {
            if matches!(event, ClickEvent::Keyboard(_)) {
                cx.stop_propagation();
            }
            paw.open_proxy_providers(window, cx);
        }));

        let columns_label = self.locale.message(Message::ProxyColumns);
        let auto_label = self.locale.message(Message::ProxyColumnsAuto);
        let current_columns = self.preferences.proxy_columns();
        let column_caption = match current_columns {
            Some(n) => format!("{n}"),
            None => auto_label.to_owned(),
        };
        let view = cx.weak_entity();
        let columns_button = {
            use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
            Button::new("proxy-columns-menu")
                .small()
                .accessibility_label(format!("{columns_label}: {column_caption}"))
                .label(column_caption)
                .dropdown_menu_with_anchor(Anchor::BottomRight, move |menu, _, _| {
                    let options: [Option<u8>; 6] =
                        [None, Some(1), Some(2), Some(3), Some(4), Some(5)];
                    options.into_iter().fold(menu, |menu, option| {
                        let view = view.clone();
                        let label = match option {
                            None => auto_label.to_owned(),
                            Some(n) => format!("{n} {columns_label}"),
                        };
                        menu.item(
                            PopupMenuItem::new(label)
                                .checked(current_columns == option)
                                .on_click(move |_, _, cx| {
                                    let _ = view.update(cx, |paw, cx| {
                                        let _ = paw.preferences.set_proxy_columns(option);
                                        cx.notify();
                                    });
                                }),
                        )
                    })
                })
        };

        div()
            .flex()
            .items_center()
            .gap_1()
            .child(proxy_tool_slot("search", "toolbar", search_label, search))
            .child(proxy_tool_slot("probe", "toolbar", probe_hint, probe))
            .child(proxy_tool_slot(
                "providers",
                "toolbar",
                provider_hint,
                providers,
            ))
            .child(div().flex_shrink_0().child(columns_button))
    }

    fn proxy_probe_caption(&self, cx: &App) -> &'static str {
        let ready = meow_paw::app::parse_probe_url(&self.probe_url.read(cx).value()).is_some();
        match (self.proxy_probe_settings_open, ready, self.locale) {
            (true, _, Locale::En) => "Hide latency test settings",
            (false, true, Locale::En) => "Latency test settings",
            (false, false, Locale::En) => "Set latency test URL",
            (true, _, Locale::ZhCn) => "收起延迟测试设置",
            (false, true, Locale::ZhCn) => "延迟测试设置",
            (false, false, Locale::ZhCn) => "设置延迟测试地址",
        }
    }

    fn open_proxy_providers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let palette = self.content_palette();
        self.proxy_providers_focus.focus(window, cx);
        let owner = cx.entity();
        let close_focus = cx.focus_handle();
        let content_close_focus = close_focus.clone();
        let panel = cx.new(|cx| {
            cx.observe(&owner, |_: &mut ProviderPanel, _, cx| cx.notify())
                .detach();
            ProviderPanel {
                owner: owner.clone(),
                close_focus: content_close_focus,
                bulk_focus: cx.focus_handle(),
                refresh_focus: HashMap::new(),
            }
        });
        let locale = self.locale;
        window.open_dialog(cx, move |dialog, _, _| {
            dialog::themed(
                dialog,
                locale.message(Message::Providers),
                px(640.),
                palette,
            )
            .close_button(false)
            .child(panel.clone())
            .footer(
                div().key_context(PROVIDER_PANEL_CONTEXT).child(
                    semantic_secondary_button(
                        palette,
                        "provider-panel-close",
                        locale.message(Message::CloseConnection),
                    )
                    .track_focus(&close_focus)
                    .on_click(|_, window, cx| window.close_dialog(cx)),
                ),
            )
        });
    }
}
