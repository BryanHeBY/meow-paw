use super::{Preferences, io};
use crate::view::Page;

#[derive(Clone, Copy)]
pub(crate) enum PageMove {
    Earlier,
    Later,
    To(Page),
}

fn ordered_pages(saved: &[String]) -> Vec<Page> {
    let mut pages = Vec::with_capacity(Page::ALL.len());
    for page in saved
        .iter()
        .filter_map(|id| Page::from_name(id))
        .chain(Page::ALL)
    {
        if !pages.contains(&page) {
            pages.push(page);
        }
    }
    pages
}

impl Preferences {
    pub(crate) fn sidebar_collapsed(&self) -> bool {
        self.selected.sidebar_collapsed
    }

    pub(crate) fn set_sidebar_collapsed(&mut self, collapsed: bool) -> io::Result<()> {
        self.persist(|next| {
            next.sidebar_collapsed = collapsed;
            Ok(())
        })
    }

    pub(crate) fn ordered_pages(&self) -> Vec<Page> {
        ordered_pages(&self.selected.navigation_order)
    }

    pub(crate) fn reset_navigation_order(&mut self) -> io::Result<()> {
        self.persist(|next| {
            next.navigation_order.clear();
            Ok(())
        })
    }

    pub(crate) fn move_page(&mut self, page: Page, movement: PageMove) -> io::Result<()> {
        self.persist(|next| {
            let mut pages = ordered_pages(&next.navigation_order);
            let position = |page| {
                pages
                    .iter()
                    .position(|&item| item == page)
                    .expect("complete page list")
            };
            let from = position(page);
            let to = match movement {
                PageMove::Earlier => from.saturating_sub(1),
                PageMove::Later => (from + 1).min(pages.len() - 1),
                PageMove::To(target) => position(target),
            };
            pages.remove(from);
            pages.insert(to, page);
            next.navigation_order = if pages.as_slice() == Page::ALL {
                Vec::new()
            } else {
                pages
                    .into_iter()
                    .map(|page| page.cli_name().to_owned())
                    .collect()
            };
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_order_is_complete_and_tracks_concurrent_moves_and_collapse() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("preferences.json");
        std::fs::write(
            &path,
            r#"{"navigation_order":["Logs","logs","removed-page"]}"#,
        )
        .unwrap();
        let mut first = Preferences::open(path.clone()).unwrap();
        let mut second = Preferences::open(path.clone()).unwrap();
        assert!(first.ordered_pages()[0] == Page::Logs);
        first
            .move_page(Page::Settings, PageMove::To(Page::Overview))
            .unwrap();
        second.move_page(Page::Rules, PageMove::Earlier).unwrap();
        first.set_sidebar_collapsed(true).unwrap();
        let mut saved = Preferences::open(path.clone()).unwrap();
        assert!(saved.sidebar_collapsed());
        assert!(
            saved.ordered_pages()
                == [
                    Page::Logs,
                    Page::Settings,
                    Page::Overview,
                    Page::Proxies,
                    Page::Profiles,
                    Page::Rules,
                    Page::Connections,
                    Page::Unlock,
                ]
        );
        saved.reset_navigation_order().unwrap();
        let saved = Preferences::open(path).unwrap();
        assert!(saved.sidebar_collapsed());
        assert!(saved.ordered_pages() == Page::ALL);
    }
}
