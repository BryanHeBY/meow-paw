use super::*;
use std::time::Instant;

pub(super) type PendingFilters = HashMap<(PathBuf, String), (Instant, SharedString)>;
pub(super) type PendingTestUrls = HashMap<(PathBuf, String), (Instant, SharedString)>;

impl Paw {
    pub(super) fn restore_group_views(&mut self, profile: Option<&Path>) {
        self.expanded_groups.clear();
        self.proxy_order.clear();
        for tools in self.group_route_tools.values_mut() {
            tools.hide_details = false;
        }
        if let Some(profile) = profile {
            for (group, view) in self.preferences.proxy_group_views(profile) {
                if view.expanded {
                    self.expanded_groups.insert(group.clone());
                }
                if view.order != ProxyOrder::Configured {
                    self.proxy_order.insert(group.clone(), view.order);
                }
                if view.hide_details {
                    self.group_route_tools
                        .entry(group)
                        .or_default()
                        .hide_details = true;
                }
            }
        }
    }

    pub(super) fn remember_group_expansion(&mut self, group: &str, expanded: bool) {
        if let Some(profile) = self.snapshot.profile.as_deref() {
            let _ = self
                .preferences
                .update_proxy_group_view(profile, group, |v| {
                    v.expanded = expanded;
                });
        }
    }

    pub(super) fn remember_group_order(&mut self, group: &str, order: ProxyOrder) {
        if let Some(profile) = self.snapshot.profile.as_deref() {
            let _ = self
                .preferences
                .update_proxy_group_view(profile, group, |v| {
                    v.expanded = true;
                    v.order = order;
                });
        }
    }

    pub(super) fn remember_group_hide_details(&mut self, group: &str, hide_details: bool) {
        if let Some(profile) = self.snapshot.profile.as_deref() {
            let _ = self
                .preferences
                .update_proxy_group_view(profile, group, |v| {
                    v.hide_details = hide_details;
                });
        }
    }

    pub(super) fn saved_group_filter(&self, group: &str) -> SharedString {
        let Some(profile) = self.snapshot.profile.as_deref() else {
            return SharedString::default();
        };
        if let Some((_, value)) = self
            .pending_group_filters
            .get(&(profile.to_owned(), group.to_owned()))
        {
            return value.clone();
        }
        self.preferences
            .proxy_group_filter(profile, group)
            .map(SharedString::from)
            .unwrap_or_default()
    }

    pub(super) fn saved_group_test_url(&self, group: &str) -> SharedString {
        let Some(profile) = self.snapshot.profile.as_deref() else {
            return SharedString::default();
        };
        if let Some((_, value)) = self
            .pending_group_test_urls
            .get(&(profile.to_owned(), group.to_owned()))
        {
            return value.clone();
        }
        self.preferences
            .proxy_group_test_url(profile, group)
            .map(SharedString::from)
            .unwrap_or_default()
    }

    pub(super) fn effective_group_filter(&self, group: &str, cx: &App) -> String {
        self.group_route_tools
            .get(group)
            .and_then(|tools| tools.filter.as_ref())
            .map(|input| input.input.read(cx).value())
            .unwrap_or_else(|| self.saved_group_filter(group))
            .trim()
            .to_lowercase()
    }

    pub(super) fn effective_group_test_url(
        &self,
        group: &str,
        fallback: &SharedString,
        cx: &App,
    ) -> SharedString {
        let value = self
            .group_route_tools
            .get(group)
            .and_then(|tools| tools.url.as_ref())
            .map(|state| state.input.read(cx).value())
            .unwrap_or_else(|| self.saved_group_test_url(group));
        if value.trim().is_empty() {
            self.snapshot
                .inventory
                .as_deref()
                .and_then(|inventory| inventory.groups.get(group))
                .and_then(|route| route.test_url.as_deref())
                .map(str::trim)
                .filter(|url| meow_paw::app::parse_probe_url(url).is_some())
                .map(SharedString::from)
                .unwrap_or_else(|| fallback.clone())
        } else {
            value
        }
    }

    pub(super) fn queue_group_filter(&mut self, group: &str, value: SharedString) {
        if let Some(profile) = self.snapshot.profile.as_ref() {
            self.pending_group_filters
                .insert((profile.clone(), group.to_owned()), (Instant::now(), value));
        }
    }

    pub(super) fn queue_group_test_url(&mut self, group: &str, value: SharedString) {
        if let Some(profile) = self.snapshot.profile.as_ref() {
            self.pending_group_test_urls
                .insert((profile.clone(), group.to_owned()), (Instant::now(), value));
        }
    }

    pub(super) fn flush_group_filters(&mut self, force: bool) {
        let now = Instant::now();
        self.pending_group_filters
            .retain(|(profile, group), (edited, value)| {
                // Avoid syncing the preference file mid-keystroke.
                if !force && now.duration_since(*edited) < Duration::from_millis(250) {
                    return true;
                }
                let _ = self
                    .preferences
                    .update_proxy_group_view(profile, group, |view| {
                        view.filter = value.to_string();
                    });
                false
            });
        self.pending_group_test_urls
            .retain(|(profile, group), (edited, value)| {
                if !force && now.duration_since(*edited) < Duration::from_millis(250) {
                    return true;
                }
                let _ = self
                    .preferences
                    .update_proxy_group_view(profile, group, |view| {
                        view.test_url = value.trim().to_owned();
                    });
                false
            });
    }
}
