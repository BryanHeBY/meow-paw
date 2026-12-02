//! Settings rows keep descriptions independent of the control widths.
use super::*;

pub(super) struct SettingRow {
    palette: Palette,
    title: AnyElement,
    status: Option<AnyElement>,
    description: Option<AnyElement>,
    actions: Vec<AnyElement>,
}

impl FluentBuilder for SettingRow {}

impl SettingRow {
    pub(super) fn new(palette: Palette, title: impl IntoElement) -> Self {
        Self {
            palette,
            title: title.into_any_element(),
            status: None,
            description: None,
            actions: Vec::new(),
        }
    }

    pub(super) fn status(mut self, status: impl IntoElement) -> Self {
        self.status = Some(status.into_any_element());
        self
    }

    pub(super) fn describe(mut self, description: impl IntoElement) -> Self {
        self.description = Some(description.into_any_element());
        self
    }

    pub(super) fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    pub(super) fn into_div(self) -> Div {
        let Self {
            palette,
            title,
            status,
            description,
            actions,
        } = self;
        let heading = controls::row()
            .min_w_0()
            .max_w_full()
            .flex_basis(px(120.))
            .flex_grow(1.)
            .flex_wrap()
            .child(
                div()
                    .min_w_0()
                    .max_w_full()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .child(title),
            )
            .children(status.map(|status| div().min_w_0().max_w_full().child(status)));
        div()
            .mx_3()
            .min_h(px(42.))
            .py_2()
            .border_t_1()
            .border_color(rgb(palette.divider))
            .flex()
            .flex_col()
            .justify_center()
            .gap_1()
            .child(
                controls::row()
                    .flex_wrap()
                    .justify_between()
                    .child(heading)
                    .when(!actions.is_empty(), |row| {
                        row.child(
                            controls::row()
                                .min_w_0()
                                .max_w_full()
                                .flex_wrap()
                                .justify_end()
                                .children(
                                    actions
                                        .into_iter()
                                        .map(|action| div().min_w_0().max_w_full().child(action)),
                                ),
                        )
                    }),
            )
            .when_some(description, |row, detail| {
                row.child(
                    div()
                        .w_full()
                        .min_w_0()
                        .text_xs()
                        .text_color(rgb(palette.muted))
                        .child(detail),
                )
            })
    }
}

#[cfg(all(test, feature = "visual-test", target_os = "linux"))]
mod tests {
    use super::{DARK, LIGHT, Palette, SettingRow, compact_chip, controls, div};
    use gpui_kit::{
        AppContext, Context, InteractiveElement, ParentElement, Render, Styled, TestAppContext,
        Window, base::TestSupportExt as _, px, size, test::TestWindowExt,
    };
    use meow_paw::i18n::Locale;

    extern crate gpui_kit as gpui;

    struct Fixture {
        palette: Palette,
        locale: Locale,
        status: bool,
        action_count: usize,
    }

    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
            let (title, help, status, actions) = match self.locale {
                Locale::En => (
                    "A long custom runtime setting",
                    "Keep this explanatory text readable regardless of the number of controls or whether a status is present. ",
                    "Available",
                    ["Review changes", "Save configuration", "Restore defaults"],
                ),
                Locale::ZhCn => (
                    "用于验证换行和边界的很长的自定义设置标题",
                    "这些完整的说明文字应始终占用设置行的可用宽度，即使有多个操作或显示状态也不能被挤成一列。",
                    "可用",
                    ["检查配置内容", "保存配置到磁盘", "恢复系统默认设置"],
                ),
            };
            let mut row = SettingRow::new(
                self.palette,
                div()
                    .id("long-setting-title")
                    .test_support()
                    .child(title.repeat(2)),
            )
            .describe(
                div()
                    .id("long-setting-help")
                    .test_support()
                    .w_full()
                    .child(help.repeat(5)),
            );
            if self.status {
                row = row.status(div().id("long-setting-status").test_support().child(
                    compact_chip(status, self.palette.good, self.palette.good_fill),
                ));
            }
            for (index, action) in actions.into_iter().take(self.action_count).enumerate() {
                row = row.action(controls::secondary(
                    self.palette,
                    ("long-setting-action", index),
                    action,
                ));
            }
            row.into_div().id("long-setting-row").test_support()
        }
    }

    #[gpui_kit::test]
    fn long_translated_rows_keep_full_width_help_and_wrap_optional_controls(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui_kit::init);
        for (locale, palette) in [(Locale::En, LIGHT), (Locale::ZhCn, DARK)] {
            for (status, action_count) in [(false, 0), (true, 0), (false, 1), (true, 1), (true, 3)]
            {
                let (_, ui) = cx.add_window_view(move |window, cx| {
                    let fixture = cx.new(|_| Fixture {
                        locale,
                        palette,
                        status,
                        action_count,
                    });
                    gpui_kit::base::Root::new(fixture, window, cx)
                });
                for width in [240., 410., 800.] {
                    ui.simulate_resize(size(px(width), px(650.)));
                    ui.update(|window, cx| {
                        window.activate_window();
                        window.render_frame(cx);
                        let root = window.find("long-setting-row").bounds();
                        let title = window.find("long-setting-title").bounds();
                        let help = window.find("long-setting-help").bounds();
                        assert!(title.size.width >= px(116.), "{locale:?} {width} {title:?}");
                        assert!(title.right() <= root.right() && title.bottom() <= help.top());
                        assert_eq!(help.left(), root.left());
                        assert_eq!(help.right(), root.right());
                        assert!(help.size.height > px(28.));
                        assert_eq!(window.try_find("long-setting-status").is_some(), status);
                        let mut seen: Vec<gpui::Bounds<gpui::Pixels>> = Vec::new();
                        for index in 0..action_count {
                            let action = window.find(("long-setting-action", index)).bounds();
                            assert_eq!(action.size.height, controls::HEIGHT);
                            assert!(
                                action.left() >= root.left() && action.right() <= root.right(),
                                "{locale:?} {width} {action:?} outside {root:?}"
                            );
                            assert!(action.bottom() <= help.top());
                            for previous in &seen {
                                assert!(
                                    action.top() >= previous.bottom()
                                        || action.left() >= previous.right()
                                );
                            }
                            seen.push(action);
                        }
                    });
                }
            }
        }
    }
}
