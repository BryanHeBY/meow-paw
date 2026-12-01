//! User-initiated, controller-confirmed route actions.
pub(super) const DEFAULT_PROBE_URL: &str = "https://www.gstatic.com/generate_204";

#[cfg(target_os = "macos")]
mod macos {
    use super::super::*;
    use home_dashboard::mode_receipt;
    use meow_paw::app::{ProxyProbeStatus, ProxyProbeTarget, parse_probe_url, unique_proxy};

    impl Paw {
        pub(in crate::view) fn macos_proxy_routes(&self, cx: &mut Context<Self>) -> Option<Div> {
            let (epoch, selector_revision, mode) = mode_receipt(&self.snapshot)?;
            let inventory = self.snapshot.inventory.as_deref()?;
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
            let mut cards = div().flex().flex_col().gap_2().mt_2();
            for (name, group) in groups {
                let group_key = (epoch, name.clone());
                let expanded = self.open_mac_route_group.as_ref() == Some(&group_key);
                let choose = match (locale, expanded) {
                    (Locale::ZhCn, false) => "节点与测速",
                    (Locale::ZhCn, true) => "收起",
                    (_, false) => "Routes & latency",
                    (_, true) => "Collapse",
                };
                let members = unique_route_members(group.all.as_deref().unwrap_or_default());
                let heading = semantic_secondary_button(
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
                    BLUE,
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
                        paw.open_mac_route_group = (paw.open_mac_route_group.as_ref()
                            != Some(&group_key))
                        .then(|| group_key.clone());
                        cx.notify();
                    }
                }));
                let current = group.now.as_deref().unwrap_or("—").to_owned();
                let mut section = div()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(LINE))
                    .bg(rgb(SURFACE))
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
                                            .child(chip(group.kind.clone(), BLUE, SOFT_BLUE))
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_xs()
                                                    .text_color(rgb(FAINT))
                                                    .child(current),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(chip(members.len().to_string(), BLUE, SOFT_BLUE))
                                    .child(heading),
                            ),
                    );
                if expanded {
                    let test_destination = match locale {
                        Locale::En => "Test sends one request via the route to this HTTPS URL",
                        Locale::ZhCn => "点击测速后，经该线路向这个 HTTPS 地址发出请求",
                    };
                    section = section
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(FAINT))
                                .child(test_destination),
                        )
                        .child(Input::new(&self.probe_url));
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
                        let mut events = div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(div().text_xs().text_color(rgb(FAINT)).child(status));
                        if let Some(target) = target {
                            let rendered_url = probe_input.clone();
                            let label = match locale {
                                Locale::ZhCn => "测速",
                                _ => "Test",
                            };
                            let test = semantic_secondary_button(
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
                                .border_color(rgb(if selected { BLUE } else { LINE }))
                                .bg(rgb(if selected { SOFT_BLUE } else { BG }))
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
