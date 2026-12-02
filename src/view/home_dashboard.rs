//! Responsive Home layout. Its controls continue to use the managed session.
use super::*;

const GAP: f32 = 12.;
const MIN_COLUMN: f32 = 344.;
const MIN_SUMMARY_COLUMN: f32 = 264.;
const PAGE_INSET: f32 = 16.;

pub(super) struct Layout {
    columns: bool,
    summary_columns: bool,
}

impl Layout {
    pub(super) fn from_viewport(viewport: Pixels, sidebar: SidebarLayout) -> Self {
        let available = viewport - sidebar.width() - px(PAGE_INSET * 2.);
        Self {
            columns: available >= px(MIN_COLUMN * 2. + GAP),
            summary_columns: available >= px(MIN_SUMMARY_COLUMN * 2. + GAP),
        }
    }

    pub(super) fn is_compact(&self) -> bool {
        !self.columns
    }

    pub(super) fn summary_columns(&self) -> bool {
        self.summary_columns
    }

    pub(super) fn pair_row(
        first: Option<Stateful<Div>>,
        second: Option<Stateful<Div>>,
        columns: bool,
    ) -> Option<Div> {
        match (first, second) {
            (Some(first), Some(second)) => Some(Self::row(first, second, columns)),
            (Some(only), None) | (None, Some(only)) => {
                Some(div().child(only.min_w_0().w_full().test_support()))
            }
            (None, None) => None,
        }
    }

    fn row(first: Stateful<Div>, second: Stateful<Div>, columns: bool) -> Div {
        let column = |body: Stateful<Div>| body.min_w_0().w_full().when(columns, |el| el.flex_1());
        div()
            .flex()
            .gap(px(GAP))
            .when(!columns, |row| row.flex_col())
            .child(column(first).test_support())
            .child(column(second).test_support())
    }
}

pub(super) fn surface(palette: Palette) -> Div {
    card_surface(palette)
}

pub(super) fn card(
    palette: Palette,
    id: &'static str,
    icon: &'static str,
    title: &'static str,
) -> Stateful<Div> {
    card_header(palette, id, icon, title, None)
}

pub(super) fn card_header(
    palette: Palette,
    id: &'static str,
    icon: &'static str,
    title: &'static str,
    action: Option<AnyElement>,
) -> Stateful<Div> {
    surface(palette).id(id).child(
        div()
            .px_4()
            .py(px(10.))
            .border_b_1()
            .border_color(rgb(palette.divider))
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .size(px(30.))
                    .rounded(px(8.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(rgb(palette.accent_fill))
                    .child(line_icon(icon, palette.accent, 16.)),
            )
            .child(
                typography::card_title(palette, title)
                    .when(action.is_some(), |label| label.min_w_0().flex_1()),
            )
            .when_some(action, |header, action| {
                header.child(div().flex_shrink_0().child(action))
            }),
    )
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
pub(super) type Mode = meow_paw::engine::controller::RoutingMode;
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
pub(super) type ModeReceipt = (u64, u64, Mode);

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
pub(super) fn mode_receipt(snapshot: &meow_paw::app::Snapshot) -> Option<ModeReceipt> {
    use meow_paw::app::EngineStatus;
    if !matches!(snapshot.engine, EngineStatus::Running { .. })
        || snapshot.apply_pending()
        || snapshot.inventory_stale
    {
        return None;
    }
    Some((
        snapshot.probe_epoch,
        snapshot.selector_revision,
        snapshot.mode?,
    ))
}

impl Paw {
    pub(super) fn home_mode(&self, _compact: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let palette = self.content_palette();
        let panel = card(
            palette,
            "home-mode-card",
            Page::Rules.icon(),
            self.locale.message(Message::OverviewProxyMode),
        );
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        {
            let receipt = self
                .desktop
                .as_ref()
                .filter(|_| !self.quit_pending())
                .and_then(|_| mode_receipt(&self.snapshot));
            let active = receipt.map(|(_, _, mode)| mode);
            let hints = match active {
                Some(Mode::Rule) => Message::OverviewProxyModeRule,
                Some(Mode::Global) => Message::OverviewProxyModeGlobal,
                Some(Mode::Direct) => Message::OverviewProxyModeDirect,
                None => Message::OverviewProxyModeWaiting,
            };
            let choices = Mode::ALL.into_iter().map(|mode| {
                let (id, label, icon) = match mode {
                    Mode::Rule => ("home-mode-rule", Message::ModeRule, "icons/git-branch.svg"),
                    Mode::Global => ("home-mode-global", Message::ModeGlobal, "icons/globe.svg"),
                    Mode::Direct => (
                        "home-mode-direct",
                        Message::ModeDirect,
                        "icons/arrow-up-right.svg",
                    ),
                };
                let selected = active == Some(mode);
                let label = self.locale.message(label);
                let icon_color = if selected {
                    palette.on_accent
                } else if receipt.is_none() {
                    palette.muted
                } else {
                    palette.accent
                };
                SemanticButton::new(id)
                    .aria_toggled(if selected {
                        gpui_kit::accesskit::Toggled::True
                    } else {
                        gpui_kit::accesskit::Toggled::False
                    })
                    .accessibility_label(label)
                    .disabled(receipt.is_none())
                    .flex_1()
                    .min_w(px(72.))
                    .h(px(34.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(6.))
                    .rounded_md()
                    .px_3()
                    .border_1()
                    .border_color(rgb(if selected {
                        palette.accent
                    } else {
                        palette.divider
                    }))
                    .bg(rgb(if selected {
                        palette.accent
                    } else {
                        palette.canvas
                    }))
                    .text_size(px(13.))
                    .text_color(rgb(if selected {
                        palette.on_accent
                    } else if receipt.is_none() {
                        palette.muted
                    } else {
                        palette.text
                    }))
                    .font_weight(FontWeight::MEDIUM)
                    .child(line_icon(icon, icon_color, 14.))
                    .child(label)
                    .focus_visible(move |style| {
                        style.border_color(rgb(if selected {
                            palette.on_accent
                        } else {
                            palette.focus
                        }))
                    })
                    .when(receipt.is_some() && !selected, |button| {
                        button
                            .cursor_pointer()
                            .hover(move |style| style.bg(rgb(palette.accent_fill)))
                    })
                    .on_click(cx.listener(move |this, event, _, cx| {
                        if matches!(event, ClickEvent::Keyboard(_)) {
                            cx.stop_propagation();
                        }
                        if let Some(receipt) = receipt
                            && receipt.2 != mode
                            && !this.quit_pending()
                            && let Some(desktop) = &this.desktop
                            && mode_receipt(&desktop.snapshot()) == Some(receipt)
                        {
                            this.error = desktop
                                .set_owned_mode(receipt.0, receipt.1, mode)
                                .err()
                                .map(|err| err.to_string());
                            cx.notify();
                        }
                    }))
            });
            panel.child(
                div()
                    .px_4()
                    .py_3()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .when(_compact, |body| body.py_2().gap_1())
                    .child(div().flex().flex_wrap().gap_2().children(choices))
                    .child(
                        div()
                            .bg(rgb(palette.canvas))
                            .rounded_md()
                            .px_3()
                            .py_2()
                            .when(_compact, |hint| hint.py_1())
                            .text_xs()
                            .text_color(rgb(palette.muted))
                            .child(self.locale.message(hints)),
                    ),
            )
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        {
            let _ = cx;
            panel.child(
                div()
                    .px_4()
                    .pb_3()
                    .text_sm()
                    .child(self.locale.message(Message::ProxyDesktopUnsupported)),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Layout, px};
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    use super::{Mode, mode_receipt};

    #[test]
    fn summary_stays_side_by_side_through_the_label_transition() {
        for (width, expected) in [
            (633., false),
            (634., true),
            (640., true),
            (709., true),
            (710., true),
            (747., true),
            (748., true),
            (760., true),
        ] {
            let layout =
                Layout::from_viewport(px(width), super::SidebarLayout::for_viewport(px(width)));
            assert_eq!(layout.summary_columns, expected, "viewport {width}");
            assert!(layout.is_compact(), "viewport {width}");
        }
    }

    #[test]
    fn both_home_grids_only_gain_columns_as_the_window_widens() {
        let mut previous = (false, false);
        for width in 480..=1200 {
            let viewport = px(width as f32);
            let layout =
                Layout::from_viewport(viewport, super::SidebarLayout::for_viewport(viewport));
            assert!(!previous.0 || layout.summary_columns, "summary at {width}");
            assert!(!previous.1 || layout.columns, "status at {width}");
            previous = (layout.summary_columns, layout.columns);
        }
    }

    #[test]
    fn grid_does_not_toggle_at_the_sidebar_breakpoint() {
        for (width, columns) in [
            (640., false),
            (760., false),
            (819., false),
            (820., false),
            (935., false),
            (936., true),
            (1120., true),
        ] {
            assert_eq!(
                Layout::from_viewport(px(width), super::SidebarLayout::for_viewport(px(width)))
                    .columns,
                columns,
                "viewport {width}"
            );
        }
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    #[test]
    fn mode_requires_a_current_running_session() {
        use meow_paw::app::{EngineStatus, Snapshot};

        let mut snapshot = Snapshot::default();
        snapshot.mode = Some(Mode::Rule);
        assert!(mode_receipt(&snapshot).is_none());
        snapshot.engine = EngineStatus::Running { mixed_port: 17890 };
        assert_eq!(mode_receipt(&snapshot), Some((0, 0, Mode::Rule)));

        snapshot.inventory_stale = true;
        assert!(mode_receipt(&snapshot).is_none());
        snapshot.inventory_stale = false;
        snapshot.applying_profile = Some("Apply.yaml".into());
        assert!(mode_receipt(&snapshot).is_none());
        snapshot.applying_profile = None;
        snapshot.probe_epoch = 5;
        snapshot.selector_revision = 7;
        snapshot.mode = Some(Mode::Global);
        assert_eq!(mode_receipt(&snapshot), Some((5, 7, Mode::Global)));
        snapshot.mode = None;
        assert!(mode_receipt(&snapshot).is_none());
    }
}

#[cfg(all(test, feature = "visual-test", target_os = "linux"))]
#[path = "home_dashboard_ui_tests.rs"]
mod ui_tests;
