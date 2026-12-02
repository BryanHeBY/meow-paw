//! Home's route previews and current route actions.
use super::*;
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
use home_dashboard::ModeReceipt;
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
use home_dashboard::{Mode, mode_receipt};
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
use meow_paw::app::Snapshot;
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
use meow_paw::engine::controller::Inventory;

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Selection {
    pub group: String,
    pub member: String,
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
impl Selection {
    pub(super) fn new(group: &str, member: &str) -> Self {
        Self {
            group: group.into(),
            member: member.into(),
        }
    }

    pub(super) fn text(&self) -> String {
        format!("{} → {}", self.group, self.member)
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[derive(Clone)]
struct HomeAuthority {
    mode: ModeReceipt,
    profile: PathBuf,
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[derive(Clone)]
pub(super) struct LocateRoute {
    pub selection: Selection,
    home: Option<HomeAuthority>,
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
impl LocateRoute {
    pub(super) fn from_proxies(group: &str, member: &str) -> Self {
        Self {
            selection: Selection::new(group, member),
            home: None,
        }
    }

    fn from_home(snapshot: &Snapshot, selection: Selection) -> Option<Self> {
        let target = Self {
            selection,
            home: Some(HomeAuthority {
                mode: mode_receipt(snapshot)?,
                profile: snapshot.profile.clone()?,
            }),
        };
        target.matches_home(snapshot).then_some(target)
    }

    fn matches_home(&self, snapshot: &Snapshot) -> bool {
        let Some(authority) = &self.home else {
            return false;
        };
        if mode_receipt(snapshot) != Some(authority.mode)
            || snapshot.profile.as_ref() != Some(&authority.profile)
            || authority.mode.2 == Mode::Direct
        {
            return false;
        }
        let Some(inventory) = snapshot.inventory.as_deref() else {
            return false;
        };
        mode_groups(inventory, snapshot.mode)
            .into_iter()
            .any(|(name, group)| {
                !group.hidden
                    && name == &self.selection.group
                    && (authority.mode.2 != Mode::Global || name == "GLOBAL")
                    && group.now.as_deref() == Some(self.selection.member.as_str())
                    && group
                        .all
                        .as_ref()
                        .is_some_and(|items| items.contains(&self.selection.member))
            })
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
impl Paw {
    fn route_visible(&self, selection: &Selection, cx: &Context<Self>) -> bool {
        let query = self.search_pattern(Page::Proxies, &self.search.read(cx).value());
        let local_query = self.effective_group_filter(&selection.group, cx);
        route_matches_filters(selection, &query, &local_query)
    }

    fn is_home_route_current(&self, target: &LocateRoute, cx: &Context<Self>) -> bool {
        !self.quit_pending()
            && target.matches_home(&self.snapshot)
            && self.route_visible(&target.selection, cx)
            && self
                .desktop
                .as_ref()
                .is_some_and(|desktop| target.matches_home(&desktop.snapshot()))
    }

    pub(super) fn take_route_locator(&mut self, cx: &Context<Self>) -> Option<LocateRoute> {
        let target = self.locate_route.take()?;
        if target.home.is_some() {
            // A worker update between click and scroll must not open or claim
            // to locate an old selection. Re-use the live card anchor below.
            if !self.is_home_route_current(&target, cx) {
                return None;
            }
            self.expanded_groups.insert(target.selection.group.clone());
        }
        Some(target)
    }

    fn home_route_preview(&self, row: Selection, cx: &mut Context<Self>) -> AnyElement {
        let palette = self.content_palette();
        let Some(target) = LocateRoute::from_home(&self.snapshot, row.clone()).filter(|_| {
            self.desktop.is_some() && !self.quit_pending() && self.route_visible(&row, cx)
        }) else {
            return route_text(row.text()).into_any_element();
        };
        let label = self.locale.message(Message::OverviewLocateRoute);
        SemanticButton::new(SharedString::from(format!(
            "home-route-locate:{}",
            row.group
        )))
        .accessibility_label(format!("{label}: {}", row.text()))
        .min_w_0()
        .max_w_full()
        .min_h(px(22.))
        .flex()
        .items_center()
        .justify_start()
        .gap_1()
        .rounded_sm()
        .text_color(rgb(palette.accent))
        .cursor_pointer()
        .hover(move |style| style.bg(rgb(palette.accent_fill)))
        .focus_visible(move |style| style.border_1().border_color(rgb(palette.focus)))
        .child(route_text(row.text()))
        .child(
            div()
                .flex_shrink_0()
                .child(line_icon("icons/target.svg", palette.accent, 12.)),
        )
        .on_click(cx.listener(move |paw, event, _, cx| {
            if matches!(event, ClickEvent::Keyboard(_)) {
                cx.stop_propagation();
            }
            if paw.page == Page::Overview && paw.is_home_route_current(&target, cx) {
                paw.navigate_to(Page::Proxies);
                paw.locate_route = Some(target.clone());
                cx.notify();
            }
        }))
        .into_any_element()
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn route_matches_filters(
    selection: &Selection,
    query: &page_search::Pattern,
    group_filter: &str,
) -> bool {
    (query.matches(&selection.group) || query.matches(&selection.member))
        && route_matches(&selection.member, group_filter)
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn route_text(label: String) -> Div {
    div()
        .min_w_0()
        .overflow_hidden()
        .truncate()
        .child(label.clone().test_text(label))
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn home_sort_message(sort: crate::preferences::HomeRouteSort) -> Message {
    use crate::preferences::HomeRouteSort;
    match sort {
        HomeRouteSort::Configured => Message::HomeRouteSortDefault,
        HomeRouteSort::Delay => Message::HomeRouteSortDelay,
        HomeRouteSort::Name => Message::HomeRouteSortName,
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn resolve_leaf_node<'a>(
    inventory: &'a Inventory,
    mut name: &'a str,
) -> (&'a str, Option<&'a meow_paw::engine::controller::Proxy>) {
    for _ in 0..8 {
        let Some(group) = inventory.groups.get(name) else {
            break;
        };
        let Some(next) = group.now.as_deref() else {
            return (name, Some(group));
        };
        if next == name {
            return (name, Some(group));
        }
        name = next;
    }
    let node = inventory
        .nodes
        .iter()
        .find(|n| n.name == name)
        .map(|n| &n.proxy)
        .or_else(|| inventory.groups.get(name));
    (name, node)
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn active_probe_url(paw: &Paw, cx: &App) -> Option<url::Url> {
    meow_paw::app::parse_probe_url(&paw.probe_url.read(cx).value())
        .or_else(|| {
            paw.preferences
                .default_probe_url()
                .and_then(meow_paw::app::parse_probe_url)
        })
        .or_else(|| meow_paw::app::parse_probe_url(route_controls::DEFAULT_PROBE_URL))
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn member_delay_ms(
    snapshot: &meow_paw::app::Snapshot,
    inventory: &Inventory,
    probe_url: Option<&url::Url>,
    name: &str,
) -> Option<u32> {
    if let Some(url) = probe_url
        && let Some(origin) = meow_paw::app::unique_proxy(inventory, name)
    {
        let target = meow_paw::app::ProxyProbeTarget {
            origin,
            name: name.to_owned(),
        };
        if let Some(status) = snapshot.probes.status(url, &target) {
            return match status {
                meow_paw::app::ProxyProbeStatus::Measured(ms) => Some(ms),
                _ => None,
            };
        }
    }
    let (_, proxy) = resolve_leaf_node(inventory, name);
    proxy.and_then(|p| p.latest_delay_ms().map(u32::from))
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn home_delay_badge(
    snapshot: &meow_paw::app::Snapshot,
    inventory: &Inventory,
    probe_url: Option<&url::Url>,
    leaf_name: &str,
    locale: Locale,
    palette: Palette,
) -> Option<Div> {
    use meow_paw::app::ProxyProbeStatus;
    let status = probe_url.and_then(|url| {
        let origin = meow_paw::app::unique_proxy(inventory, leaf_name)?;
        let target = meow_paw::app::ProxyProbeTarget {
            origin,
            name: leaf_name.to_owned(),
        };
        snapshot.probes.status(url, &target)
    });
    match status {
        Some(ProxyProbeStatus::Running) => Some(compact_chip(
            locale.message(Message::OverviewProxyChecking),
            palette.accent,
            palette.accent_fill,
        )),
        Some(ProxyProbeStatus::Measured(ms)) => {
            let color = proxy_feedback_color(palette, Some(ms));
            Some(
                compact_chip(format!("{ms} ms"), color, palette.canvas)
                    .font_features(typography::tabular_nums()),
            )
        }
        Some(ProxyProbeStatus::Unavailable) => Some(compact_chip(
            locale.message(Message::Unavailable),
            palette.error,
            palette.error_fill,
        )),
        None => {
            let (_, proxy) = resolve_leaf_node(inventory, leaf_name);
            let ms = proxy.and_then(|p| p.latest_delay_ms().map(u32::from))?;
            let color = proxy_feedback_color(palette, Some(ms));
            Some(
                compact_chip(format!("{ms} ms"), color, palette.canvas)
                    .font_features(typography::tabular_nums()),
            )
        }
    }
}

impl Paw {
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn home_active_group<'a>(
        &'a self,
        mode: Mode,
        inventory: &'a Inventory,
    ) -> Option<(&'a String, &'a meow_paw::engine::controller::Proxy)> {
        let groups: Vec<_> = mode_groups(inventory, Some(mode))
            .into_iter()
            .filter(|(name, group)| {
                !group.hidden
                    && !name.trim().is_empty()
                    && (mode != Mode::Global || name.as_str() == "GLOBAL")
            })
            .collect();
        if let Some(selected) = self.home_selected_group.as_deref()
            && let Some(found) = groups.iter().find(|(name, _)| name.as_str() == selected)
        {
            return Some(*found);
        }
        if mode == Mode::Rule
            && let Some(rules) = self.snapshot.rules.as_deref()
            && let Some(match_target) = rules
                .iter()
                .rev()
                .find(|r| {
                    r.kind.eq_ignore_ascii_case("match") || r.kind.eq_ignore_ascii_case("final")
                })
                .map(|r| r.proxy.as_str())
            && let Some(found) = groups
                .iter()
                .find(|(name, _)| name.as_str() == match_target)
        {
            return Some(*found);
        }
        if let Some(selector) = groups
            .iter()
            .find(|(_, group)| group.kind.eq_ignore_ascii_case("selector"))
        {
            return Some(*selector);
        }
        groups.into_iter().next()
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn probe_home_active_route(
        &mut self,
        leaf_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(desktop) = &self.desktop else {
            return;
        };
        let Some(inventory) = self.snapshot.inventory.as_deref() else {
            return;
        };
        let Some(origin) = meow_paw::app::unique_proxy(inventory, &leaf_name) else {
            notice::report(
                "home-route-probe",
                self.locale,
                Err(Message::HomeRouteProbeFailed),
                window,
                cx,
            );
            return;
        };
        let url = active_probe_url(self, cx);
        let Some(url) = url else {
            notice::report(
                "home-route-probe",
                self.locale,
                Err(Message::HomeRouteProbeFailed),
                window,
                cx,
            );
            return;
        };
        let target = meow_paw::app::ProxyProbeTarget {
            origin,
            name: leaf_name,
        };
        if desktop
            .probe_proxy(self.snapshot.probe_epoch, target, url.as_str())
            .is_err()
        {
            notice::report(
                "home-route-probe",
                self.locale,
                Err(Message::HomeRouteProbeFailed),
                window,
                cx,
            );
        }
        cx.notify();
    }

    pub(super) fn overview_route(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let palette = self.content_palette();
        let sort = self.preferences.home_route_sort();
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        let receipt = mode_receipt(&self.snapshot);
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        let (detail, preview, controls, probe_leaf) = {
            let (detail, selections, excess) = if receipt.is_some() {
                overview_route_summary(self.snapshot.mode, self.snapshot.inventory.as_deref())
            } else {
                (Message::OverviewRouteUnavailable, Vec::new(), 0)
            };
            let mut preview = div().min_w_0();
            if selections.is_empty() {
                preview = preview.child("—");
            } else {
                for selection in selections {
                    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
                    let row = self.home_route_preview(selection, cx);
                    preview = preview.child(row);
                }
                if excess > 0 {
                    preview = preview.child(self.locale.overview_route_excess(excess));
                }
            }

            let probe_url = active_probe_url(self, cx);
            let mut controls: Option<Div> = None;
            let mut probe_leaf: Option<String> = None;
            if let Some((epoch, selector_revision, mode)) = receipt
                && mode != Mode::Direct
                && let Some(inventory) = self.snapshot.inventory.as_deref()
                && let Some((active_group_name, active_group)) =
                    self.home_active_group(mode, inventory)
            {
                let current_member = active_group.now.as_deref().unwrap_or("—");
                let (leaf_name, leaf_proxy) = resolve_leaf_node(inventory, current_member);
                if meow_paw::app::unique_proxy(inventory, leaf_name).is_some() {
                    probe_leaf = Some(leaf_name.to_owned());
                }
                let mut badges = div().flex().flex_wrap().items_center().gap_1();
                if let Some(proxy) = leaf_proxy {
                    if !proxy.kind.is_empty() {
                        badges = badges.child(compact_chip(
                            proxy.kind.clone(),
                            palette.muted,
                            palette.canvas,
                        ));
                    }
                    if proxy.udp == Some(true) {
                        badges =
                            badges.child(compact_chip("UDP", palette.accent, palette.accent_fill));
                    }
                }
                if let Some(delay) = home_delay_badge(
                    &self.snapshot,
                    inventory,
                    probe_url.as_ref(),
                    leaf_name,
                    self.locale,
                    palette,
                ) {
                    badges = badges.child(delay);
                }

                let interactive = self.desktop.is_some() && !self.quit_pending();
                if interactive {
                    use gpui_kit::component::Sizable;
                    use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
                    let visible_groups: Vec<(String, String)> = mode_groups(inventory, Some(mode))
                        .into_iter()
                        .filter(|(name, group)| {
                            !group.hidden
                                && !name.trim().is_empty()
                                && (mode != Mode::Global || name.as_str() == "GLOBAL")
                        })
                        .map(|(name, group)| {
                            (
                                name.clone(),
                                group.now.clone().unwrap_or_else(|| "—".into()),
                            )
                        })
                        .collect();
                    let active_group_owned = active_group_name.clone();
                    let view = cx.weak_entity();
                    let group_btn = Button::new("home-route-group-select")
                        .small()
                        .accessibility_label(self.locale.message(Message::HomeSelectGroup))
                        .min_w_0()
                        .w_full()
                        .justify_between()
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .truncate()
                                .text_left()
                                .child(active_group_owned.clone()),
                        )
                        .child(line_icon("icons/chevron-down.svg", palette.muted, 14.))
                        .disabled(visible_groups.len() <= 1)
                        .dropdown_menu_with_anchor(Anchor::BottomLeft, move |menu, _, _| {
                            let menu = menu.max_h(px(280.)).max_w(px(320.)).scrollable(true);
                            visible_groups.iter().fold(menu, |menu, (group, now)| {
                                let view = view.clone();
                                let group_name = group.clone();
                                let checked = group == &active_group_owned;
                                menu.item(
                                    PopupMenuItem::new(format!("{group} → {now}"))
                                        .checked(checked)
                                        .on_click(move |_, _, cx| {
                                            let _ = view.update(cx, |paw, cx| {
                                                paw.home_selected_group = Some(group_name.clone());
                                                let _ = paw
                                                    .preferences
                                                    .set_home_selected_group(Some(&group_name));
                                                cx.notify();
                                            });
                                        }),
                                )
                            })
                        });

                    let selectable = active_group.kind.eq_ignore_ascii_case("selector");
                    let mut members: Vec<(usize, String, Option<u32>)> = active_group
                        .all
                        .as_deref()
                        .unwrap_or(&[])
                        .iter()
                        .enumerate()
                        .map(|(idx, member)| {
                            let ms = member_delay_ms(
                                &self.snapshot,
                                inventory,
                                probe_url.as_ref(),
                                member,
                            );
                            (idx, member.clone(), ms)
                        })
                        .collect();
                    match sort {
                        crate::preferences::HomeRouteSort::Configured => {}
                        crate::preferences::HomeRouteSort::Delay => {
                            members.sort_by_key(|(idx, _, ms)| (ms.is_none(), *ms, *idx));
                        }
                        crate::preferences::HomeRouteSort::Name => {
                            members.sort_by(|a, b| {
                                a.1.to_lowercase()
                                    .cmp(&b.1.to_lowercase())
                                    .then_with(|| a.0.cmp(&b.0))
                            });
                        }
                    }
                    let current_member_owned = current_member.to_owned();
                    let target_group = active_group_name.clone();
                    let view = cx.weak_entity();
                    let node_btn = Button::new("home-route-node-select")
                        .small()
                        .accessibility_label(self.locale.message(Message::HomeSelectNode))
                        .min_w_0()
                        .w_full()
                        .justify_between()
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .truncate()
                                .text_left()
                                .child(current_member_owned.clone()),
                        )
                        .child(line_icon("icons/chevron-down.svg", palette.muted, 14.))
                        .disabled(!selectable || members.is_empty())
                        .dropdown_menu_with_anchor(Anchor::BottomLeft, move |menu, _, _| {
                            let menu = menu.max_h(px(280.)).max_w(px(320.)).scrollable(true);
                            members.iter().fold(menu, |menu, (_, member, ms)| {
                                let view = view.clone();
                                let group = target_group.clone();
                                let next_member = member.clone();
                                let checked = member == &current_member_owned;
                                let item_label = match ms {
                                    Some(ms) => format!("{member} ({ms} ms)"),
                                    None => member.clone(),
                                };
                                menu.item(PopupMenuItem::new(item_label).checked(checked).on_click(
                                    move |_, window, cx| {
                                        let _ = view.update(cx, |paw, cx| {
                                            let failed = paw.quit_pending()
                                                || paw.desktop.as_ref().is_none_or(|desktop| {
                                                    mode_receipt(&desktop.snapshot())
                                                        != Some((epoch, selector_revision, mode))
                                                        || desktop
                                                            .select(
                                                                epoch,
                                                                selector_revision,
                                                                mode,
                                                                group.clone(),
                                                                next_member.clone(),
                                                            )
                                                            .is_err()
                                                });
                                            if failed {
                                                notice::report(
                                                    "home-route-select",
                                                    paw.locale,
                                                    Err(Message::HomeRouteSwitchFailed),
                                                    window,
                                                    cx,
                                                );
                                            }
                                            cx.notify();
                                        });
                                    },
                                ))
                            })
                        });

                    let unpin_btn = active_group
                        .fixed
                        .as_deref()
                        .filter(|fixed| !fixed.is_empty())
                        .map(|_| {
                            let group = active_group_name.clone();
                            themed_secondary_button(
                                palette,
                                "home-route-unpin",
                                self.locale.message(Message::ProxyUnfix),
                            )
                            .on_click(cx.listener(
                                move |paw, _, window, cx| {
                                    let failed = paw.quit_pending()
                                        || paw.desktop.as_ref().is_none_or(|desktop| {
                                            mode_receipt(&desktop.snapshot())
                                                != Some((epoch, selector_revision, mode))
                                                || desktop
                                                    .unfix_proxy(
                                                        epoch,
                                                        selector_revision,
                                                        mode,
                                                        group.clone(),
                                                    )
                                                    .is_err()
                                        });
                                    if failed {
                                        notice::report(
                                            "home-route-unpin",
                                            paw.locale,
                                            Err(Message::ProxyUnfixFailed),
                                            window,
                                            cx,
                                        );
                                    }
                                    cx.notify();
                                },
                            ))
                        });

                    preview = div().min_w_0().child(
                        div()
                            .min_w_0()
                            .rounded_md()
                            .bg(rgb(palette.accent_fill))
                            .px_3()
                            .py_2()
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::BOLD)
                                    .child(leaf_name.to_owned()),
                            )
                            .child(badges),
                    );
                    controls = Some(
                        div().min_w_0().mt_2().flex().flex_col().gap_1().child(
                            div()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(group_btn)
                                .child(node_btn)
                                .children(unpin_btn),
                        ),
                    );
                } else {
                    controls = Some(div().mt_1().child(badges));
                }
            }

            (detail, preview, controls, probe_leaf)
        };
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        let (detail, preview, controls, probe_leaf): (
            Message,
            Div,
            Option<Div>,
            Option<String>,
        ) = (
            Message::OverviewRouteUnavailable,
            div().child("—"),
            None,
            None,
        );

        let proxies = themed_secondary_button(
            palette,
            "home-proxies",
            self.locale.message(Message::Proxies),
        )
        .on_click(cx.listener(|paw, event, _, cx| {
            if matches!(event, ClickEvent::Keyboard(_)) {
                cx.stop_propagation();
            }
            if paw.page == Page::Overview {
                paw.navigate_to(Page::Proxies);
                cx.notify();
            }
        }));

        let header_actions = {
            let mut row = div().flex().items_center().gap_1();
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            if self.desktop.is_some()
                && !self.quit_pending()
                && receipt.is_some_and(|(_, _, mode)| mode != Mode::Direct)
            {
                let sort_label = self.locale.message(home_sort_message(sort));
                row = row.child(
                    SemanticButton::new("home-route-sort")
                        .accessibility_label(sort_label)
                        .size(px(30.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_md()
                        .border_1()
                        .border_color(rgb(palette.line))
                        .bg(rgb(palette.surface))
                        .cursor_pointer()
                        .hover(move |s| s.bg(rgb(palette.hover)))
                        .tooltip(move |window, cx| {
                            gpui_kit::component::tooltip::Tooltip::new(sort_label).build(window, cx)
                        })
                        .child(line_icon("icons/arrow-down-a-z.svg", palette.muted, 14.))
                        .on_click(cx.listener(|paw, _, _, cx| {
                            let next = paw.preferences.home_route_sort().next();
                            let _ = paw.preferences.set_home_route_sort(next);
                            cx.notify();
                        })),
                );
                if let Some(leaf) = probe_leaf {
                    let probe_label = self.locale.message(Message::HomeTestActiveNode);
                    let probe_busy = self.snapshot.probe_busy
                        || self.snapshot.group_probe.as_ref().is_some_and(|g| g.active);
                    row = row.child(
                        SemanticButton::new("home-route-probe")
                            .accessibility_label(probe_label)
                            .disabled(probe_busy)
                            .size(px(30.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_md()
                            .border_1()
                            .border_color(rgb(palette.line))
                            .bg(rgb(palette.surface))
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb(palette.hover)))
                            .tooltip(move |window, cx| {
                                gpui_kit::component::tooltip::Tooltip::new(probe_label)
                                    .build(window, cx)
                            })
                            .child(line_icon("icons/gauge.svg", palette.accent, 14.))
                            .on_click(cx.listener(move |paw, _, window, cx| {
                                paw.probe_home_active_route(leaf.clone(), window, cx);
                            })),
                    );
                }
            }
            #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
            let _ = (sort, probe_leaf);
            row.child(proxies)
        };

        home_dashboard::card_header(
            palette,
            "home-route-card",
            Page::Proxies.icon(),
            self.locale.message(Message::OverviewCurrentRoute),
            Some(header_actions.into_any_element()),
        )
        .child(
            div()
                .id("home-route-detail")
                .test_support()
                .px_4()
                .min_h(px(60.))
                .py_3()
                .child(typography::primary_value(
                    palette,
                    self.locale.message(detail),
                ))
                .child(
                    div()
                        .mt_1()
                        .text_xs()
                        .text_color(rgb(palette.muted))
                        .child(preview),
                )
                .children(controls),
        )
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
pub(super) fn overview_route_summary(
    mode: Option<Mode>,
    inventory: Option<&Inventory>,
) -> (Message, Vec<Selection>, usize) {
    const PREVIEW_LIMIT: usize = 3;
    match mode {
        Some(Mode::Direct) => (Message::OverviewDirectRoute, Vec::new(), 0),
        Some(mode @ (Mode::Rule | Mode::Global)) => {
            let mut selections = Vec::new();
            let mut excess = 0;
            if let Some(inventory) = inventory {
                for (name, group) in mode_groups(inventory, Some(mode)) {
                    if group.hidden
                        || name.trim().is_empty()
                        || (mode == Mode::Global && name.as_str() != "GLOBAL")
                    {
                        continue;
                    }
                    if let Some(value) = group
                        .now
                        .as_deref()
                        .filter(|value| !value.trim().is_empty())
                    {
                        if selections.len() < PREVIEW_LIMIT {
                            selections.push(Selection::new(name, value));
                        } else {
                            excess += 1;
                        }
                    }
                }
            }
            if selections.is_empty() {
                (Message::OverviewRouteUnavailable, selections, 0)
            } else {
                (
                    if mode == Mode::Global {
                        Message::OverviewGlobalSelection
                    } else {
                        Message::OverviewRouteSelections
                    },
                    selections,
                    excess,
                )
            }
        }
        None => (Message::OverviewRouteUnavailable, Vec::new(), 0),
    }
}

#[cfg(all(test, any(target_os = "linux", windows)))]
mod tests {
    use super::{
        Inventory, LocateRoute, Mode, Selection, Snapshot, overview_route_summary,
        page_search::Pattern, route_matches_filters,
    };
    use meow_paw::{app::EngineStatus, engine::controller::Proxy};
    use std::sync::Arc;

    fn confirmed_routes() -> Snapshot {
        let shared = Proxy {
            now: Some("fixture-shared".into()),
            all: Some(vec!["fixture-shared".into(), "alternative".into()]),
            ..Proxy::default()
        };
        let global = Proxy {
            now: Some("Rule One".into()),
            all: Some(vec!["Rule One".into(), "Rule Two".into()]),
            ..Proxy::default()
        };
        let mut snapshot = Snapshot::default();
        snapshot.engine = EngineStatus::Running { mixed_port: 17890 };
        snapshot.mode = Some(Mode::Rule);
        snapshot.selector_revision = 7;
        snapshot.probe_epoch = 11;
        snapshot.profile = Some("applied.yaml".into());
        snapshot.inventory = Some(Arc::new(Inventory {
            groups: [
                ("Rule One".into(), shared.clone()),
                ("Rule Two".into(), shared),
                ("GLOBAL".into(), global),
            ]
            .into(),
            ..Inventory::default()
        }));
        snapshot
    }

    #[test]
    fn shared_member_resolves_to_the_displayed_group_and_filters_preserve_visibility() {
        let snapshot = confirmed_routes();
        let (_, selections, _) =
            overview_route_summary(snapshot.mode, snapshot.inventory.as_deref());
        assert_eq!(
            selections,
            vec![
                Selection::new("Rule One", "fixture-shared"),
                Selection::new("Rule Two", "fixture-shared")
            ]
        );
        let target = LocateRoute::from_home(&snapshot, selections[1].clone()).unwrap();
        assert_eq!(
            target.selection,
            Selection::new("Rule Two", "fixture-shared")
        );
        assert!(route_matches_filters(
            &target.selection,
            &Pattern::plain("rule two"),
            ""
        ));
        assert!(!route_matches_filters(
            &target.selection,
            &Pattern::plain("rule one"),
            ""
        ));
        assert!(!route_matches_filters(
            &target.selection,
            &Pattern::plain("rule two"),
            "alternative"
        ));
        assert!(route_matches_filters(
            &target.selection,
            &Pattern::plain("shared"),
            "fixture"
        ));

        let mut changed = snapshot.clone();
        let inventory = Arc::make_mut(changed.inventory.as_mut().unwrap());
        inventory.groups.get_mut("Rule Two").unwrap().now = Some("alternative".into());
        assert!(!target.matches_home(&changed));
        assert!(LocateRoute::from_home(&changed, selections[0].clone()).is_some());
        let row = Arc::make_mut(changed.inventory.as_mut().unwrap())
            .groups
            .get_mut("Rule Two")
            .unwrap();
        row.now = Some("fixture-shared".into());
        row.all = Some(vec!["alternative".into()]);
        assert!(
            !target.matches_home(&changed),
            "reported current value lacked actual card"
        );
        let row = Arc::make_mut(changed.inventory.as_mut().unwrap())
            .groups
            .get_mut("Rule Two")
            .unwrap();
        row.all = Some(vec!["fixture-shared".into()]);
        row.hidden = true;
        assert!(!target.matches_home(&changed));
    }

    #[test]
    fn home_locator_requires_the_same_confirmed_authority_and_does_not_guess_global() {
        let snapshot = confirmed_routes();
        let selection = Selection::new("Rule Two", "fixture-shared");
        let target = LocateRoute::from_home(&snapshot, selection.clone()).unwrap();
        let changes: [fn(&mut Snapshot); 9] = [
            |s: &mut Snapshot| s.selector_revision += 1,
            |s: &mut Snapshot| s.probe_epoch += 1,
            |s: &mut Snapshot| s.mode = Some(Mode::Direct),
            |s: &mut Snapshot| s.mode = Some(Mode::Global),
            |s: &mut Snapshot| s.profile = Some("another.yaml".into()),
            |s: &mut Snapshot| s.inventory_stale = true,
            |s: &mut Snapshot| s.inventory = None,
            |s: &mut Snapshot| s.applying_profile = Some("pending.yaml".into()),
            |s: &mut Snapshot| s.engine = EngineStatus::Stopping,
        ];
        for changed in changes {
            let mut current = snapshot.clone();
            changed(&mut current);
            assert!(!target.matches_home(&current));
        }
        let mut current = snapshot;
        current.mode = Some(Mode::Global);
        assert!(LocateRoute::from_home(&current, selection).is_none());
        assert!(LocateRoute::from_home(&current, Selection::new("GLOBAL", "Rule One")).is_some());
        current.mode = Some(Mode::Direct);
        assert!(LocateRoute::from_home(&current, Selection::new("GLOBAL", "Rule One")).is_none());
    }
}
