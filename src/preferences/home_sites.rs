use super::{Preferences, io};
use meow_paw::unlock::SITE_TARGETS;
use serde::{Deserialize, Serialize};

pub(crate) const MAX_SITES: usize = 64;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct HomeSite {
    pub(crate) name: String,
    pub(crate) url: String,
}

impl HomeSite {
    pub(crate) fn parse(name: &str, url: &str) -> Option<Self> {
        let name = name.trim();
        let parsed = meow_paw::unlock::parse_probe_url(url)?;
        if name.is_empty()
            || name.chars().count() > 80
            || name.chars().any(char::is_control)
            || parsed.as_str().len() > 2048
        {
            return None;
        }
        Some(Self {
            name: name.to_owned(),
            url: parsed.to_string(),
        })
    }
}

fn defaults() -> Vec<HomeSite> {
    SITE_TARGETS
        .iter()
        .map(|site| HomeSite {
            name: site.name.into(),
            url: site.url.into(),
        })
        .collect()
}

impl Preferences {
    pub(crate) fn home_sites(&self) -> Vec<HomeSite> {
        self.selected
            .home_sites
            .as_ref()
            .map_or_else(defaults, |sites| {
                sites
                    .iter()
                    .take(MAX_SITES)
                    .filter_map(|site| HomeSite::parse(&site.name, &site.url))
                    .collect()
            })
    }

    pub(crate) fn set_home_sites(&mut self, sites: Vec<HomeSite>) -> io::Result<()> {
        let mut urls = std::collections::HashSet::new();
        if sites.len() > MAX_SITES
            || sites.iter().any(|site| {
                HomeSite::parse(&site.name, &site.url).as_ref() != Some(site)
                    || !urls.insert(&site.url)
            })
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid website list",
            ));
        }
        self.persist(|next| {
            next.home_sites = (sites != defaults()).then_some(sites);
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn website_edits_persist_order_and_allow_an_empty_list() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("prefs.json");
        let mut prefs = Preferences::open(path.clone()).unwrap();
        assert_eq!(prefs.home_sites().len(), 4);
        let a = HomeSite::parse(" A ", "https://a.invalid").unwrap();
        let b = HomeSite::parse("B", "https://b.invalid/").unwrap();
        let ordered = vec![b.clone(), a.clone()];
        prefs.set_home_sites(ordered.clone()).unwrap();
        assert_eq!(
            Preferences::open(path.clone()).unwrap().home_sites(),
            ordered
        );
        assert!(prefs.set_home_sites(vec![b.clone(), b]).is_err());
        assert!(HomeSite::parse("bad", "https://user:pass@example.invalid").is_none());
        prefs.set_home_sites(vec![]).unwrap();
        assert!(Preferences::open(path).unwrap().home_sites().is_empty());
    }
}
