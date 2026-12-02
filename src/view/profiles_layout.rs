//! Geometry for the Profiles page. Owns no actions or data.
use super::*;

mod columns;

use columns::GAP;

const CONTENT_GUTTERS: f32 = 32.;

pub(super) fn card_padding<T: Styled>(card: T) -> T {
    card.px_3().py(px(10.))
}

pub(super) fn card_action(palette: Palette, label: &'static str) -> Div {
    div()
        .pt_1()
        .text_size(px(13.))
        .line_height(px(18.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(palette.accent))
        .child(SharedString::from(label).test_text(label))
}

pub(super) fn toolbar() -> Div {
    div().flex().flex_col().gap_2()
}

pub(super) fn profile_card(palette: Palette, marker: u32) -> Div {
    let highlighted = marker != palette.line;
    card_surface(palette)
        .when(highlighted, |card| {
            card.border_l(px(3.)).border_color(rgb(marker))
        })
        .min_w_0()
        .flex()
        .flex_col()
}

pub(super) fn metadata_row(palette: Palette, icon: UiIcon, label: impl Into<SharedString>) -> Div {
    let label = label.into();
    div()
        .min_w_0()
        .flex()
        .items_center()
        .gap_2()
        .text_size(px(13.))
        .line_height(px(18.))
        .text_color(rgb(palette.muted))
        .child(line_icon(icon, palette.muted, 13.))
        .child(
            div()
                .min_w_0()
                .line_clamp(2)
                .text_ellipsis()
                .child(label.clone().test_text(label)),
        )
}

pub(super) struct Layout {
    columns: usize,
}

impl Layout {
    pub(super) fn from_viewport(viewport: Pixels, sidebar: SidebarLayout) -> Self {
        let available = (viewport - sidebar.width()).as_f32() - CONTENT_GUTTERS;
        let columns = columns::for_content_width(available);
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
                .items_start()
                .min_w_0()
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
    fn profile_grid_tracks_follow_the_workspace_width() {
        for (viewport, columns) in [
            (520., 1),
            (640., 1),
            (661., 1),
            (662., 2),
            (760., 2),
            (840., 2),
            (888., 2),
            (1008., 2),
            (1120., 3),
            (1300., 3),
            (1380., 4),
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
