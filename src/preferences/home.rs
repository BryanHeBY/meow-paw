use super::{Preferences, io};
use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HomeCards {
    #[serde(default = "default_true")]
    pub profile: bool,
    #[serde(default = "default_true")]
    pub route: bool,
    #[serde(default = "default_true")]
    pub network: bool,
    #[serde(default = "default_true")]
    pub mode: bool,
    #[serde(default = "default_true")]
    pub traffic: bool,
    #[serde(default = "default_true")]
    pub engine_info: bool,
    #[serde(default = "default_true")]
    pub system_info: bool,
    #[serde(default = "default_true")]
    pub site_test: bool,
    #[serde(default = "default_true")]
    pub ip_info: bool,
}

impl Default for HomeCards {
    fn default() -> Self {
        Self {
            profile: true,
            route: true,
            network: true,
            mode: true,
            traffic: true,
            engine_info: true,
            system_info: true,
            site_test: true,
            ip_info: true,
        }
    }
}

impl HomeCards {
    pub(super) fn all_visible(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HomeTrafficRange {
    #[default]
    OneMinute,
    FiveMinutes,
    TenMinutes,
}

impl HomeTrafficRange {
    pub const ALL: [Self; 3] = [Self::OneMinute, Self::FiveMinutes, Self::TenMinutes];

    pub(super) fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn seconds(self) -> usize {
        match self {
            Self::OneMinute => 60,
            Self::FiveMinutes => 300,
            Self::TenMinutes => 600,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HomeRouteSort {
    #[default]
    Configured,
    Delay,
    Name,
}

impl HomeRouteSort {
    pub(super) fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn next(self) -> Self {
        match self {
            Self::Configured => Self::Delay,
            Self::Delay => Self::Name,
            Self::Name => Self::Configured,
        }
    }
}

impl Preferences {
    pub(crate) fn home_cards(&self) -> HomeCards {
        self.selected.home_cards
    }

    pub(crate) fn set_home_cards(&mut self, cards: HomeCards) -> io::Result<()> {
        self.persist(|next| {
            next.home_cards = cards;
            Ok(())
        })
    }

    pub(crate) fn smooth_traffic(&self) -> bool {
        self.selected.home_smooth_traffic
    }

    pub(crate) fn set_smooth_traffic(&mut self, smooth: bool) -> io::Result<()> {
        self.persist(|next| {
            next.home_smooth_traffic = smooth;
            Ok(())
        })
    }

    pub(crate) fn home_traffic_range(&self) -> HomeTrafficRange {
        self.selected.home_traffic_range
    }

    pub(crate) fn set_home_traffic_range(&mut self, range: HomeTrafficRange) -> io::Result<()> {
        self.persist(|next| {
            next.home_traffic_range = range;
            Ok(())
        })
    }

    pub(crate) fn home_route_sort(&self) -> HomeRouteSort {
        self.selected.home_route_sort
    }

    pub(crate) fn set_home_route_sort(&mut self, sort: HomeRouteSort) -> io::Result<()> {
        self.persist(|next| {
            next.home_route_sort = sort;
            Ok(())
        })
    }

    pub(crate) fn home_selected_group(&self) -> Option<&str> {
        self.selected.home_selected_group.as_deref()
    }

    pub(crate) fn set_home_selected_group(&mut self, group: Option<&str>) -> io::Result<()> {
        let cleaned = group
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.len() <= 256)
            .map(str::to_owned);
        self.persist(|next| {
            next.home_selected_group = cleaned;
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_preferences_default_round_trip_and_merge_partial_cards() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("preferences.json");
        std::fs::write(&path, r#"{"home_cards":{"traffic":false}}"#).unwrap();

        let mut prefs = Preferences::open(path.clone()).unwrap();
        let cards = prefs.home_cards();
        assert!(cards.profile);
        assert!(cards.route);
        assert!(cards.network);
        assert!(cards.mode);
        assert!(!cards.traffic);
        assert!(cards.engine_info);
        assert!(cards.system_info);
        assert_eq!(prefs.home_traffic_range(), HomeTrafficRange::OneMinute);
        assert_eq!(prefs.home_route_sort(), HomeRouteSort::Configured);

        prefs
            .set_home_traffic_range(HomeTrafficRange::FiveMinutes)
            .unwrap();
        prefs.set_home_route_sort(HomeRouteSort::Delay).unwrap();
        let mut reloaded = Preferences::open(path.clone()).unwrap();
        assert_eq!(reloaded.home_cards(), cards);
        assert_eq!(reloaded.home_traffic_range(), HomeTrafficRange::FiveMinutes);
        assert_eq!(reloaded.home_route_sort(), HomeRouteSort::Delay);

        reloaded.set_home_cards(HomeCards::default()).unwrap();
        reloaded
            .set_home_traffic_range(HomeTrafficRange::OneMinute)
            .unwrap();
        reloaded
            .set_home_route_sort(HomeRouteSort::Configured)
            .unwrap();
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(!raw.contains("home_cards"));
        assert!(!raw.contains("home_traffic_range"));
        assert!(!raw.contains("home_route_sort"));
    }
}
