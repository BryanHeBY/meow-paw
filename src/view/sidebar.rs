use super::*;
use crate::preferences::PageMove;
use gpui_kit::component::menu::{ContextMenuExt, DropdownMenu, PopupMenu, PopupMenuItem};

struct DraggedPage {
    label: &'static str,
    palette: Palette,
}

impl Render for DraggedPage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .rounded_md()
            .px_3()
            .py_1()
            .bg(rgb(self.palette.surface))
            .text_color(rgb(self.palette.text))
            .child(self.label)
    }
}

#[derive(Clone, Copy)]
enum NavigationAction {
    Collapse(bool),
    Move(Page, PageMove),
    ResetOrder,
}

impl Paw {
    fn change_navigation(
        &mut self,
        action: NavigationAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let result = match action {
            NavigationAction::Collapse(value) => self.preferences.set_sidebar_collapsed(value),
            NavigationAction::Move(page, movement) => self.preferences.move_page(page, movement),
            NavigationAction::ResetOrder => self.preferences.reset_navigation_order(),
        };
        if result.is_err() {
            notice::report(
                "navigation",
                self.locale,
                Err(Message::NavigationSaveFailed),
                window,
                cx,
            );
        }
        cx.notify();
    }

    fn sidebar_menu(&self, layout: SidebarLayout, cx: &mut Context<Self>) -> impl IntoElement {
        let locale = self.locale;
        let menu_label = locale.message(Message::NavigationMenu);
        let palette = self.chrome_palette();
        let brand = Button::new("sidebar-options")
            .ghost()
            .accessibility_label(menu_label)
            .tooltip(menu_label)
            .w_full()
            .h(px(42.))
            .p_0()
            .child(paw_badge(if layout == SidebarLayout::Full {
                34.
            } else {
                28.
            }))
            .when(layout.shows_labels(), |button| {
                button
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .text_left()
                            .truncate()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(palette.text))
                            .child(locale.message(Message::AppTitle)),
                    )
                    .child(line_icon("icons/chevron-down.svg", palette.muted, 14.))
            })
            .dropdown_menu(self.menu_items(self.page, cx));
        div()
            .h(px(58.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .child(brand)
    }

    fn menu_items(
        &self,
        page: Page,
        cx: &Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + use<> {
        let paw = cx.weak_entity();
        move |menu, _, cx| {
            let Some(entity) = paw.upgrade() else {
                return menu;
            };
            let state = entity.read(cx);
            let locale = state.locale;
            let pages = state.preferences.ordered_pages();
            let collapsed = state.preferences.sidebar_collapsed();
            let item = |label, action| {
                let paw = paw.clone();
                PopupMenuItem::new(locale.message(label)).on_click(move |_, window, cx| {
                    let _ = paw.update(cx, |paw, cx| paw.change_navigation(action, window, cx));
                })
            };
            menu.item(item(
                if collapsed {
                    Message::AutomaticNavigationWidth
                } else {
                    Message::CollapseNavigation
                },
                NavigationAction::Collapse(!collapsed),
            ))
            .separator()
            .item(
                item(
                    Message::MovePageUp,
                    NavigationAction::Move(page, PageMove::Earlier),
                )
                .disabled(pages.first() == Some(&page)),
            )
            .item(
                item(
                    Message::MovePageDown,
                    NavigationAction::Move(page, PageMove::Later),
                )
                .disabled(pages.last() == Some(&page)),
            )
            .item(
                item(
                    Message::RestoreNavigationOrder,
                    NavigationAction::ResetOrder,
                )
                .disabled(pages.as_slice() == Page::ALL),
            )
        }
    }

    fn sidebar_graph(&self, palette: Palette) -> Option<AnyElement> {
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        {
            const SIDEBAR_WINDOW_SECS: usize = 40;
            if !active_telemetry(&self.snapshot) {
                return None;
            }
            let samples = self
                .snapshot
                .traffic_history
                .recent_window(SIDEBAR_WINDOW_SECS);
            let peak = samples
                .iter()
                .flatten()
                .map(|s| s.up.max(s.down))
                .max()?
                .max(1);
            let window_size = SIDEBAR_WINDOW_SECS;
            let graph = canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    for (upload, color) in [(false, palette.down), (true, palette.up)] {
                        let mut path = PathBuilder::stroke(px(1.5));
                        let mut previous = false;
                        let step = bounds.size.width / (window_size - 1) as f32;
                        for (i, sample) in samples.iter().enumerate() {
                            let Some(rate) = sample else {
                                previous = false;
                                continue;
                            };
                            let value = if upload { rate.up } else { rate.down };
                            let height = (value as f64 / peak as f64) as f32;
                            let x =
                                bounds.origin.x + step * (window_size - samples.len() + i) as f32;
                            let y = bounds.origin.y
                                + px(1.)
                                + (bounds.size.height - px(2.)) * (1. - height);
                            if previous {
                                path.line_to(point(x, y));
                            } else {
                                path.move_to(point(x, y));
                            }
                            previous = true;
                        }
                        if let Ok(path) = path.build() {
                            window.paint_path(path, rgb(color));
                        }
                    }
                },
            )
            .w_full()
            .h(px(40.));
            Some(graph.into_any_element())
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        {
            let _ = palette;
            None
        }
    }

    pub(super) fn sidebar(
        &self,
        layout: SidebarLayout,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let palette = self.chrome_palette();
        let (up, down, _) = self.traffic();
        let labelled = layout.shows_labels();
        div()
            .id("paw-sidebar")
            .test_support()
            .w(layout.width())
            .h_full()
            .flex_shrink_0()
            .bg(rgb(palette.chrome))
            .border_r_1()
            .border_color(rgb(palette.line))
            .px(layout.padding())
            .flex()
            .flex_col()
            .child(self.sidebar_menu(layout, cx))
            .child(
                div()
                    .id("paw-nav-list")
                    .min_h_0()
                    .flex_1()
                    .overflow_y_scroll()
                    .children(self.navigation_rows(layout, palette, cx)),
            )
            .when(labelled, |bar| {
                bar.child(
                    div()
                        .mb_2()
                        .px_2()
                        .py_2()
                        .rounded_md()
                        .border_1()
                        .border_color(rgb(palette.line))
                        .bg(rgb(palette.surface))
                        .text_xs()
                        .children(self.sidebar_graph(palette))
                        .child(sidebar_rate(
                            palette,
                            "icons/arrow-up-right.svg",
                            self.locale.message(Message::Upload),
                            up,
                            palette.up,
                        ))
                        .child(sidebar_rate(
                            palette,
                            "icons/arrow-down-left.svg",
                            self.locale.message(Message::Download),
                            down,
                            palette.down,
                        ))
                        .when_some(self.memory_usage_text(), |panel, memory| {
                            panel.child(sidebar_rate(
                                palette,
                                "icons/gauge.svg",
                                self.locale.message(Message::Memory),
                                memory,
                                palette.muted,
                            ))
                        }),
                )
            })
    }

    fn navigation_rows(
        &self,
        layout: SidebarLayout,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let labelled = layout.shows_labels();
        let locale = self.locale;
        self.preferences
            .ordered_pages()
            .into_iter()
            .map(|page| {
                let index = page as usize;
                let on = self.page == page;
                let label = locale.message(page.message());
                SemanticButton::new(("paw-nav", index))
                    .accessibility_label(label)
                    .flex()
                    .items_center()
                    .justify_start()
                    .gap(layout.row_icon_gap())
                    .h(px(48.))
                    .px(layout.row_padding())
                    .mb_1()
                    .when(!labelled, |row| row.justify_center())
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgb(if on {
                        palette.accent_fill
                    } else {
                        palette.chrome
                    }))
                    .text_color(rgb(if on { palette.accent } else { palette.text }))
                    .hover(move |s| {
                        s.bg(rgb(if on {
                            palette.accent_fill
                        } else {
                            palette.hover
                        }))
                    })
                    .on_drag(page, move |page, _, _, cx| {
                        cx.new(|_| DraggedPage {
                            label: locale.message(page.message()),
                            palette,
                        })
                    })
                    .drag_over::<Page>(move |s, _, _, _| {
                        s.bg(rgb(palette.accent_fill))
                            .border_t_2()
                            .border_color(rgb(palette.accent))
                    })
                    .on_drop(cx.listener(move |paw, source: &Page, window, cx| {
                        if *source != page {
                            paw.change_navigation(
                                NavigationAction::Move(*source, PageMove::To(page)),
                                window,
                                cx,
                            );
                        }
                    }))
                    .focus_visible(move |s| s.border_2().border_color(rgb(palette.focus)))
                    .on_click(cx.listener(move |this, event, window, cx| {
                        if matches!(event, ClickEvent::Keyboard(_)) {
                            cx.stop_propagation();
                        }
                        this.navigate_to(page);
                        if page != Page::Profiles
                            && !this.subscription_busy
                            && this.subscription_rename.is_some()
                        {
                            this.cancel_rename(window, cx);
                        }
                        if page == Page::Profiles {
                            this.load_subscription_metadata(cx);
                        }
                        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
                        if page == Page::Rules {
                            if this.rule_sets_open {
                                this.request_rule_sets_once();
                            } else {
                                this.read_rules();
                            }
                        }
                        cx.notify();
                    }))
                    .child(line_icon(
                        page.icon(),
                        if on { palette.accent } else { palette.muted },
                        18.,
                    ))
                    .when(labelled, |row| {
                        row.child(
                            div()
                                .id(("paw-nav-label", index))
                                .test_support()
                                .min_w_0()
                                // Ellipsize width without clipping the macOS font's descenders.
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(13.))
                                .line_height(px(22.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(label),
                        )
                    })
                    .when(!labelled, |el| {
                        el.tooltip(move |window, cx| {
                            gpui_kit::component::tooltip::Tooltip::new(label).build(window, cx)
                        })
                    })
                    .context_menu(self.menu_items(page, cx))
                    .into_any_element()
            })
            .collect()
    }
}
