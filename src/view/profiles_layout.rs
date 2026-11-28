//! Geometry for the Profiles page. Owns no actions or data.
use super::*;

const MIN_CARD: f32 = 310.;
const GAP: f32 = 12.;

pub(super) struct Layout {
    columns: bool,
}

impl Layout {
    pub(super) fn from_viewport(viewport: Pixels, compact: bool) -> Self {
        let available = viewport - home_dashboard::sidebar_width(compact) - px(32.);
        Self {
            columns: available >= px(2. * MIN_CARD + GAP),
        }
    }

    pub(super) fn cards(
        self,
        mut cards: impl Iterator<Item = impl IntoElement>,
    ) -> impl IntoElement {
        let mut grid = div()
            .id("profiles-grid")
            .test_support()
            .flex()
            .flex_col()
            .gap(px(GAP));
        if !self.columns {
            return grid.children(cards);
        }

        while let Some(card) = cards.next() {
            let row = div()
                .flex()
                .min_w_0()
                .items_start()
                .gap(px(GAP))
                .child(div().flex_1().min_w_0().child(card));
            let row = if let Some(next) = cards.next() {
                row.child(div().flex_1().min_w_0().child(next))
            } else {
                // Preserve the same column width for an odd last profile.
                row.child(div().flex_1().min_w_0())
            };
            grid = grid.child(row);
        }
        grid
    }
}
