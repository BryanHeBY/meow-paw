//! Home Engine Info, System Info, and Card Visibility customization dialog.
use super::*;
use crate::preferences::HomeCards;
use gpui_kit::component::switch::Switch;

type CardToggle = (&'static str, Message, bool, fn(&mut HomeCards, bool));

struct HomeCardsDialog {
    owner: Entity<Paw>,
}

impl Render for HomeCardsDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.owner.read(cx);
        let palette = state.content_palette();
        let locale = state.locale;
        let cards = state.preferences.home_cards();
        let owner = self.owner.clone();

        let items: [CardToggle; 9] = [
            (
                "home-card-toggle-profile",
                Message::OverviewCurrentProfile,
                cards.profile,
                |c, v| c.profile = v,
            ),
            (
                "home-card-toggle-route",
                Message::OverviewCurrentRoute,
                cards.route,
                |c, v| c.route = v,
            ),
            (
                "home-card-toggle-network",
                Message::Network,
                cards.network,
                |c, v| c.network = v,
            ),
            (
                "home-card-toggle-mode",
                Message::OverviewProxyMode,
                cards.mode,
                |c, v| c.mode = v,
            ),
            (
                "home-card-toggle-traffic",
                Message::Traffic,
                cards.traffic,
                |c, v| c.traffic = v,
            ),
            (
                "home-card-toggle-site-test",
                Message::HomeSiteTest,
                cards.site_test,
                |c, v| c.site_test = v,
            ),
            (
                "home-card-toggle-ip-info",
                Message::HomeIpInfo,
                cards.ip_info,
                |c, v| c.ip_info = v,
            ),
            (
                "home-card-toggle-engine",
                Message::HomeEngineInfo,
                cards.engine_info,
                |c, v| c.engine_info = v,
            ),
            (
                "home-card-toggle-system",
                Message::HomeSystemInfo,
                cards.system_info,
                |c, v| c.system_info = v,
            ),
        ];

        div()
            .id("home-cards-dialog-list")
            .test_support()
            .flex()
            .flex_col()
            .children(
                items
                    .into_iter()
                    .enumerate()
                    .map(|(idx, (id, label, checked, setter))| {
                        let owner = owner.clone();
                        let title = locale.message(label);
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .min_h(px(38.))
                            .py_2()
                            .when(idx > 0, |row| {
                                row.border_t_1().border_color(rgb(palette.divider))
                            })
                            .child(div().text_sm().text_color(rgb(palette.text)).child(title))
                            .child(
                                Switch::new(id)
                                    .accessibility_label(title)
                                    .checked(checked)
                                    .on_click(move |checked, window, cx| {
                                        owner.update(cx, |paw, cx| {
                                            let mut next = paw.preferences.home_cards();
                                            setter(&mut next, *checked);
                                            paw.save_home_cards(next, window, cx);
                                        });
                                    }),
                            )
                    }),
            )
    }
}

pub(super) fn format_uptime(seconds: u64) -> String {
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    let secs = seconds % 60;
    format!("{hours:02}:{minutes:02}:{secs:02}")
}

fn os_summary() -> String {
    let os = match std::env::consts::OS {
        "macos" => "macOS",
        "windows" => "Windows",
        "linux" => "Linux",
        other => other,
    };
    format!("{os} ({})", std::env::consts::ARCH)
}

fn info_row(palette: Palette, label: &'static str, value: impl Into<SharedString>) -> Div {
    info_row_with_border(palette, label, value, true)
}

fn info_row_first(palette: Palette, label: &'static str, value: impl Into<SharedString>) -> Div {
    info_row_with_border(palette, label, value, false)
}

fn info_row_with_border(
    palette: Palette,
    label: &'static str,
    value: impl Into<SharedString>,
    top_border: bool,
) -> Div {
    let value = value.into();
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .min_h(px(30.))
        .when(top_border, |row| {
            row.border_t_1().border_color(rgb(palette.divider))
        })
        .py_1()
        .child(div().text_xs().text_color(rgb(palette.muted)).child(label))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .font_features(typography::tabular_nums())
                .text_color(rgb(palette.text))
                .child(value.clone().test_text(value)),
        )
}

impl Paw {
    pub(super) fn save_home_cards(
        &mut self,
        cards: HomeCards,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.preferences.set_home_cards(cards).is_err() {
            notice::report(
                "home-cards",
                self.locale,
                Err(Message::HomeCardsSaveFailed),
                window,
                cx,
            );
        }
        cx.notify();
    }

    pub(super) fn open_home_cards_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let palette = self.content_palette();
        let locale = self.locale;
        let owner = cx.entity();
        self.home_cards_focus.focus(window, cx);
        let panel = cx.new(|cx| {
            cx.observe(&owner, |_: &mut HomeCardsDialog, _, cx| cx.notify())
                .detach();
            HomeCardsDialog {
                owner: owner.clone(),
            }
        });
        window.open_dialog(cx, move |dialog, _, _| {
            let owner = owner.clone();
            dialog::themed(
                dialog,
                locale.message(Message::HomeCustomizeCards),
                px(400.),
                palette,
            )
            .child(panel.clone())
            .footer(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        semantic_secondary_button(
                            palette,
                            "home-cards-reset",
                            locale.message(Message::HomeCardsReset),
                        )
                        .on_click(move |_, window, cx| {
                            owner.update(cx, |paw, cx| {
                                paw.save_home_cards(HomeCards::default(), window, cx);
                            });
                        }),
                    )
                    .child(
                        semantic_secondary_button(
                            palette,
                            "home-cards-close",
                            locale.message(Message::CloseConnection),
                        )
                        .on_click(|_, window, cx| window.close_dialog(cx)),
                    ),
            )
        });
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn restart_active_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(desktop) = &self.desktop else {
            return;
        };
        let Some(path) = self.snapshot.profile.clone() else {
            return;
        };
        if self.quit_pending() || self.snapshot.apply_pending() {
            return;
        }
        let result = if let Some((store, id)) = self.subscription_for(&path) {
            desktop.restart_subscription(store, id)
        } else {
            desktop.restart_profile(path)
        };
        match result {
            Ok(()) => {
                self.error = None;
                notice::report(
                    "home-restart",
                    self.locale,
                    Ok(Message::HomeRestartRequested),
                    window,
                    cx,
                );
            }
            Err(_) => {
                notice::report(
                    "home-restart",
                    self.locale,
                    Err(Message::HomeRestartFailed),
                    window,
                    cx,
                );
            }
        }
        cx.notify();
    }

    pub(super) fn home_engine_info_card(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let palette = self.content_palette();
        let (_, port) = self.state();
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        let (version, uptime, rules_count, can_restart) = {
            let running = port.is_some();
            let version = if running {
                self.snapshot
                    .core_version
                    .clone()
                    .unwrap_or_else(|| "—".into())
            } else {
                "—".into()
            };
            let uptime = if running {
                self.snapshot
                    .started_at
                    .map(|started| format_uptime(started.elapsed().as_secs()))
                    .unwrap_or_else(|| "—".into())
            } else {
                "—".into()
            };
            let rules_count = if running {
                self.snapshot
                    .rules
                    .as_ref()
                    .map(|rules| rules.len().to_string())
                    .unwrap_or_else(|| "—".into())
            } else {
                "—".into()
            };
            let can_restart = self.desktop.is_some()
                && !self.quit_pending()
                && running
                && !self.snapshot.apply_pending()
                && self.snapshot.profile.is_some();
            (version, uptime, rules_count, can_restart)
        };
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        let (version, uptime, rules_count, can_restart) =
            ("—".to_owned(), "—".to_owned(), "—".to_owned(), false);

        let port_text = port
            .map(|p| p.to_string())
            .unwrap_or_else(|| self.preferences.mixed_port().to_string());

        let restart = can_restart.then(|| {
            themed_secondary_button(
                palette,
                "home-restart-engine",
                self.locale.message(Message::HomeRestartEngine),
            )
            .track_focus(&self.home_restart_focus)
            .on_click(cx.listener(|paw, event, window, cx| {
                if matches!(event, ClickEvent::Keyboard(_)) {
                    cx.stop_propagation();
                }
                #[cfg(any(target_os = "linux", target_os = "macos", windows))]
                paw.restart_active_profile(window, cx);
                #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
                let _ = (paw, window, cx);
            }))
            .into_any_element()
        });

        home_dashboard::card_header(
            palette,
            "home-engine-info-card",
            "icons/server.svg",
            self.locale.message(Message::HomeEngineInfo),
            restart,
        )
        .child(
            div()
                .px_4()
                .py_2()
                .flex()
                .flex_col()
                .child(info_row_first(
                    palette,
                    self.locale.message(Message::HomeCoreVersion),
                    version,
                ))
                .child(info_row(
                    palette,
                    self.locale.message(Message::MixedProxyPort),
                    port_text,
                ))
                .child(info_row(
                    palette,
                    self.locale.message(Message::HomeUptime),
                    uptime,
                ))
                .child(info_row(
                    palette,
                    self.locale.message(Message::HomeRulesCount),
                    rules_count,
                )),
        )
    }

    pub(super) fn home_system_info_card(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let palette = self.content_palette();
        let (phase, port) = self.state();
        let mode_label = if port.is_some() {
            self.locale.message(Message::HomeManagedSidecar)
        } else {
            self.locale
                .message(session_affordance::phase_message(phase))
        };
        let settings = themed_secondary_button(
            palette,
            "home-open-settings",
            self.locale.message(Message::Settings),
        )
        .on_click(cx.listener(|paw, _, _, cx| {
            paw.navigate_to(Page::Settings);
            cx.notify();
        }));

        home_dashboard::card_header(
            palette,
            "home-system-info-card",
            "icons/settings.svg",
            self.locale.message(Message::HomeSystemInfo),
            Some(settings.into_any_element()),
        )
        .child(
            div()
                .px_4()
                .py_2()
                .flex()
                .flex_col()
                .child(info_row_first(
                    palette,
                    self.locale.message(Message::HomeOperatingSystem),
                    os_summary(),
                ))
                .child(info_row(
                    palette,
                    self.locale.message(Message::HomeRunningMode),
                    mode_label,
                ))
                .child(info_row(
                    palette,
                    self.locale.message(Message::ApplicationVersion),
                    format!("v{}", env!("CARGO_PKG_VERSION")),
                )),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::format_uptime;

    #[test]
    fn formats_uptime_as_zero_padded_hms() {
        assert_eq!(format_uptime(0), "00:00:00");
        assert_eq!(format_uptime(65), "00:01:05");
        assert_eq!(format_uptime(3661), "01:01:01");
        assert_eq!(format_uptime(360_000), "100:00:00");
    }
}
