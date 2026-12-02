use super::*;
use crate::preferences::HomeSite;

struct SiteRow {
    name: Entity<InputState>,
    url: Entity<InputState>,
}

impl SiteRow {
    fn new(name: String, url: String, locale: Locale, window: &mut Window, cx: &mut App) -> Self {
        Self {
            name: cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(locale.message(Message::HomeSiteName))
                    .default_value(name)
            }),
            url: cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder("https://")
                    .default_value(url)
            }),
        }
    }
}

#[derive(Clone)]
struct SiteDrag(usize);

struct DragLabel(String);
impl Render for DragLabel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().px_2().child(self.0.clone())
    }
}

struct SitesEditor {
    paw: Entity<Paw>,
    rows: Vec<SiteRow>,
    error: Option<Message>,
}

impl SitesEditor {
    fn move_row(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if from != to && from < self.rows.len() && to < self.rows.len() {
            let item = self.rows.remove(from);
            self.rows.insert(to, item);
            cx.notify();
        }
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let sites: Option<Vec<_>> = self
            .rows
            .iter()
            .map(|row| HomeSite::parse(&row.name.read(cx).value(), &row.url.read(cx).value()))
            .collect();
        let Some(sites) = sites else {
            self.error = Some(Message::HomeSitesInvalid);
            cx.notify();
            return;
        };
        let saved = self.paw.update(cx, |paw, cx| {
            paw.preferences.set_home_sites(sites)?;
            paw.home_site_test = Default::default();
            cx.notify();
            Ok::<(), std::io::Error>(())
        });
        if let Err(error) = saved {
            self.error = Some(if error.kind() == std::io::ErrorKind::InvalidInput {
                Message::HomeSitesInvalid
            } else {
                Message::HomeCardsSaveFailed
            });
            cx.notify();
        } else {
            window.close_dialog(cx);
        }
    }
}

impl Render for SitesEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paw = self.paw.read(cx);
        let locale = paw.locale;
        let palette = paw.content_palette();
        let list = div()
            .id("home-website-rows")
            .overflow_y_scroll()
            .max_h(window.viewport_size().height * 0.52)
            .flex()
            .flex_col()
            .gap_2()
            .children(self.rows.iter().enumerate().map(|(i, row)| {
                let name = row.name.read(cx).value().to_string();
                let action = |key, label: Message, symbol| {
                    Button::new((key, i))
                        .accessibility_label(locale.message(label))
                        .tooltip(locale.message(label))
                        .label(symbol)
                };
                div()
                    .id(("site-editor-row", i))
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .id(("site-site-grip", i))
                            .cursor_pointer()
                            .px_1()
                            .child("⠿")
                            .on_drag(SiteDrag(i), move |_, _, _, cx| {
                                cx.new(|_| DragLabel(name.clone()))
                            }),
                    )
                    .on_drop(cx.listener(move |editor, dragged: &SiteDrag, _, cx| {
                        editor.move_row(dragged.0, i, cx)
                    }))
                    .child(div().min_w_0().w_1_3().child(Input::new(&row.name)))
                    .child(div().min_w_0().flex_1().child(Input::new(&row.url)))
                    .child(
                        action("site-up", Message::ProfileMoveUp, "↑")
                            .disabled(i == 0)
                            .on_click(cx.listener(move |ed, _, _, cx| {
                                ed.move_row(i, i.saturating_sub(1), cx)
                            })),
                    )
                    .child(
                        action("site-down", Message::ProfileMoveDown, "↓")
                            .disabled(i + 1 == self.rows.len())
                            .on_click(cx.listener(move |ed, _, _, cx| ed.move_row(i, i + 1, cx))),
                    )
                    .child(
                        action("site-remove", Message::HomeSiteRemove, "×").on_click(cx.listener(
                            move |ed, _, _, cx| {
                                ed.rows.remove(i);
                                cx.notify();
                            },
                        )),
                    )
            }));
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_2()
            .child(list)
            .children(self.error.map(|error| {
                div()
                    .text_sm()
                    .text_color(rgb(palette.error))
                    .child(locale.message(error))
            }))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(
                        themed_secondary_button(
                            palette,
                            "site-add",
                            locale.message(Message::HomeSitesAdd),
                        )
                        .disabled(self.rows.len() >= crate::preferences::MAX_HOME_SITES)
                        .on_click(cx.listener(move |ed, _, window, cx| {
                            let row =
                                SiteRow::new(String::new(), String::new(), locale, window, cx);
                            row.name.focus_handle(cx).focus(window, cx);
                            ed.rows.push(row);
                            cx.notify();
                        })),
                    )
                    .child(
                        subscription_button(
                            "sites-save",
                            locale.message(Message::EnhanceSave),
                            true,
                            cx,
                        )
                        .on_click(cx.listener(|ed, _, window, cx| ed.save(window, cx))),
                    ),
            )
    }
}

impl Paw {
    pub(super) fn open_sites_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let palette = self.content_palette();
        let locale = self.locale;
        let rows = self
            .preferences
            .home_sites()
            .into_iter()
            .map(|site| SiteRow::new(site.name, site.url, locale, window, cx))
            .collect();
        let paw = cx.entity();
        let editor = cx.new(|_| SitesEditor {
            paw,
            rows,
            error: None,
        });
        let width = (window.viewport_size().width - px(40.)).min(px(620.));
        window.open_dialog(cx, move |d, _, _| {
            dialog::themed(d, locale.message(Message::HomeSitesEdit), width, palette)
                .child(editor.clone())
        });
    }
}
