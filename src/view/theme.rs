use super::*;
use gpui_kit::base::{ReduceMotionPreference, set_reduce_motion_preference};
use gpui_kit::component::{Theme, ThemeMode};

pub(super) fn ui_font_fallbacks() -> FontFallbacks {
    #[cfg(target_os = "macos")]
    let list = ["PingFang SC", "Hiragino Sans GB", "Apple Color Emoji"];
    #[cfg(windows)]
    let list = ["Microsoft YaHei UI", "Microsoft YaHei", "Segoe UI Emoji"];
    #[cfg(not(any(target_os = "macos", windows)))]
    let list = [
        "Noto Sans CJK SC",
        "Source Han Sans CN",
        "WenQuanYi Micro Hei",
        "WenQuanYi Zen Hei",
        "Noto Sans",
        "DejaVu Sans",
        "Noto Color Emoji",
    ];
    FontFallbacks::from_fonts(list.into_iter().map(str::to_owned).collect())
}

fn pick_installed_font(
    cx: &App,
    candidates: &[&'static str],
    fallback: &'static str,
) -> SharedString {
    let available = cx.text_system().all_font_names();
    for candidate in candidates {
        if available.iter().any(|name| name == candidate) {
            return SharedString::from(*candidate);
        }
    }
    SharedString::from(fallback)
}

fn select_ui_font(cx: &App) -> SharedString {
    #[cfg(target_os = "macos")]
    {
        let _ = cx;
        SharedString::from(".SystemUIFont")
    }
    #[cfg(windows)]
    {
        pick_installed_font(
            cx,
            &["Segoe UI", "Microsoft YaHei UI", "Microsoft YaHei"],
            "Segoe UI",
        )
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        pick_installed_font(
            cx,
            &[
                "Inter",
                "Adwaita Sans",
                "Noto Sans",
                "Noto Sans CJK SC",
                "Source Han Sans CN",
                "Ubuntu",
                "Cantarell",
                "DejaVu Sans",
            ],
            ".SystemUIFont",
        )
    }
}

fn select_mono_font(cx: &App) -> SharedString {
    #[cfg(target_os = "macos")]
    {
        pick_installed_font(cx, &["SF Mono", "Menlo", "Monaco"], "Menlo")
    }
    #[cfg(windows)]
    {
        pick_installed_font(
            cx,
            &["Cascadia Mono", "Consolas", "Courier New"],
            "Consolas",
        )
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        pick_installed_font(
            cx,
            &[
                "JetBrains Mono",
                "Noto Sans Mono",
                "IBM Plex Mono",
                "Adwaita Mono",
                "DejaVu Sans Mono",
            ],
            "DejaVu Sans Mono",
        )
    }
}

pub(super) fn sync_motion(reduce: bool, cx: &mut App) {
    let preference = if reduce {
        ReduceMotionPreference::Reduce
    } else {
        ReduceMotionPreference::System
    };
    set_reduce_motion_preference(preference, cx);
}

impl Paw {
    pub(super) fn bind_window_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.system_appearance = window.appearance();
        self.apply_theme(cx);
        cx.observe_window_appearance(window, |paw, window, cx| {
            let before = paw.chrome_palette();
            paw.system_appearance = window.appearance();
            if paw.chrome_palette() != before {
                paw.apply_theme(cx);
            }
        })
        .detach();
    }

    pub fn set_dark_preview(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.dark_preview != enabled {
            self.dark_preview = enabled;
            self.apply_theme(cx);
        }
    }

    pub(super) fn chrome_palette(&self) -> Palette {
        let dark = match self.preferences.theme_mode() {
            ThemePreference::System => ThemeMode::from(self.system_appearance).is_dark(),
            ThemePreference::Dark => true,
            ThemePreference::Light => false,
        };
        if self.dark_preview || dark {
            DARK
        } else {
            LIGHT
        }
    }

    fn select_theme(&mut self, mode: ThemePreference, cx: &mut Context<Self>) {
        if self.dark_preview || self.preferences.theme_mode() == mode {
            return;
        }
        self.theme_save_failed = self.preferences.set_theme_mode(mode).is_err();
        if self.theme_save_failed {
            cx.notify();
        } else {
            self.apply_theme(cx);
        }
    }

    pub(super) fn apply_theme(&self, cx: &mut Context<Self>) {
        let p = self.chrome_palette();
        Theme::change(
            if p == DARK {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            None,
            cx,
        );
        let ui_font = select_ui_font(cx);
        let mono_font = select_mono_font(cx);
        Theme::update(cx, |theme| {
            theme.font_family = ui_font;
            theme.mono_font_family = mono_font;
            theme.background = rgb(p.surface).into();
            theme.foreground = rgb(p.text).into();
            theme.muted = rgb(p.chrome).into();
            theme.muted_foreground = rgb(p.muted).into();
            theme.border = rgb(p.line).into();
            theme.input = rgb(p.line).into();
            theme.ring = rgb(p.focus).into();
            let accent = rgb(p.accent);
            let text = rgb(p.text);
            theme.primary = accent.into();
            theme.primary_hover = accent.blend(text.alpha(0.08)).into();
            theme.primary_active = accent.blend(text.alpha(0.16)).into();
            theme.primary_foreground = rgb(p.on_accent).into();
            theme.accent = rgb(p.accent_fill).into();
            theme.accent_foreground = rgb(p.accent).into();
            theme.secondary = rgb(p.chrome).into();
            theme.secondary_foreground = rgb(p.text).into();
            theme.popover = rgb(p.surface).into();
            theme.popover_foreground = rgb(p.text).into();
            theme.colors.list = rgb(p.surface).into();
            theme.list_hover = rgb(p.hover).into();
            theme.list_active = rgb(p.accent_fill).into();
            theme.link = rgb(p.accent).into();
            theme.button = rgb(p.surface).into();
            theme.button_foreground = rgb(p.text).into();
            theme.button_hover = rgb(p.hover).into();
            theme.button_active = rgb(p.accent_fill).into();
            theme.button_primary = theme.primary;
            theme.button_primary_hover = theme.primary_hover;
            theme.button_primary_active = theme.primary_active;
            theme.button_primary_foreground = theme.primary_foreground;
            theme.switch = rgb(p.switch_off).into();
            theme.switch_thumb = rgb(p.switch_thumb).into();
            theme.danger = rgb(p.error).into();
            theme.success = rgb(p.good).into();
            theme.warning = rgb(p.warn).into();
            theme.info = rgb(p.down).into();
            theme.scrollbar = rgb(p.canvas).into();
            theme.scrollbar_thumb = rgb(p.line).into();
            theme.scrollbar_thumb_hover = rgb(p.muted).into();
            theme.overlay = if p == DARK {
                rgba(0x0000_0099).into()
            } else {
                rgba(0x0f17_2a52).into()
            };
            theme.radius = px(6.);
            theme.radius_lg = px(12.);
        });
        cx.notify();
    }

    pub(super) fn theme_settings(&self, cx: &mut Context<Self>) -> Div {
        let palette = self.chrome_palette();
        let title = self.locale.message(Message::Theme);
        let options = [
            (ThemePreference::System, Message::LanguageSystem),
            (ThemePreference::Light, Message::ThemeLight),
            (ThemePreference::Dark, Message::ThemeDark),
        ];
        let effective = if self.dark_preview {
            ThemePreference::Dark
        } else {
            self.preferences.theme_mode()
        };
        div()
            .mx_4()
            .py_3()
            .border_t_1()
            .border_color(rgb(palette.divider))
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child(title),
                    )
                    .child(
                        segmented_trough(palette)
                            .id("theme-options")
                            .role(Role::Group)
                            .aria_label(title)
                            .flex_shrink_0()
                            .children(options.into_iter().enumerate().map(
                                |(index, (mode, message))| {
                                    let selected = mode == effective;
                                    let label = self.locale.message(message);
                                    segmented_item(
                                        palette,
                                        ("theme-choice", index),
                                        label,
                                        selected,
                                        self.dark_preview,
                                    )
                                    .track_focus(&self.theme_choice_focus[index])
                                    .on_click(cx.listener(
                                        move |paw, _, window, cx| {
                                            paw.theme_choice_focus[index].focus(window, cx);
                                            paw.select_theme(mode, cx);
                                        },
                                    ))
                                },
                            )),
                    ),
            )
            .when(self.dark_preview, |row| {
                row.child(typography::caption(
                    palette,
                    self.locale.message(Message::ThemePreviewOverride),
                ))
            })
            .when(self.theme_save_failed, |row| {
                row.child(
                    div()
                        .text_sm()
                        .text_color(rgb(palette.error))
                        .child(self.locale.message(Message::ThemeSaveFailed)),
                )
            })
    }
}

#[cfg(all(test, feature = "visual-test"))]
mod tests {
    use super::{DARK, LIGHT, Locale, Page, Preferences, Theme, ThemeMode, ThemePreference, open};
    use gpui_kit::{Hsla, TestAppContext, px, rgb, size, test::TestWindowExt};
    use std::{cell::RefCell, rc::Rc};
    extern crate gpui_kit as gpui;

    #[gpui_kit::test]
    fn enabled_primary_action_paints_an_opaque_background_in_both_themes(cx: &mut TestAppContext) {
        use gpui_kit::{AppContext, Context, IntoElement, Render, Window};

        struct PrimaryAction;
        impl Render for PrimaryAction {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                super::subscription_button("primary-paint", "Apply", true, cx)
                    .on_click(|_, _, _| {})
            }
        }

        cx.update(gpui_kit::init);
        for dark in [false, true] {
            let (_, ui) = cx.add_window_view(move |window, cx| {
                let paw = open(
                    None,
                    None,
                    (Page::Overview, Locale::En),
                    false,
                    (Preferences::default(), None),
                    window,
                    cx,
                );
                paw.update(cx, |paw, cx| paw.set_dark_preview(dark, cx));
                let action = cx.new(|_| PrimaryAction);
                gpui_kit::base::Root::new(action, window, cx)
            });
            ui.simulate_mouse_move(gpui_kit::point(px(10.), px(80.)), None, Default::default());
            ui.update(|window, cx| {
                window.render_frame(cx);
                let rect = window
                    .find("primary-paint")
                    .bounds()
                    .scale(window.scale_factor());
                let p = if dark { DARK } else { LIGHT };
                let expected = Hsla::from(rgb(p.accent)).into();
                assert!(
                    window
                        .painted_quads()
                        .iter()
                        .any(|quad| quad.bounds == rect && quad.background == expected),
                    "enabled primary action did not paint the opaque accent in theme dark={dark}"
                );
            });
        }
    }

    #[gpui_kit::test]
    fn settings_choices_update_paw_widgets_and_preview_without_changing_saved_choice(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui_kit::init);
        let holder = Rc::new(RefCell::new(None));
        let capture = holder.clone();
        let (_, ui) = cx.add_window_view(move |window, cx| {
            let paw = open(
                None,
                None,
                (Page::Settings, Locale::En),
                false,
                (Preferences::default(), None),
                window,
                cx,
            );
            *capture.borrow_mut() = Some(paw.clone());
            gpui_kit::base::Root::new(paw, window, cx)
        });
        let paw = holder.borrow_mut().take().unwrap();
        ui.simulate_resize(size(px(1120.), px(900.)));
        ui.update(|window, cx| {
            window.activate_window();
            for (index, mode, palette) in [
                (2, ThemePreference::Dark, DARK),
                (1, ThemePreference::Light, LIGHT),
            ] {
                window.render_frame(cx);
                window.click(("theme-choice", index as usize), cx);
                assert_eq!(paw.read(cx).preferences.theme_mode(), mode);
                assert!(paw.read(cx).chrome_palette() == palette);
                let theme = Theme::global(cx);
                assert_eq!(theme.popover, Hsla::from(rgb(palette.surface)));
                assert_eq!(theme.foreground, Hsla::from(rgb(palette.text)));
                let accent = rgb(palette.accent);
                let text = rgb(palette.text);
                assert_eq!(
                    theme.tokens.button_primary_active.background,
                    Hsla::from(accent.blend(text.alpha(0.16))).into()
                );
                assert_eq!(
                    theme.tokens.button_primary_hover.background,
                    Hsla::from(accent.blend(text.alpha(0.08))).into()
                );
                assert_eq!(
                    theme.tokens.switch.background,
                    Hsla::from(rgb(palette.switch_off)).into()
                );
                assert_eq!(
                    theme.tokens.switch_thumb.background,
                    Hsla::from(rgb(palette.switch_thumb)).into()
                );
            }
            paw.update(cx, |paw, cx| paw.set_dark_preview(true, cx));
            assert_eq!(
                paw.read(cx).preferences.theme_mode(),
                ThemePreference::Light
            );
            assert!(Theme::global(cx).mode.is_dark());
            paw.update(cx, |paw, cx| paw.set_dark_preview(false, cx));
            window.render_frame(cx);
            window.click(("theme-choice", 0_usize), cx);
            assert_eq!(
                paw.read(cx).preferences.theme_mode(),
                ThemePreference::System
            );
            assert_eq!(Theme::global(cx).mode, ThemeMode::from(window.appearance()));
        });
    }
}
