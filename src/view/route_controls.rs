//! User-initiated, controller-confirmed route actions.
pub(super) const DEFAULT_PROBE_URL: &str = "https://www.gstatic.com/generate_204";

#[cfg(target_os = "macos")]
pub(super) use macos::MacRouteFilter;

#[cfg(target_os = "macos")]
mod macos {
    use super::super::*;
    use crate::preferences::{GroupView, ProxyOrder};
    use home_dashboard::{ModeReceipt, mode_receipt};
    use meow_paw::app::{ProxyProbeStatus, ProxyProbeTarget, parse_probe_url, unique_proxy};

    #[derive(Clone, PartialEq, Eq)]
    struct GroupAuthority {
        profile: PathBuf,
        group: String,
        receipt: ModeReceipt,
    }

    impl GroupAuthority {
        fn is_current(&self, paw: &Paw) -> bool {
            !paw.quit_pending()
                && paw.desktop.as_ref().is_some_and(|desktop| {
                    let live = desktop.snapshot();
                    mode_receipt(&live) == Some(self.receipt)
                        && live.profile.as_ref() == Some(&self.profile)
                        && live.inventory.as_deref().is_some_and(|inventory| {
                            mode_groups(inventory, live.mode)
                                .into_iter()
                                .any(|(name, group)| name == &self.group && !group.hidden)
                        })
                })
        }

        fn update(&self, paw: &mut Paw, f: impl FnOnce(&mut GroupView)) -> bool {
            if !self.is_current(paw) {
                return false;
            }
            let result = paw
                .preferences
                .update_proxy_group_view(&self.profile, &self.group, f);
            let applied = result.is_ok();
            paw.error = result.err().map(|error| error.to_string());
            applied
        }
    }

    pub(in crate::view) struct MacRouteFilter {
        authority: GroupAuthority,
        input: Entity<InputState>,
        _changes: Subscription,
    }

    fn order_label(locale: Locale, order: ProxyOrder) -> &'static str {
        match (locale, order) {
            (Locale::En, ProxyOrder::Configured) => "Order: configured",
            (Locale::En, ProxyOrder::Name) => "Order: name",
            (Locale::En, ProxyOrder::Delay) => "Order: latency",
            (Locale::ZhCn, ProxyOrder::Configured) => "排序：配置顺序",
            (Locale::ZhCn, ProxyOrder::Name) => "排序：名称",
            (Locale::ZhCn, ProxyOrder::Delay) => "排序：延迟",
        }
    }

    fn view_tools(
        paw: &Paw,
        authority: &GroupAuthority,
        view: &GroupView,
        page: Page,
        cx: &mut Context<Paw>,
    ) -> Div {
        let palette = paw.content_palette();
        let name = &authority.group;
        let sort_key = authority.clone();
        let order = view.order;
        let order_button = semantic_secondary_button(
            palette,
            SharedString::from(format!("mac-route-order:{name}")),
            order_label(paw.locale, order),
        )
        .on_click(cx.listener(move |paw, _, _, cx| {
            if paw.page == page {
                sort_key.update(paw, |view| {
                    view.order = match view.order {
                        ProxyOrder::Configured => ProxyOrder::Name,
                        ProxyOrder::Name => ProxyOrder::Delay,
                        ProxyOrder::Delay => ProxyOrder::Configured,
                    };
                });
                cx.notify();
            }
        }));
        let edit_key = authority.clone();
        let label = paw.locale.message(Message::Filter);
        let saved = view.filter.clone();
        let visible_filter = if saved.is_empty() {
            label.to_owned()
        } else {
            format!("{label}: {saved}")
        };
        let filter_button = semantic_secondary_button(
            palette,
            SharedString::from(format!("mac-route-filter:{name}")),
            SharedString::from(visible_filter),
        )
        .on_click(cx.listener(move |paw, _, window, cx| {
            if paw.page == page && edit_key.is_current(paw) {
                let input = cx.new(|cx| {
                    InputState::new(window, cx)
                        .placeholder(label)
                        .default_value(saved.clone())
                });
                input.focus_handle(cx).focus(window, cx);
                paw.mac_route_filter = Some(MacRouteFilter {
                    authority: edit_key.clone(),
                    _changes: subscribe_search(&input, cx),
                    input,
                });
                cx.notify();
            }
        }));
        let tools = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(order_button)
            .child(filter_button);
        let Some(edit) = paw
            .mac_route_filter
            .as_ref()
            .filter(|edit| edit.authority == *authority)
        else {
            return tools;
        };
        let apply_key = authority.clone();
        let apply = match paw.locale {
            Locale::En => "Apply filter",
            Locale::ZhCn => "应用筛选",
        };
        let cancel = match paw.locale {
            Locale::En => "Cancel",
            Locale::ZhCn => "取消",
        };
        let cancel_key = authority.clone();
        tools
            .child(Input::new(&edit.input).cleanable(true))
            .child(
                semantic_secondary_button(
                    palette,
                    SharedString::from(format!("mac-route-filter-save:{name}")),
                    apply,
                )
                .on_click(cx.listener(move |paw, _, _, cx| {
                    if paw.page == page
                        && let Some(edit) = paw
                            .mac_route_filter
                            .as_ref()
                            .filter(|edit| edit.authority == apply_key)
                    {
                        let value = edit.input.read(cx).value().trim().to_owned();
                        if apply_key.update(paw, move |view| view.filter = value) {
                            paw.mac_route_filter = None;
                        }
                        cx.notify();
                    }
                })),
            )
            .child(
                semantic_secondary_button(
                    palette,
                    SharedString::from(format!("mac-route-filter-cancel:{name}")),
                    cancel,
                )
                .on_click(cx.listener(move |paw, _, _, cx| {
                    if paw.page == page
                        && paw
                            .mac_route_filter
                            .as_ref()
                            .is_some_and(|edit| edit.authority == cancel_key)
                    {
                        paw.mac_route_filter = None;
                        cx.notify();
                    }
                })),
            )
    }

    impl Paw {
        pub(in crate::view) fn macos_proxy_routes(&self, cx: &mut Context<Self>) -> Option<Div> {
            let palette = self.content_palette();
            let (epoch, selector_revision, mode) = mode_receipt(&self.snapshot)?;
            let inventory = self.snapshot.inventory.as_deref()?;
            let profile = self.snapshot.profile.as_ref()?;
            let preferences = self.preferences.proxy_group_views(profile);
            let groups: Vec<_> = mode_groups(inventory, Some(mode))
                .into_iter()
                .filter(|(_, group)| !group.hidden)
                .collect();
            if groups.is_empty() {
                return None;
            }
            let action_page = self.page;
            let locale = self.locale;
            let probe_input = self.probe_url.read(cx).value();
            let probe_url = parse_probe_url(&probe_input);
            let probe_busy = self.snapshot.probe_busy
                || self
                    .snapshot
                    .group_probe
                    .as_ref()
                    .is_some_and(|group| group.active);
            let any_expanded = groups
                .iter()
                .any(|(name, _)| preferences.get(*name).is_some_and(|pref| pref.expanded));
            let mut cards = div().flex().flex_col().gap_2().mt_2();
            if any_expanded {
                let test_destination = match locale {
                    Locale::En => "Test sends one request via the route to this HTTPS URL",
                    Locale::ZhCn => "点击测速后，经该线路向这个 HTTPS 地址发出请求",
                };
                cards = cards.child(
                    div()
                        .rounded_lg()
                        .border_1()
                        .border_color(rgb(palette.line))
                        .bg(rgb(palette.surface))
                        .py_2()
                        .px_3()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(palette.muted))
                                .child(test_destination),
                        )
                        .child(Input::new(&self.probe_url)),
                );
            }
            for (name, group) in groups {
                let authority = GroupAuthority {
                    profile: profile.clone(),
                    group: name.clone(),
                    receipt: (epoch, selector_revision, mode),
                };
                let preference = preferences.get(name).cloned().unwrap_or_default();
                let expanded = preference.expanded;
                let expansion_key = authority.clone();
                let choose = match (locale, expanded) {
                    (Locale::ZhCn, false) => "节点与测速",
                    (Locale::ZhCn, true) => "收起",
                    (_, false) => "Routes & latency",
                    (_, true) => "Collapse",
                };
                let mut members = unique_route_members(group.all.as_deref().unwrap_or_default());
                let total = members.len();
                let heading = semantic_secondary_button(
                    palette,
                    SharedString::from(format!("mac-route-group:{name}")),
                    choose,
                )
                .accessibility_label(format!("{choose} · {name}"))
                .child(line_icon(
                    if expanded {
                        "icons/chevron-down.svg"
                    } else {
                        "icons/chevron-right.svg"
                    },
                    palette.accent,
                    12.,
                ))
                .aria_toggled(if expanded {
                    gpui_kit::accesskit::Toggled::True
                } else {
                    gpui_kit::accesskit::Toggled::False
                })
                .on_click(cx.listener(move |paw, _, _, cx| {
                    cx.stop_propagation();
                    if paw.page == action_page {
                        if expansion_key.update(paw, |view| view.expanded = !view.expanded)
                            && expanded
                            && paw
                                .mac_route_filter
                                .as_ref()
                                .is_some_and(|edit| edit.authority == expansion_key)
                        {
                            paw.mac_route_filter = None;
                        }
                        cx.notify();
                    }
                }));
                let current = group.now.as_deref().unwrap_or("—").to_owned();
                let mut section = div()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(palette.line))
                    .bg(rgb(palette.surface))
                    .py_2()
                    .px_3()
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
                                    .min_w_0()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::BOLD)
                                            .truncate()
                                            .child(name.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(chip(
                                                group.kind.clone(),
                                                palette.accent,
                                                palette.accent_fill,
                                            ))
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_xs()
                                                    .text_color(rgb(palette.muted))
                                                    .child(current),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(chip(
                                        total.to_string(),
                                        palette.accent,
                                        palette.accent_fill,
                                    ))
                                    .child(heading),
                            ),
                    );
                if expanded {
                    section =
                        section.child(view_tools(self, &authority, &preference, action_page, cx));
                    let measured = |name: &str| {
                        let origin = unique_proxy(inventory, name)?;
                        let target = ProxyProbeTarget {
                            name: name.into(),
                            origin,
                        };
                        match self.snapshot.probes.status(probe_url.as_ref()?, &target)? {
                            ProxyProbeStatus::Measured(ms) => Some(ms),
                            _ => None,
                        }
                    };
                    preference.arrange_members(&mut members, measured);
                    if members.is_empty() && total > 0 {
                        section =
                            section.child(div().text_sm().text_color(rgb(palette.muted)).child(
                                match locale {
                                    Locale::En => "No nodes match this filter.",
                                    Locale::ZhCn => "没有符合筛选条件的节点。",
                                },
                            ));
                    }
                    let can_select = group.kind.eq_ignore_ascii_case("selector")
                        && !self.quit_pending()
                        && self.desktop.is_some();
                    let mut grid = div().flex().flex_wrap().gap_2();
                    for (index, member) in members {
                        let selected = group.now.as_deref() == Some(member);
                        let candidate = member.to_owned();
                        let group_name = name.clone();
                        let id = format!("mac-route:{name}:{index}");
                        let route_label = if selected {
                            format!("{} · {}", member, locale.message(Message::ActiveTab))
                        } else {
                            candidate.clone()
                        };
                        let choose = semantic_secondary_button(
                            palette,
                            SharedString::from(id.clone()),
                            SharedString::from(route_label),
                        )
                        .max_w_full()
                        .disabled(!can_select || selected)
                        .aria_toggled(if selected {
                            gpui_kit::accesskit::Toggled::True
                        } else {
                            gpui_kit::accesskit::Toggled::False
                        })
                        .on_click(cx.listener(move |paw, _, _, cx| {
                            cx.stop_propagation();
                            if paw.page == action_page
                                && !paw.quit_pending()
                                && let Some(desktop) = &paw.desktop
                                && mode_receipt(&desktop.snapshot())
                                    == Some((epoch, selector_revision, mode))
                            {
                                paw.error = desktop
                                    .select(
                                        epoch,
                                        selector_revision,
                                        mode,
                                        group_name.clone(),
                                        candidate.clone(),
                                    )
                                    .err()
                                    .map(|e| e.to_string());
                                cx.notify();
                            }
                        }));
                        let target =
                            unique_proxy(inventory, member).map(|origin| ProxyProbeTarget {
                                name: member.to_owned(),
                                origin,
                            });
                        let result = target
                            .as_ref()
                            .zip(probe_url.as_ref())
                            .and_then(|(target, url)| self.snapshot.probes.status(url, target));
                        let status = match (result, locale) {
                            (Some(ProxyProbeStatus::Measured(ms)), _) => format!("{ms} ms"),
                            (Some(ProxyProbeStatus::Running), Locale::ZhCn) => "测速中…".into(),
                            (Some(ProxyProbeStatus::Running), _) => "Testing…".into(),
                            (Some(ProxyProbeStatus::Unavailable), Locale::ZhCn) => {
                                "超时或不可用".into()
                            }
                            (Some(ProxyProbeStatus::Unavailable), _) => {
                                "Timed out or unavailable".into()
                            }
                            (None, Locale::ZhCn) if target.is_none() => "不支持单节点测速".into(),
                            (None, _) if target.is_none() => "Individual test unavailable".into(),
                            (None, Locale::ZhCn) => "未测速".into(),
                            (None, _) => "Not tested".into(),
                        };
                        let mut events =
                            div().flex().flex_wrap().items_center().gap_2().child(
                                div().text_xs().text_color(rgb(palette.muted)).child(status),
                            );
                        if let Some(target) = target {
                            let rendered_url = probe_input.clone();
                            let label = match locale {
                                Locale::ZhCn => "测速",
                                _ => "Test",
                            };
                            let test = semantic_secondary_button(
                                palette,
                                SharedString::from(format!("{id}:test")),
                                label,
                            )
                            .disabled(
                                probe_busy
                                    || self.quit_pending()
                                    || self.desktop.is_none()
                                    || probe_url.is_none(),
                            )
                            .on_click(cx.listener(
                                move |paw, _, _, cx| {
                                    cx.stop_propagation();
                                    if paw.page == action_page
                                        && !paw.quit_pending()
                                        && paw.probe_url.read(cx).value() == rendered_url
                                        && let Some(desktop) = &paw.desktop
                                        && mode_receipt(&desktop.snapshot())
                                            == Some((epoch, selector_revision, mode))
                                    {
                                        paw.error = desktop
                                            .probe_proxy(epoch, target.clone(), &rendered_url)
                                            .err()
                                            .map(|e| e.to_string());
                                        cx.notify();
                                    }
                                },
                            ));
                            events = events.child(test);
                        }
                        grid = grid.child(
                            div()
                                .w(px(190.))
                                .max_w_full()
                                .rounded_md()
                                .border_1()
                                .border_color(rgb(if selected {
                                    palette.accent
                                } else {
                                    palette.line
                                }))
                                .bg(rgb(if selected {
                                    palette.accent_fill
                                } else {
                                    palette.canvas
                                }))
                                .flex()
                                .flex_col()
                                .gap_1()
                                .p_2()
                                .child(choose)
                                .child(events),
                        );
                    }
                    section = section.child(grid);
                }
                cards = cards.child(section);
            }
            Some(cards)
        }
    }
}
