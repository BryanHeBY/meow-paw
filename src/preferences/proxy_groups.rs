use serde::{Deserialize, Serialize};
#[cfg(any(target_os = "linux", target_os = "macos", windows, test))]
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[cfg(any(target_os = "linux", target_os = "macos", windows, test))]
const GROUP_LIMIT: usize = 64;
#[cfg(any(target_os = "linux", target_os = "macos", windows, test))]
const TEXT_LIMIT: usize = 256;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ProxyOrder {
    #[default]
    Configured,
    Delay,
    Name,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct GroupView {
    pub expanded: bool,
    pub order: ProxyOrder,
    pub filter: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hide_details: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub test_url: String,
}

#[cfg(test)]
impl GroupView {
    pub(crate) fn arrange_members(
        &self,
        members: &mut Vec<(usize, &str)>,
        measured: impl Fn(&str) -> Option<u32>,
    ) {
        let needle = self.filter.to_lowercase();
        members.retain(|(_, name)| needle.is_empty() || name.to_lowercase().contains(&needle));
        match self.order {
            ProxyOrder::Configured => {}
            ProxyOrder::Name => members.sort_by_cached_key(|(_, name)| name.to_lowercase()),
            // Keep equal or missing measurements stable in configured order.
            ProxyOrder::Delay => members.sort_by_cached_key(|(_, name)| {
                let value = measured(name);
                (value.is_none(), value)
            }),
        }
    }
}

// A group name can be reused across unrelated profiles. Key presentation state
// by the confirmed profile path, not the currently staged next-start path.
// Store rows, not a JSON map keyed by paths, to match existing path encoding.
#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct GroupPreferences(Vec<GroupRow>);

#[derive(Clone, Serialize, Deserialize)]
struct GroupRow {
    profile: PathBuf,
    group: String,
    view: GroupView,
}

impl GroupPreferences {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn remove_profile(&mut self, profile: &Path) {
        self.0.retain(|row| row.profile != profile);
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows, test))]
    fn for_profile(&self, profile: &Path) -> BTreeMap<String, GroupView> {
        self.0
            .iter()
            .skip(self.0.len().saturating_sub(GROUP_LIMIT))
            .filter(|row| {
                row.profile == profile
                    && row.group.len() <= TEXT_LIMIT
                    && row.view.filter.len() <= TEXT_LIMIT
            })
            .map(|row| (row.group.clone(), row.view.clone()))
            .collect()
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows, test))]
    fn update(&mut self, profile: &Path, group: &str, update: impl FnOnce(&mut GroupView)) {
        if !profile.is_absolute() || group.is_empty() || group.len() > TEXT_LIMIT {
            return;
        }
        let mut state = self
            .0
            .iter()
            .rfind(|row| row.profile == profile && row.group == group)
            .map_or_else(GroupView::default, |row| row.view.clone());
        update(&mut state);
        let end = state
            .filter
            .floor_char_boundary(TEXT_LIMIT.min(state.filter.len()));
        state.filter.truncate(end);
        let url_end = state
            .test_url
            .floor_char_boundary(TEXT_LIMIT.min(state.test_url.len()));
        state.test_url.truncate(url_end);
        self.0
            .retain(|row| row.profile != profile || row.group != group);
        if state != GroupView::default() {
            self.0.push(GroupRow {
                profile: profile.to_owned(),
                group: group.to_owned(),
                view: state,
            });
        }
        self.0.drain(..self.0.len().saturating_sub(GROUP_LIMIT));
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows, test))]
impl super::Preferences {
    #[cfg(any(target_os = "linux", target_os = "macos", windows, test))]
    pub(crate) fn proxy_columns(&self) -> Option<u8> {
        self.selected
            .proxy_columns
            .filter(|columns| (1..=5).contains(columns))
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows, test))]
    pub(crate) fn set_proxy_columns(&mut self, columns: Option<u8>) -> std::io::Result<()> {
        let clamped = columns.filter(|c| (1..=5).contains(c));
        self.persist(|next| {
            next.proxy_columns = clamped;
            Ok(())
        })
    }

    pub(crate) fn proxy_group_views(&self, profile: &Path) -> BTreeMap<String, GroupView> {
        self.selected.proxy_groups.for_profile(profile)
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    pub(crate) fn proxy_group_filter(&self, profile: &Path, group: &str) -> Option<&str> {
        self.selected
            .proxy_groups
            .0
            .iter()
            .rev()
            .take(GROUP_LIMIT)
            .find(|row| {
                row.profile == profile
                    && row.group == group
                    && row.group.len() <= TEXT_LIMIT
                    && row.view.filter.len() <= TEXT_LIMIT
            })
            .map(|row| row.view.filter.as_str())
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    pub(crate) fn proxy_group_test_url(&self, profile: &Path, group: &str) -> Option<&str> {
        self.selected
            .proxy_groups
            .0
            .iter()
            .rev()
            .take(GROUP_LIMIT)
            .find(|row| {
                row.profile == profile
                    && row.group == group
                    && row.group.len() <= TEXT_LIMIT
                    && row.view.test_url.len() <= TEXT_LIMIT
            })
            .map(|row| row.view.test_url.as_str())
            .filter(|url| !url.is_empty())
    }

    pub(crate) fn update_proxy_group_view(
        &mut self,
        profile: &Path,
        group: &str,
        update: impl FnOnce(&mut GroupView),
    ) -> std::io::Result<()> {
        self.persist(|next| {
            next.proxy_groups.update(profile, group, update);
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrangement_applies_unicode_filter_and_preserves_configured_route_identity() {
        let candidates = vec![(0, "Ω-Z"), (1, "excluded"), (2, "ω-A"), (3, "ω-B")];
        let mut view = GroupView {
            filter: "Ω".into(),
            ..GroupView::default()
        };
        let arrange = |view: &GroupView| {
            let mut members = candidates.clone();
            view.arrange_members(&mut members, |name| match name {
                "ω-A" | "ω-B" => Some(42),
                _ => None,
            });
            members
                .into_iter()
                .map(|(index, _)| index)
                .collect::<Vec<_>>()
        };
        assert_eq!(arrange(&view), [0, 2, 3]);
        view.order = ProxyOrder::Delay;
        assert_eq!(arrange(&view), [2, 3, 0]);
        view.order = ProxyOrder::Name;
        assert_eq!(arrange(&view), [2, 3, 0]);
    }

    #[test]
    fn group_views_round_trip_without_leaking_across_profiles_or_writers() {
        use crate::preferences::Preferences;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("preferences.json");
        let first = dir.path().join("first.yaml");
        let second = dir.path().join("second.yaml");
        let mut a = Preferences::open(file.clone()).unwrap();
        let mut b = Preferences::open(file.clone()).unwrap();
        a.update_proxy_group_view(&first, "Shared", |v| v.expanded = true)
            .unwrap();
        b.update_proxy_group_view(&first, "Shared", |v| v.order = ProxyOrder::Name)
            .unwrap();
        a.update_proxy_group_view(&second, "Shared", |v| v.filter = "日本".into())
            .unwrap();
        let mut reopened = Preferences::open(file.clone()).unwrap();
        assert_eq!(
            reopened.proxy_group_views(&first)["Shared"],
            GroupView {
                expanded: true,
                order: ProxyOrder::Name,
                filter: String::new(),
                ..GroupView::default()
            }
        );
        assert_eq!(reopened.proxy_group_views(&second)["Shared"].filter, "日本");
        reopened
            .update_proxy_group_view(&second, "Shared", |v| {
                v.hide_details = true;
                v.test_url = "https://example.invalid/204".into();
            })
            .unwrap();
        reopened.set_proxy_columns(Some(4)).unwrap();
        let reopened_again = Preferences::open(file.clone()).unwrap();
        assert_eq!(reopened_again.proxy_columns(), Some(4));
        assert!(reopened_again.proxy_group_views(&second)["Shared"].hide_details);
        assert_eq!(
            reopened_again.proxy_group_views(&second)["Shared"].test_url,
            "https://example.invalid/204"
        );
        reopened.set_proxy_columns(None).unwrap();
        assert_eq!(
            Preferences::open(file.clone()).unwrap().proxy_columns(),
            None
        );
        reopened.forget_profile(&first).unwrap();
        assert!(
            Preferences::open(file)
                .unwrap()
                .proxy_group_views(&first)
                .is_empty()
        );
    }

    #[test]
    fn limits_group_rows_and_keeps_valid_utf8() {
        let dir = tempfile::tempdir().unwrap();
        let profile = dir.path().join("profile.yaml");
        let mut preferences = GroupPreferences::default();
        for n in 0..70 {
            preferences.update(&profile, &format!("G{n}"), |v| v.filter = "日".repeat(100));
        }
        let groups = preferences.for_profile(&profile);
        assert_eq!(groups.len(), GROUP_LIMIT);
        assert!(!groups.contains_key("G0"));
        assert_eq!(groups["G69"].filter, "日".repeat(85));
    }
}
