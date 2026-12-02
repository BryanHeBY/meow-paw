//! Proxies workspace page.
use super::super::*;

#[derive(Clone, Default)]
pub(in crate::view) struct GroupGeometry {
    heading: Option<(f32, f32)>,
    grid: Option<(f32, f32)>,
}

type GroupLayouts = std::rc::Rc<std::cell::RefCell<HashMap<String, GroupGeometry>>>;

// Record actual layout in scroll-content coordinates, including editor rows,
// variable-height headings, page banners, and the user's font metrics.
fn measure_group(
    layouts: GroupLayouts,
    name: String,
    heading: bool,
    scroll: ScrollHandle,
    owner: EntityId,
) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            let top = f32::from(bounds.origin.y - scroll.bounds().origin.y - scroll.offset().y);
            let extent = (top, f32::from(bounds.size.height));
            let mut layouts = layouts.borrow_mut();
            let group = layouts.entry(name).or_default();
            let slot = if heading {
                &mut group.heading
            } else {
                &mut group.grid
            };
            if slot.replace(extent) != Some(extent) {
                window.on_next_frame(move |_, cx| cx.notify(owner));
            }
        },
        |_, _, _, _| (),
    )
    .absolute()
    .inset_0()
}

fn visible_grid_rows(
    total: usize,
    row_height: f32,
    top: f32,
    height: f32,
) -> std::ops::Range<usize> {
    let start = ((top.max(0.) / row_height).floor() as usize)
        .saturating_sub(2)
        .min(total);
    let end = (((top + height) / row_height).ceil().max(0.) as usize)
        .saturating_add(2)
        .min(total);
    start..end
}

impl Paw {
    pub(in crate::view) fn proxy_header(&self, cx: &mut Context<Self>) -> Div {
        let palette = self.content_palette();
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        let _ = cx;
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        {
            use meow_paw::engine::controller::RoutingMode;
            if let Some(receipt @ (_, _, active)) = home_dashboard::mode_receipt(&self.snapshot) {
                return div()
                    .flex()
                    .rounded_md()
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgb(palette.line))
                    .children(
                        RoutingMode::ALL
                            .into_iter()
                            .enumerate()
                            .map(|(index, mode)| {
                                let selected = mode == active;
                                let label = self.locale.message(match mode {
                                    RoutingMode::Rule => Message::ModeRule,
                                    RoutingMode::Global => Message::ModeGlobal,
                                    RoutingMode::Direct => Message::ModeDirect,
                                });
                                let accessible_label = if selected {
                                    format!(
                                        "{} · {}",
                                        label,
                                        self.locale.message(Message::ActiveTab)
                                    )
                                } else {
                                    label.to_owned()
                                };
                                SemanticButton::new(("routing-mode", index))
                                    .accessibility_label(accessible_label)
                                    .aria_toggled(if selected {
                                        gpui_kit::accesskit::Toggled::True
                                    } else {
                                        gpui_kit::accesskit::Toggled::False
                                    })
                                    .px_4()
                                    .py_2()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(if selected {
                                        palette.on_accent
                                    } else {
                                        palette.accent
                                    }))
                                    .bg(rgb(if selected {
                                        palette.accent
                                    } else {
                                        palette.surface
                                    }))
                                    .when(index != 0, |el| {
                                        el.border_l_1().border_color(rgb(palette.line))
                                    })
                                    .focus_visible(move |s| {
                                        s.border_2().border_color(rgb(if selected {
                                            palette.on_accent
                                        } else {
                                            palette.accent
                                        }))
                                    })
                                    .child(label)
                                    .when(!selected, |el| {
                                        el.cursor_pointer()
                                            .hover(move |s| s.bg(rgb(palette.accent_fill)))
                                    })
                                    .on_click(cx.listener(move |this, event, _, cx| {
                                        if matches!(event, ClickEvent::Keyboard(_)) {
                                            cx.stop_propagation();
                                        }
                                        if active != mode
                                            && !this.quit_pending()
                                            && let Some(desktop) = &this.desktop
                                            && home_dashboard::mode_receipt(&desktop.snapshot())
                                                == Some(receipt)
                                        {
                                            this.error = desktop
                                                .set_owned_mode(receipt.0, receipt.1, mode)
                                                .err()
                                                .map(|e| e.to_string());
                                            cx.notify();
                                        }
                                    }))
                            }),
                    );
            }
        }
        self.session_header_status()
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    pub(in crate::view) fn proxy_group_is_open(&self, name: &str, filtering: bool) -> bool {
        name == "GLOBAL" || filtering || self.expanded_groups.contains(name)
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    pub(in crate::view) fn toggle_proxy_group(&mut self, name: &str) {
        let expanded = !self.expanded_groups.remove(name);
        if expanded {
            self.expanded_groups.insert(name.to_owned());
        }
        self.remember_group_expansion(name, expanded);
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    pub(in crate::view) fn show_group_route_field(
        &mut self,
        name: &str,
        field: GroupRouteField,
        toggle: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let saved = match field {
            GroupRouteField::Filter => self.saved_group_filter(name),
            GroupRouteField::Url => self.saved_group_test_url(name),
        };
        let tools = self.group_route_tools.entry(name.to_owned()).or_default();
        if toggle && tools.open == Some(field) {
            tools.open = None;
        } else {
            tools.open = Some(field);
            let slot = match field {
                GroupRouteField::Url => &mut tools.url,
                GroupRouteField::Filter => &mut tools.filter,
            };
            let locale = self.locale;
            let input = slot.get_or_insert_with(|| {
                GroupRouteInput::new(name, field, saved, locale, window, cx)
            });
            input.input.focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    pub(in crate::view) fn proxies(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        navigator: &mut Option<Div>,
        header_tools: &mut Option<Div>,
        tools: &mut PageTools,
    ) -> Div {
        let palette = self.content_palette();
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if self.last_proxy_mode != self.snapshot.mode {
            if let Some(prev) = self.last_proxy_mode {
                self.proxy_scroll_offsets
                    .insert(prev, self.proxy_group_scroll.offset());
            }
            let restored = self
                .snapshot
                .mode
                .and_then(|mode| self.proxy_scroll_offsets.get(&mode).copied())
                .unwrap_or_else(|| point(px(0.), px(0.)));
            self.proxy_group_scroll.set_offset(restored);
            self.last_proxy_mode = self.snapshot.mode;
        }
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        let locate_route = self.take_route_locator(cx);
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if let Some(inventory) = self.snapshot.inventory.as_ref() {
            let value = self.search.read(cx).value();
            let query = value.trim();
            let pattern = self.search_pattern(Page::Proxies, &value);
            let mut count = 0;
            let mut group_anchors = Vec::new();
            let scroll_top_px = f32::from(-self.proxy_group_scroll.offset().y).max(0.0);
            let mut sticky_bar = None;
            self.proxy_layouts
                .borrow_mut()
                .retain(|name, _| inventory.groups.contains_key(name));
            let viewport_height = f32::from(window.viewport_size().height);
            let owner = cx.entity_id();
            let columns = self
                .preferences
                .proxy_columns()
                .map(usize::from)
                .unwrap_or_else(|| route_columns(window.viewport_size().width));
            let compact_single = columns == 1;
            use meow_paw::app::{ProxyProbeStatus, ProxyProbeTarget, parse_probe_url};
            let default_probe_url = self.probe_url.read(cx).value();
            let ownership_available =
                !self.snapshot.inventory_stale && inventory.provider_error.is_none();
            let history_delays = if ownership_available {
                unambiguous_route_delays(inventory)
            } else {
                Default::default()
            };
            let member_index = meow_paw::app::MemberIndex::new(inventory);
            let group_busy = self.snapshot.probes.is_running()
                || self.snapshot.group_probe.as_ref().is_some_and(|g| g.active);
            let probe_busy = self.snapshot.probe_busy
                || self.snapshot.group_probe.as_ref().is_some_and(|g| g.active);
            let epoch = self.snapshot.probe_epoch;
            let selection_mode = self.snapshot.mode;
            let selector_revision = self.snapshot.selector_revision;
            let groups = mode_groups(inventory, self.snapshot.mode)
                .into_iter()
                .filter_map(|(name, group)| {
                    let rows = member_index.members(group);
                    let route_count = rows.len();
                    let all = rows.iter().map(|row| row.name).enumerate();
                    let show_all = pattern.matches(name);
                    let mut members: Vec<_> = all
                        .filter(|(index, member)| show_all || pattern.matches(member) || matches!(rows[*index].origin, Some(meow_paw::engine::controller::Origin::Provider(p)) if pattern.matches(p)))
                        .collect();
                    if !show_all && members.is_empty() {
                        return None;
                    }
                    count += 1;
                    let tools = self.group_route_tools.get(name);
                    let group_filter = self.effective_group_filter(name, cx);
                    let probe_value = self.effective_group_test_url(name, &default_probe_url, cx);
                    let probe_url = parse_probe_url(&probe_value);
                    let probe_ready = probe_url.is_some();
                    let hide_details = tools.is_some_and(|tools| tools.hide_details);
                    let anchor = ScrollAnchor::for_handle(self.proxy_group_scroll.clone());
                    group_anchors.push((name.clone(), anchor.clone()));
                    let expandable = name != "GLOBAL";
                    let open = self.proxy_group_is_open(name, !query.is_empty());
                    let order = self.proxy_order.get(name).copied().unwrap_or_default();
                    let comparison_receipt = self.snapshot.group_probe.as_ref().filter(|g| {
                        open && ownership_available
                            && g.is_current(&self.snapshot, name, probe_url.as_ref())
                    });
                    let delays = route_delays(
                        order,
                        &history_delays,
                        inventory,
                        comparison_receipt.filter(|g| !g.active && !g.interrupted).map(|g| &g.results),
                    );
                    if !group_filter.is_empty() {
                        members.retain(|(index, member)| {
                            let details = rows[*index].proxy.filter(|_| ownership_available).and_then(details_for_proxy);
                            let probe_status = rows[*index].origin
                                .filter(|_| ownership_available)
                                .zip(probe_url.as_ref())
                                .and_then(|(origin, url)| {
                                    let target = ProxyProbeTarget {
                                        name: (*member).into(),
                                        origin: origin.clone(),
                                    };
                                    self.snapshot.probes.display_status(
                                        url,
                                        &target,
                                        comparison_receipt
                                            .map(|g| &g.results),
                                    )
                                })
                                .map(|(_, status)| status);
                            let measured = match probe_status {
                                Some(ProxyProbeStatus::Measured(ms)) => Some(ms),
                                Some(ProxyProbeStatus::Unavailable | ProxyProbeStatus::Running) => None,
                                None => rows[*index].proxy.filter(|_| ownership_available).and_then(|proxy| proxy.latest_delay_ms()).map(u32::from),
                            };
                            let probe_failed = matches!(probe_status, Some(ProxyProbeStatus::Unavailable));
                            route_matches_rich(member, &group_filter, measured, probe_failed, details)
                        });
                    }
                    let has_members = !members.is_empty();
                    if open && order == ProxyOrder::Delay {
                        members.sort_by_cached_key(|(index, _)| {
                            let row = rows[*index];
                            let result = if let Some(comparison) = comparison_receipt.filter(|g| !g.active && !g.interrupted) {
                                row.origin.and_then(|origin| comparison.results.status(&ProxyProbeTarget {
                                    name: row.name.into(), origin: origin.clone(),
                                })).and_then(|status| match status { ProxyProbeStatus::Measured(ms) => Some(*ms), _ => None })
                            } else { row.proxy.and_then(|proxy| proxy.latest_delay_ms()).map(u32::from) };
                            (result.is_none(), result, *index)
                        });
                    } else if open { sort_route_members(&mut members, order, &delays); }
                    let visible_selection = group
                        .now
                        .as_deref()
                        .filter(|selected| members.iter().any(|(_, member)| member == selected));
                    let geometry = self.proxy_layouts.borrow().get(name).cloned().unwrap_or_default();
                    let row_h = if compact_single { 48. } else { 64. };
                    let row_count = members.len().div_ceil(columns);
                    let grid_top = geometry.grid.map_or(0., |(top, _)| top);
                    let visible_rows = visible_grid_rows(row_count, row_h, scroll_top_px - grid_top, viewport_height);
                    let pinned = open && geometry.heading.is_some_and(|(top, height)| top + height <= scroll_top_px)
                        && geometry.grid.is_some_and(|(top, height)| top + height > scroll_top_px);
                    let located_row = locate_route.as_ref()
                        .filter(|target| open && target.selection.group == *name)
                        .and_then(|target| members.iter().position(|(_, member)| *member == target.selection.member))
                        .map(|position| position / columns);
                    let route_anchor = visible_selection.and_then(|selected| {
                        let wanted = &locate_route.as_ref()?.selection;
                        (open && *name == wanted.group && selected == wanted.member).then(|| {
                            let anchor = ScrollAnchor::for_handle(self.proxy_group_scroll.clone());
                            anchor.scroll_to(window, cx);
                            anchor
                        })
                    });
                    let group_name = name.clone();
                    let comparison = self.snapshot.group_probe.as_ref().filter(|g| {
                        g.group == *name && probe_url.as_ref() == Some(g.results.url())
                    });
                    let cancelling = comparison.filter(|g| g.active).map(|g| g.receipt());
                    let running = cancelling.is_some();
                    let compare_name = name.clone();
                    let labels = match self.locale {
                        Locale::En => (
                            "Compare nodes",
                            "Cancel comparison",
                            "Probe busy",
                            "Waiting",
                            "Testing…",
                            "Unavailable",
                            "Interrupted",
                            "Complete",
                        ),
                        Locale::ZhCn => (
                            "比较节点",
                            "取消比较",
                            "测试进行中",
                            "等待中",
                            "测试中…",
                            "不可用",
                            "已中断",
                            "已完成",
                        ),
                    };
                    let compare_value = probe_value.clone();
                    let compare_label = if running {
                        labels.1
                    } else if group_busy {
                        labels.2
                    } else {
                        labels.0
                    };
                    let compare_button = proxy_tool_button(palette,
                        format!("group-compare:{name}"), compare_label,
                        if running { "icons/square.svg" } else {"icons/gauge.svg"}, false,
                    )
                    .disabled(!(running || (ownership_available && route_count != 0 && !group_busy)))
                    .on_click(cx.listener(move |paw, _, window, cx| {
                        cx.stop_propagation();
                        if let Some(receipt) = cancelling {
                            if let Some(desktop) = &paw.desktop {
                                desktop.edit_group_probe(receipt, meow_paw::app::GroupProbeAction::Cancel);
                            }
                        } else {
                            paw.expanded_groups.insert(compare_name.clone());
                            if !probe_ready {
                                paw.show_group_route_field(
                                    &compare_name, GroupRouteField::Url, false, window, cx,
                                );
                            } else if let Some(desktop) = &paw.desktop {
                                paw.error = desktop.compare_group(epoch, &compare_name, &compare_value)
                                    .err().map(|e| e.to_string());
                            }
                        }
                        cx.notify();
                    }));
                    let sort_label = self.locale.message(order.message());
                    let sort_button = proxy_tool_button(palette,
                        format!("proxy-order:{name}"), sort_label,
                        match order {
                            ProxyOrder::Configured => "icons/list-ordered.svg",
                            ProxyOrder::Delay => "icons/clock.svg",
                            ProxyOrder::Name => "icons/arrow-down-a-z.svg",
                        }, order != ProxyOrder::Configured,
                    )
                    .disabled(route_count == 0)
                    .on_click(cx.listener(move |paw, _, _, cx| {
                        cx.stop_propagation();
                        paw.expanded_groups.insert(group_name.clone());
                        let next = order.next();
                        if next == ProxyOrder::Configured {
                            paw.proxy_order.remove(&group_name);
                        } else {
                            paw.proxy_order.insert(group_name.clone(), next);
                        }
                        paw.remember_group_order(&group_name, next);
                        cx.notify();
                    }));
                    let locate_label = localized_proxy_tool(self.locale, "Locate selected node", "定位当前节点");
                    let locate_group = name.clone();
                    let locate_member = visible_selection.map(str::to_owned);
                    let locate_button = proxy_tool_button(palette,
                        format!("locate:{name}"), locate_label, "icons/target.svg", false,
                    )
                    .accessibility_label(match visible_selection {
                        Some(selected) => format!("{locate_label}: {name}, {selected}"),
                        None => format!("{locate_label}: {name}"),
                    })
                    .disabled(visible_selection.is_none())
                    .on_click(cx.listener(move |paw, _, _, cx| {
                        cx.stop_propagation();
                        if let Some(member) = locate_member.as_ref() {
                            paw.expanded_groups.insert(locate_group.clone());
                            paw.locate_route = Some(home_routes::LocateRoute::from_proxies(&locate_group, member));
                            cx.notify();
                        }
                    }));
                    let url_label = GroupRouteField::Url.label(self.locale);
                    let url_enabled = tools.is_some_and(|tools| tools.open == Some(GroupRouteField::Url));
                    let url_group = name.clone();
                    let url_button = proxy_tool_button(palette,
                        format!("group-probe-url:{name}"), url_label,
                        "icons/link.svg", url_enabled,
                    )
                    .on_click(cx.listener(move |paw, _, window, cx| {
                        cx.stop_propagation();
                        paw.show_group_route_field(&url_group, GroupRouteField::Url, true, window, cx);
                    }));
                    let detail_label = if hide_details {
                        localized_proxy_tool(self.locale, "Show node details", "显示节点详情")
                    } else {
                        localized_proxy_tool(self.locale, "Hide node details", "隐藏节点详情")
                    };
                    let detail_group = name.clone();
                    let detail_button = proxy_tool_button(palette,
                        format!("group-details:{name}"), detail_label,
                        if hide_details { "icons/eye-off.svg" } else { "icons/eye.svg" }, false,
                    )
                    .aria_toggled(if hide_details {gpui_kit::accesskit::Toggled::False} else {gpui_kit::accesskit::Toggled::True})
                    .disabled(route_count == 0)
                    .on_click(cx.listener(move |paw, _, _, cx| {
                        cx.stop_propagation();
                        paw.expanded_groups.insert(detail_group.clone());
                        let next_hidden = {
                            let tools = paw.group_route_tools.entry(detail_group.clone()).or_default();
                            tools.hide_details = !tools.hide_details;
                            tools.hide_details
                        };
                        paw.remember_group_hide_details(&detail_group, next_hidden);
                        cx.notify();
                    }));
                    let filter_label = GroupRouteField::Filter.label(self.locale);
                    let filter_enabled = tools.is_some_and(|tools| tools.open == Some(GroupRouteField::Filter));
                    let filter_group = name.clone();
                    let filter_button = proxy_tool_button(palette,
                        format!("group-filter:{name}"), filter_label,
                        if filter_enabled { "icons/search-x.svg" } else { "icons/search.svg" },
                        !group_filter.is_empty() || filter_enabled,
                    )
                    .disabled(route_count == 0)
                    .on_click(cx.listener(move |paw, _, window, cx| {
                        cx.stop_propagation();
                        if paw.expanded_groups.insert(filter_group.clone()) {
                            paw.remember_group_expansion(&filter_group, true);
                        }
                        paw.show_group_route_field(&filter_group, GroupRouteField::Filter, true, window, cx);
                    }));
                    let more_label = localized_proxy_tool(self.locale, "Group tools", "分组工具");
                    let more_open = tools.is_some_and(|tools| tools.more);
                    let more_group = name.clone();
                    let more = proxy_tool_button(palette, format!("group-more:{name}"), more_label, "icons/ellipsis.svg", more_open)
                        .aria_expanded(more_open)
                        .on_click(cx.listener(move |paw, _, _, cx| {
                            cx.stop_propagation();
                            let tools = paw.group_route_tools.entry(more_group.clone()).or_default();
                            tools.more = !tools.more;
                            cx.notify();
                        }));
                    let expand_label = proxy_group_expand_label(self.locale, open);
                    let expand_group = name.clone();
                    let expand_button = proxy_tool_button(palette,
                        format!("group-expand:{name}"), expand_label,
                        if open { "icons/chevron-down.svg" } else { "icons/chevron-right.svg" }, false,
                    )
                    .disabled(!expandable || !query.is_empty())
                    .aria_toggled(if open { gpui_kit::accesskit::Toggled::True } else { gpui_kit::accesskit::Toggled::False })
                    .on_click(cx.listener(move |paw, _, _, cx| {
                        cx.stop_propagation();
                        paw.toggle_proxy_group(&expand_group);
                        cx.notify();
                    }));
                    let toggle = name.clone();
                    let supports_fix = group.kind.eq_ignore_ascii_case("urltest")
                        || group.kind.eq_ignore_ascii_case("fallback");
                    let mutable = !self.snapshot.inventory_stale
                        && !self.snapshot.apply_pending()
                        && matches!(self.snapshot.engine, meow_paw::app::EngineStatus::Running { .. })
                        && matches!(self.snapshot.mode, Some(meow_paw::engine::controller::RoutingMode::Rule | meow_paw::engine::controller::RoutingMode::Global))
                        && (group.kind.eq_ignore_ascii_case("selector") || supports_fix);
                    let unfix_group = name.clone();
                    let unfix_button = (supports_fix && group.fixed.is_some() && mutable).then(|| {
                        semantic_secondary_button(
                            palette,
                            SharedString::from(format!("group-unfix:{name}")),
                            self.locale.message(Message::ProxyUnfix),
                        )
                        .text_xs()
                        .on_click(cx.listener(move |paw, _, window, cx| {
                            cx.stop_propagation();
                            if let Some((desktop, mode)) = paw.desktop.as_ref().zip(selection_mode)
                                && desktop
                                    .unfix_proxy(epoch, selector_revision, mode, unfix_group.clone())
                                    .is_err()
                            {
                                notice::report(
                                    "proxy-unfix",
                                    paw.locale,
                                    Err(Message::ProxyUnfixFailed),
                                    window,
                                    cx,
                                );
                            }
                            cx.notify();
                        }))
                    });
                    let heading = div()
                        .rounded_lg()
                        .border_1()
                        .border_color(rgb(palette.line))
                        .bg(rgb(palette.surface))
                        .px_3()
                        .py_2()
                        .id(SharedString::from(format!("group:{name}")))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .when(expandable && query.is_empty(), |row| {
                            row.cursor_pointer()
                                .hover(move |style| style.bg(rgb(palette.hover)))
                                .on_click(cx.listener(move |paw, _, _, cx| {
                                    paw.toggle_proxy_group(&toggle);
                                    cx.notify();
                                }))
                        })
                        .child(
                            div()
                                .min_w(px(120.))
                                .flex_1()
                                .child(div().font_weight(FontWeight::BOLD).truncate().child(name.clone()))
                                .child(
                                    div().flex().items_center().gap_2().min_w_0()
                                        .child(route_type_badge(palette, &group.kind))
                                        .when(group.fixed.is_some(), |row| {
                                            row.child(compact_chip(
                                                self.locale.message(Message::ProxyPinned),
                                                palette.accent,
                                                palette.accent_fill,
                                            ))
                                        })
                                        .child(div().min_w_0().truncate().text_xs().text_color(rgb(palette.muted))
                                            .child(group.now.clone().unwrap_or_else(|| localized_proxy_tool(self.locale, "No active route", "没有当前线路").into()))),
                                ),
                        )
                        .child(
                            div().flex().flex_shrink_0().items_center().gap_1()
                                .children(unfix_button)
                                .child(proxy_tool_slot("locate", name, locate_label, locate_button))
                                .child(proxy_tool_slot("compare", name, compare_label, compare_button))
                                .child(proxy_tool_slot("sort", name, sort_label, sort_button))
                                .child(proxy_tool_slot("more", name, more_label, more))
                                .child(div().h(px(26.)).min_w(px(30.)).flex_shrink_0().flex().items_center().justify_center()
                                    .child(div().rounded_full().bg(rgb(palette.accent_fill)).px_2().py_1()
                                        .text_xs().text_color(rgb(palette.accent))
                                        .child(if group_filter.is_empty() {
                                            route_count.to_string()
                                        } else {
                                            format!("{}/{}", members.len(), route_count)
                                        })))
                                .child(proxy_tool_slot_with_tooltip(
                                    "expand", name, expand_button, proxy_group_expand_tooltip(cx.weak_entity(), name),
                                )),
                        )
                        .when(more_open, |heading| heading.child(div().w_full().flex().items_center().justify_end().gap_1()
                            .child(proxy_tool_slot("url", name, url_label, url_button))
                            .child(proxy_tool_slot("details", name, detail_label, detail_button))
                            .child(proxy_tool_slot("filter", name, filter_label, filter_button))));
                    let heading_slot = div()
                        .id(SharedString::from(format!("proxy-heading-slot:{name}")))
                        .anchor_scroll(Some(anchor)).relative().w_full()
                        .child(measure_group(self.proxy_layouts.clone(), name.clone(), true, self.proxy_group_scroll.clone(), owner));
                    let mut editor = tools.and_then(|tools| {
                        let field = tools.open?;
                        let state = tools.input(field)?;
                        Some(div().flex().items_center().gap_2()
                            .child(div().flex_shrink_0().text_xs().text_color(rgb(palette.muted)).child(field.label(self.locale)))
                            .child(div().flex_1().min_w_0().child(Input::new(&state.input).cleanable(true))))
                    });
                    let heading_slot = if pinned {
                        sticky_bar = Some(div().id("proxy-sticky-group-bar").test_support().child(heading).children(editor.take()));
                        heading_slot.h(px(geometry.heading.unwrap().1))
                    } else { heading_slot.child(heading) };
                    Some(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(heading_slot)
                            .children(editor)
                            .when(open, |panel| {
                                if !has_members {
                                    return panel.child(
                                        div()
                                            .px_3()
                                            .py_2()
                                            .text_sm()
                                            .text_color(rgb(palette.muted))
                                            .child(self.locale.message(Message::NoCandidateRoutes)),
                                    );
                                }
                                let rendered_rows = visible_rows.clone().chain(located_row.filter(|row| !visible_rows.contains(row)));
                                let candidates = div().relative().w_full().flex_shrink_0()
                                    .h(px(row_count as f32 * row_h - 8.))
                                    .child(measure_group(self.proxy_layouts.clone(), name.clone(), false, self.proxy_group_scroll.clone(), owner))
                                    .children(rendered_rows.map(|row_index| {
                                        let start = row_index * columns;
                                        let pair = &members[start..(start + columns).min(members.len())];
                                        let row = div().absolute().left_0().right_0().top(px(row_index as f32 * row_h)).flex().gap_2().children(pair.iter().map(
                                            |&(index, member)| {
                                                let (g, n) = (name.clone(), member.to_owned());
                                                let member_probe_value = probe_value.clone();
                                                let member_row = rows[index];
                                                let mutable = mutable && !member_row.ambiguous;
                                                let selected = !member_row.ambiguous && group.now.as_deref() == Some(member);
                                                let is_fixed = !member_row.ambiguous && supports_fix && group.fixed.as_deref() == Some(member);
                                                let is_subgroup = inventory.groups.contains_key(member);
                                                let target = member_row.origin.filter(|_| ownership_available)
                                                    .map(|origin| ProxyProbeTarget {
                                                        name: member.into(),
                                                        origin: origin.clone(),
                                                    });
                                                let status_text = target
                                                    .as_ref()
                                                    .zip(probe_url.as_ref())
                                                    .and_then(|(target, url)| {
                                                        self.snapshot.probes.display_status(
                                                            url,
                                                            target,
                                                            comparison_receipt.map(|g| &g.results),
                                                        )
                                                    })
                                                    .map(|(source, status)| {
                                                        let (text, measured_ms) = match status {
                                                            ProxyProbeStatus::Running => (labels.4.to_owned(), None),
                                                            ProxyProbeStatus::Measured(ms) => (format!("{ms} ms"), Some(ms)),
                                                            ProxyProbeStatus::Unavailable => (labels.5.to_owned(), None),
                                                        };
                                                        (text, Some(source), measured_ms)
                                                    });
                                                let waiting = target.as_ref().is_some_and(|target| comparison_receipt.is_some_and(|g| g.active && g.results.waiting(target)));
                                                let indicator = if waiting {
                                                    Some((labels.3.to_owned(), Some(meow_paw::app::ProxyProbeSource::Comparison), None))
                                                } else { status_text.or_else(|| {
                                                    member_row.proxy.filter(|_| ownership_available).and_then(|proxy| proxy.latest_delay_ms()).map(u32::from).map(|ms| (
                                                        format!("{ms} ms"),
                                                        None,
                                                        Some(ms),
                                                    ))
                                                }) };
                                                let details = member_row.proxy.filter(|_| ownership_available).and_then(details_for_proxy);
                                                let source = match member_row.origin {
                                                    Some(meow_paw::engine::controller::Origin::Provider(p)) => Some(p.as_str()),
                                                    Some(meow_paw::engine::controller::Origin::Local) if member_row.ambiguous => Some(localized_proxy_tool(self.locale, "Local", "本地")),
                                                    None if member_row.ambiguous => Some(localized_proxy_tool(self.locale, "Unknown source", "来源未确定")),
                                                    _ => None,
                                                };
                                                let caption = source.map_or_else(|| member.to_owned(), |source| format!("{member} · {source}"));
                                                let mut selection_label = caption.clone();
                                                if let Some(details) = details {
                                                    if let Some(current) = details.current {
                                                        selection_label.push_str(" · ");
                                                        selection_label.push_str(current);
                                                    }
                                                    selection_label.push_str(" · ");
                                                    selection_label.push_str(details.kind);
                                                    if details.udp {
                                                        selection_label.push_str(" · UDP");
                                                    }
                                                    if details.tfo {
                                                        selection_label.push_str(" · TFO");
                                                    }
                                                    if details.xudp {
                                                        selection_label.push_str(" · XUDP");
                                                    }
                                                    if details.mptcp {
                                                        selection_label.push_str(" · MPTCP");
                                                    }
                                                    if details.smux {
                                                        selection_label.push_str(" · SMUX");
                                                    }
                                                }
                                                let clickable_select = mutable
                                                    && (is_fixed || !selected || (supports_fix && !is_fixed));
                                                let badges_row = |details: RouteDetails<'_>, inline: bool| {
                                                    div()
                                                        .when(!inline, |el| el.mt(px(3.)))
                                                        .flex()
                                                        .items_center()
                                                        .gap_1()
                                                        .min_w_0()
                                                        .when_some(details.current, |row, current| {
                                                            row.child(div().min_w_0().truncate().text_xs().text_color(rgb(palette.muted)).child(current.to_owned()))
                                                        })
                                                        .child(route_type_badge(palette, details.kind))
                                                        .when(details.udp, |row| row.child(route_type_badge(palette, "UDP")))
                                                        .when(details.tfo, |row| row.child(route_type_badge(palette, "TFO")))
                                                        .when(details.xudp, |row| row.child(route_type_badge(palette, "XUDP")))
                                                        .when(details.mptcp, |row| row.child(route_type_badge(palette, "MPTCP")))
                                                        .when(details.smux, |row| row.child(route_type_badge(palette, "SMUX")))
                                                };
                                                let selection =
                                                    SemanticButton::new(SharedString::from(
                                                        format!("proxy:{name}:{index}"),
                                                    ))
                                                    .accessibility_label(selection_label)
                                                    .aria_toggled(if selected {
                                                        gpui_kit::accesskit::Toggled::True
                                                    } else {
                                                        gpui_kit::accesskit::Toggled::False
                                                    })
                                                    .disabled(!mutable)
                                                    .flex_1()
                                                    .min_w_0()
                                                    .h_full()
                                                    .px_3()
                                                    .when(!compact_single, |el| el.py_2())
                                                    .when(compact_single, |el| el.py_1())
                                                    .rounded_l_md()
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap_2()
                                                    .focus_visible(move |style| {
                                                        if palette == LIGHT {
                                                            style.bg(rgb(palette.hover))
                                                        } else {
                                                            style.bg(rgb(palette.accent_fill)).border_1().border_color(rgb(palette.focus))
                                                        }
                                                    })
                                                    .when(clickable_select, |button| {
                                                        button
                                                            .cursor_pointer()
                                                            .hover(move |style| style.bg(rgb(palette.hover)))
                                                            .on_click(cx.listener(
                                                                move |this, _, window, cx| {
                                                                    if is_fixed {
                                                                        if let Some((d, mode)) = this.desktop.as_ref().zip(selection_mode)
                                                                            && d.unfix_proxy(epoch, selector_revision, mode, g.clone()).is_err()
                                                                        {
                                                                            notice::report(
                                                                                "proxy-unfix",
                                                                                this.locale,
                                                                                Err(Message::ProxyUnfixFailed),
                                                                                window,
                                                                                cx,
                                                                            );
                                                                        }
                                                                    } else {
                                                                        if selection_mode == Some(meow_paw::engine::controller::RoutingMode::Global)
                                                                            && is_subgroup
                                                                        {
                                                                            this.expanded_groups.insert(n.clone());
                                                                        }
                                                                        this.error = this
                                                                            .desktop
                                                                            .as_ref()
                                                                            .zip(selection_mode)
                                                                            .and_then(|(d, mode)| {
                                                                                d.select(
                                                                                    epoch,
                                                                                    selector_revision,
                                                                                    mode,
                                                                                    g.clone(),
                                                                                    n.clone(),
                                                                                )
                                                                                .err()
                                                                                .map(|e| e.to_string())
                                                                            });
                                                                    }
                                                                    cx.notify();
                                                                },
                                                            ))
                                                    })
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .when(compact_single, |body| {
                                                                body.flex().items_center().gap_2()
                                                            })
                                                            .child(
                                                                div().flex().items_center().gap_1().min_w_0()
                                                                    .when(compact_single, |row| row.flex_1())
                                                                    .when(selected, |name_row| name_row.child(
                                                                        div().id(SharedString::from(format!(
                                                                            "proxy-selected-mark:{name}:{index}"
                                                                        )))
                                                                        .test_support().flex_shrink_0()
                                                                        .child(line_icon("icons/circle-check.svg", palette.accent, 12.)),
                                                                    ))
                                                                    .child(div().min_w_0().text_sm().truncate()
                                                                        .child(caption))
                                                                    .when(is_fixed, |name_row| {
                                                                        name_row.child(compact_chip(
                                                                            self.locale.message(Message::ProxyPinned),
                                                                            palette.accent,
                                                                            palette.accent_fill,
                                                                        ))
                                                                    }),
                                                            )
                                                            .when_some(details.filter(|_| !hide_details), |detail, details| {
                                                                detail.child(badges_row(details, compact_single))
                                                            }),
                                                    );
                                                let (feedback, feedback_label, color) = indicator.map_or_else(
                                                    || ("—".to_owned(), self.locale.message(Message::Test).to_owned(), palette.muted),
                                                    |(text, source, measured)| {
                                                        let label = proxy_feedback_label(self.locale, source, &text, order == ProxyOrder::Delay && comparison_receipt.is_some_and(|g| !g.active && !g.interrupted));
                                                        let color = if text == labels.5 { palette.error } else { proxy_feedback_color(palette, measured) };
                                                        (text, label, color)
                                                    },
                                                );

                                                let tile = div()
                                                    .id(SharedString::from(format!(
                                                        "proxy-tile:{name}:{index}"
                                                    )))
                                                    .w_full()
                                                    .h(px(if compact_single { 40. } else { 56. }))
                                                    .min_w_0()
                                                    .rounded(px(8.))
                                                    .overflow_hidden()
                                                    .flex()
                                                    .items_center()
                                                    .relative()
                                                    .border_1()
                                                    .border_color(rgb(if selected {
                                                        palette.accent
                                                    } else {
                                                        palette.divider
                                                    }))
                                                    .bg(rgb(if selected {
                                                        palette.selection
                                                    } else {
                                                        palette.surface
                                                    }))
                                                    .when(selected, |card| {
                                                        card.anchor_scroll(route_anchor.clone())
                                                            .child(
                                                                div()
                                                                    .absolute()
                                                                    .left(px(0.))
                                                                    .top(px(6.))
                                                                    .bottom(px(6.))
                                                                    .w(px(3.))
                                                                    .rounded_full()
                                                                    .bg(rgb(palette.accent)),
                                                            )
                                                    })
                                                    .child(selection)
                                                    .when_some(
                                                        target.filter(|_| probe_ready),
                                                        |el, target| {
                                                            let probe_label = format!(
                                                                "{}: {member}",
                                                                self.locale.message(Message::Test),
                                                            );
                                                            let probe_tip = format!("{probe_label} · {feedback_label}");
                                                            let test = SemanticButton::new(SharedString::from(
                                                                format!("probe:{name}:{index}"),
                                                            ))
                                                            .accessibility_label(probe_tip.clone())
                                                            .styles(|styles| styles.disabled(|state| state.opacity(0.38)))
                                                            .h(px(28.)).min_w(px(28.)).px_1()
                                                            .rounded_md()
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .cursor_pointer()
                                                            .hover(move |s| s.bg(rgb(palette.hover)))
                                                            .focus_visible(move |s| s.border_1().border_color(rgb(palette.focus)))
                                                            .tooltip(move |window, cx| {
                                                                gpui_kit::component::tooltip::Tooltip::new(probe_tip.clone())
                                                                    .build(window, cx)
                                                            })
                                                            .child(div().id(SharedString::from(format!("proxy-feedback:{name}:{index}")))
                                                                .test_support().role(Role::Label).aria_label(feedback_label).text_xs()
                                                                .font_features(typography::tabular_nums()).text_color(rgb(color)).child(feedback))
                                                            .disabled(probe_busy)
                                                            .on_click(cx.listener(
                                                                move |paw, _, _, cx| {
                                                                    cx.stop_propagation();
                                                                    if !probe_busy {
                                                                        paw.error = paw
                                                                            .desktop
                                                                            .as_ref()
                                                                            .and_then(|desktop| {
                                                                                desktop
                                                                                    .probe_proxy(
                                                                                        epoch,
                                                                                        target
                                                                                            .clone(
                                                                                            ),
                                                                                        &member_probe_value,
                                                                                    )
                                                                                    .err()
                                                                                    .map(|e| {
                                                                                        e.to_string(
                                                                                        )
                                                                                    })
                                                                            });
                                                                        cx.notify();
                                                                    }
                                                                },
                                                            ));
                                                            el.child(
                                                                div()
                                                                    .mr_2()
                                                                    .flex_shrink_0()
                                                                    .child(test),
                                                            )
                                                        },
                                                    );
                                                route_grid_track().child(tile)
                                            },
                                        ));
                                        row.children(
                                            (pair.len()..columns).map(|_| route_grid_track()),
                                        )
                                    }));
                                if expandable
                                    && query.is_empty()
                                    && !self.preferences.reduce_motion()
                                {
                                    panel.child(
                                        candidates.with_animation(
                                            SharedString::from(format!("expand:{name}")),
                                            Animation::new(Duration::from_millis(150))
                                                .with_easing(|t| 1. - (1. - t).powi(3)),
                                            |view, delta| view.opacity(0.76 + 0.24 * delta),
                                        ),
                                    )
                                } else {
                                    panel.child(candidates)
                                }
                            }),
                    )
                })
                .collect::<Vec<_>>();
            let probe_settings = || {
                div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(palette.muted))
                        .child(self.locale.message(Message::LatencyTestDescription)),
                )
                .child(Input::new(&self.probe_url).cleanable(true))
                .child(div().text_xs().text_color(rgb(palette.muted)).child(match self.locale {
                    Locale::En => "Comparison is opt-in and tests each eligible node once; unknown or ambiguous nodes are omitted. Node health probes may change an automatic route’s effective choice.",
                    Locale::ZhCn => "比较需手动启动，每个符合条件的节点测试一次；未知或有歧义的节点会被跳过。节点健康检测可能改变自动路由的实际选择。",
                }))
            };
            let viewport = window.viewport_size();
            let jump_menu = if viewport.width < px(820.) {
                Some(proxy_group_navigation::compact_slot(
                    palette,
                    self.locale,
                    group_anchors,
                ))
            } else {
                if !group_anchors.is_empty() {
                    *navigator = Some(proxy_group_navigation::rail(
                        palette,
                        self.locale,
                        viewport.height,
                        group_anchors,
                    ));
                }
                None
            };
            let toolbar = self.proxy_toolbar_tools(
                ownership_available.then_some(inventory.providers.len()), cx,
            ).children(jump_menu);
            let compact_tools = if viewport.width < px(680.) {
                Some(toolbar)
            } else {
                *header_tools = Some(toolbar);
                None
            };
            let search_bar = (self.proxy_search_open || !query.is_empty())
                .then(|| self.proxy_search_row(count, !query.is_empty(), cx));
            if compact_tools.is_some() || search_bar.is_some() || sticky_bar.is_some() {
                tools.toolbar = Some(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .children(compact_tools)
                        .children(search_bar)
                        .children(sticky_bar)
                        .into_any_element(),
                );
            }
            let page = div()
                .flex()
                .flex_col()
                .gap_3()
                .when_some(self.snapshot.refreshing_provider.as_ref(), |page, name| {
                    page.child(div().text_sm().text_color(rgb(palette.muted)).child(format!(
                        "{} {name}",
                        self.locale.message(Message::ProviderRefreshing),
                    )))
                })
                .when(self.snapshot.inventory_stale || inventory.provider_error.is_some(), |page| {
                    page.child(div().text_sm().text_color(rgb(palette.muted)).child(
                        match (self.snapshot.inventory_stale, self.locale) {
                            (true, Locale::En) => "Route and provider data may be stale; route selection, node tests and provider refresh are disabled.",
                            (true, Locale::ZhCn) => "路线和提供者数据可能已过期；路线选择、节点测试和提供者刷新已停用。",
                            (false, Locale::En) => "Provider data unavailable; node tests and provider refresh are disabled. Routes remain available.",
                            (false, Locale::ZhCn) => "提供者数据不可用；节点测试和提供者刷新已停用。路线仍可使用。",
                        },
                    ))
                })
                .when(self.proxy_probe_settings_open, |page| page.child(probe_settings()));
            return if matches!(pattern, page_search::Pattern::Invalid) {
                page.child(page_search::invalid_message(self.locale, palette))
            } else if self.snapshot.apply_pending() {
                page.child(proxy_apply_pending(palette, self.locale))
            } else if proxy_direct_active(&self.snapshot) {
                page.child(direct_proxy_explanation(palette, self.locale))
            } else if groups.is_empty()
                && self.snapshot.mode == Some(meow_paw::engine::controller::RoutingMode::Direct)
            {
                let (art, title, detail) = if self.snapshot.inventory_stale {
                    (
                        EmptyArt::Unavailable,
                        Message::OverviewRouteUnavailable,
                        Message::ProxyRoutesRetry,
                    )
                } else {
                    (
                        EmptyArt::Waiting,
                        Message::ProxyRoutesWaiting,
                        Message::ProxyRoutesWaitingDetail,
                    )
                };
                page.child(empty_state::themed_panel(
                    palette,
                    art,
                    self.locale.message(title),
                    self.locale.message(detail),
                ))
            } else if groups.is_empty() {
                page.child(empty_state::themed_panel(
                    palette,
                    EmptyArt::NoMatches,
                    self.locale.message(Message::NoMatchingGroups),
                    self.locale.message(Message::TryAnotherRoute),
                ))
            } else {
                page.children(groups)
            };
        }
        let _ = (window, navigator, header_tools, tools);
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if self.snapshot.apply_pending() {
            return proxy_apply_pending(palette, self.locale);
        }
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if proxy_direct_active(&self.snapshot) {
            return direct_proxy_explanation(palette, self.locale);
        }
        let open_profiles = themed_secondary_button(
            palette,
            "proxies-open-profiles",
            self.locale.message(Message::OpenProfiles),
        )
        .on_click(cx.listener(|paw, _, _, cx| {
            paw.navigate_to(Page::Profiles);
            paw.load_subscription_metadata(cx);
            cx.notify();
        }))
        .into_any_element();
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if let Some((title, detail)) = proxy_missing_inventory_messages(&self.snapshot) {
            let action = if title == Message::ProxyRoutesWaiting {
                open_profiles
            } else {
                themed_secondary_button(
                    palette,
                    "proxies-open-logs",
                    self.locale.message(Message::OpenLogs),
                )
                .on_click(cx.listener(|paw, _, _, cx| {
                    paw.navigate_to(Page::Logs);
                    cx.notify();
                }))
                .into_any_element()
            };
            return empty_state::centered_panel(
                palette,
                if title == Message::ProxyRoutesWaiting {
                    EmptyArt::Waiting
                } else {
                    EmptyArt::Unavailable
                },
                self.locale.message(title),
                self.locale.message(detail),
                Some(action),
            );
        }
        empty_state::centered_panel(
            palette,
            EmptyArt::NoRoutes,
            self.locale.message(Message::NoProxyGroups),
            self.locale.message(Message::StartToViewGroups),
            Some(open_profiles),
        )
    }
}
