//! Home's route previews and current route actions.
use super::*;
#[cfg(any(target_os = "linux", windows))]
use home_dashboard::ModeReceipt;
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
use home_dashboard::{Mode, mode_receipt};
#[cfg(any(target_os = "linux", windows))]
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

#[cfg(any(target_os = "linux", windows))]
#[derive(Clone)]
struct HomeAuthority {
    mode: ModeReceipt,
    profile: PathBuf,
}

#[cfg(any(target_os = "linux", windows))]
#[derive(Clone)]
pub(super) struct LocateRoute {
    pub selection: Selection,
    home: Option<HomeAuthority>,
}

#[cfg(any(target_os = "linux", windows))]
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

#[cfg(any(target_os = "linux", windows))]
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

#[cfg(any(target_os = "linux", windows))]
fn route_matches_filters(
    selection: &Selection,
    query: &page_search::Pattern,
    group_filter: &str,
) -> bool {
    (query.matches(&selection.group) || query.matches(&selection.member))
        && route_matches(&selection.member, group_filter)
}

#[cfg(any(target_os = "linux", windows))]
fn route_text(label: String) -> Div {
    div()
        .min_w_0()
        .overflow_hidden()
        .truncate()
        .child(label.clone().test_text(label))
}

impl Paw {
    pub(super) fn overview_route(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let palette = self.content_palette();
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        let (detail, preview) = {
            let (detail, selections, excess) = if mode_receipt(&self.snapshot).is_some() {
                overview_route_summary(self.snapshot.mode, self.snapshot.inventory.as_deref())
            } else {
                (Message::OverviewRouteUnavailable, Vec::new(), 0)
            };
            let mut preview = div().min_w_0();
            if selections.is_empty() {
                preview = preview.child("—");
            } else {
                for selection in selections {
                    #[cfg(any(target_os = "linux", windows))]
                    let row = self.home_route_preview(selection, cx);
                    #[cfg(target_os = "macos")]
                    let row = div()
                        .min_w_0()
                        .py_1()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(line_icon("icons/git-branch.svg", palette.muted, 14.))
                        .child(div().min_w_0().truncate().child(selection.text()));
                    preview = preview.child(row);
                }
                if excess > 0 {
                    preview = preview.child(self.locale.overview_route_excess(excess));
                }
            }
            (detail, preview)
        };
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        let (detail, preview) = (Message::OverviewRouteUnavailable, div().child("—"));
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
        #[cfg(target_os = "macos")]
        let live_actions = self.macos_proxy_routes(cx);
        home_dashboard::card_header(
            palette,
            "home-route-card",
            Page::Proxies.icon(),
            self.locale.message(Message::OverviewCurrentRoute),
            Some(proxies.into_any_element()),
        )
        .child(
            div()
                .id("home-route-detail")
                .test_support()
                .mx_4()
                .min_h(px(60.))
                .py_3()
                .border_t_1()
                .border_color(rgb(palette.line))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .child(self.locale.message(detail)),
                )
                .child(
                    div()
                        .mt_1()
                        .text_xs()
                        .text_color(rgb(palette.muted))
                        .child(preview),
                )
                .when_some(
                    {
                        #[cfg(target_os = "macos")]
                        {
                            live_actions
                        }
                        #[cfg(not(target_os = "macos"))]
                        {
                            None::<Div>
                        }
                    },
                    |body, actions| {
                        body.child(
                            actions
                                .text_color(rgb(palette.text))
                                .bg(rgb(palette.surface)),
                        )
                    },
                ),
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
