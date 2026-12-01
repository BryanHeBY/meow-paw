//! Geometry for the Profiles page. Owns no actions or data.
use super::*;

mod columns;

use columns::GAP;

const CONTENT_GUTTERS: f32 = 32.;

pub(super) fn toolbar() -> Div {
    div().px_2().py_1().flex().flex_col().gap_2()
}

pub(super) fn profile_card(palette: Palette, marker: u32) -> Div {
    let marker = if marker == palette.line {
        palette.surface
    } else {
        marker
    };
    div()
        .rounded_lg()
        .bg(rgb(palette.surface))
        .border_l(px(3.))
        .border_color(rgb(marker))
        .min_w_0()
        .px_4()
        .py_2()
        .flex()
        .flex_col()
        .gap_1()
}

pub(super) fn metadata_row(
    palette: Palette,
    icon: &'static str,
    label: impl Into<SharedString>,
) -> Div {
    div()
        .min_w_0()
        .flex()
        .items_center()
        .gap_2()
        .text_xs()
        .text_color(rgb(palette.muted))
        .child(line_icon(icon, palette.muted, 13.))
        .child(div().min_w_0().truncate().child(label.into()))
}

pub(super) fn usage_meter(palette: Palette, used: u64, total: u64) -> Div {
    let fraction = (used.min(total) as f64 / total.max(1) as f64) as f32;
    div()
        .h(px(4.))
        .w_full()
        .rounded_full()
        .bg(rgb(palette.accent_fill))
        .child(
            div()
                .h_full()
                .w(relative(fraction))
                .rounded_full()
                .bg(rgb(palette.accent)),
        )
}

pub(super) struct Layout {
    columns: usize,
}

impl Layout {
    pub(super) fn from_viewport(viewport: Pixels, sidebar: SidebarLayout) -> Self {
        let available = (viewport - sidebar.width()).as_f32() - CONTENT_GUTTERS;
        // A narrow window stays single-column even when the navigation rail
        // collapses; widening it must not take a column back away.
        let columns = if SidebarLayout::for_viewport(viewport) == SidebarLayout::Icons {
            1
        } else {
            columns::for_content_width(available)
        };
        Self { columns }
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
        if self.columns == 1 {
            return grid.children(cards);
        }

        while let Some(card) = cards.next() {
            let mut row = div()
                .flex()
                .min_w_0()
                .items_start()
                .gap(px(GAP))
                .child(div().flex_1().min_w_0().child(card));
            for _ in 1..self.columns {
                // Fill empty slots too so the last row retains the same grid.
                row = row.child(div().flex_1().min_w_0().children(cards.next()));
            }
            grid = grid.child(row);
        }
        grid
    }
}

#[cfg(test)]
mod tests {
    use super::{Layout, SidebarLayout, px};

    #[test]
    fn profile_grid_tracks_follow_the_mvr_content_width() {
        for (viewport, columns) in [
            (640., 1),
            (709., 1),
            (710., 1),
            (747., 1),
            (748., 2),
            (760., 2),
            (1008., 2),
            (1120., 3),
            (1300., 4),
            (1900., 4),
            (2800., 5),
        ] {
            let viewport = px(viewport);
            let rail = SidebarLayout::for_viewport(viewport);
            assert_eq!(Layout::from_viewport(viewport, rail).columns, columns);
        }
    }
    #[test]
    fn widening_profiles_never_removes_columns() {
        let mut last_count = 1;
        for width in 480..=3000 {
            let viewport = px(width as f32);
            let rail = SidebarLayout::for_viewport(viewport);
            let count = Layout::from_viewport(viewport, rail).columns;
            assert!(count >= last_count, "columns regressed at {width}px");
            last_count = count;
        }
    }
}
