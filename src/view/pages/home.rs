//! Home dashboard page.
use super::super::*;
use crate::preferences::HomeCards;

impl Paw {
    #[cfg(any(target_os = "linux", windows))]
    pub(in crate::view) fn overview_engine_error(&self, cx: &mut Context<Self>) -> Div {
        let palette = self.content_palette();
        let locale = self.locale;
        div()
            .p_3()
            .mb_3()
            .rounded_md()
            .bg(rgb(palette.error_fill))
            .text_color(rgb(palette.error))
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .min_w_0()
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .child(locale.message(Message::OverviewEngineError)),
                    )
                    .child(
                        div()
                            .text_sm()
                            .child(locale.message(Message::OverviewEngineErrorHint)),
                    ),
            )
            .child(
                semantic_secondary_button(
                    palette,
                    "home-engine-error-details",
                    locale.message(Message::OverviewEngineErrorDetails),
                )
                .track_focus(&self.home_engine_details_focus)
                .on_click(cx.listener(move |this, event, window, cx| {
                    if matches!(event, ClickEvent::Keyboard(_)) {
                        cx.stop_propagation();
                    }
                    let Some(error) = this.engine_error().map(str::to_owned) else {
                        return;
                    };
                    this.home_engine_details_focus.focus(window, cx);
                    let locale = this.locale;
                    window.open_dialog(cx, move |dialog, window, _| {
                        let details = error.clone();
                        dialog::themed(
                            dialog,
                            locale.message(Message::OverviewEngineErrorDetails),
                            px(520.),
                            palette,
                        )
                        .child(
                            div()
                                .id("home-engine-error-text")
                                .key_context(HOME_ENGINE_ERROR_CONTEXT)
                                .max_h(window.viewport_size().height * 0.45)
                                .overflow_y_scroll()
                                .text_sm()
                                .child(error.clone()),
                        )
                        .footer(
                            div().key_context(HOME_ENGINE_ERROR_CONTEXT).child(
                                semantic_secondary_button(
                                    palette,
                                    "home-engine-error-copy",
                                    locale.message(Message::Copy),
                                )
                                .on_click(
                                    move |event, window, cx| {
                                        if matches!(event, ClickEvent::Keyboard(_)) {
                                            cx.stop_propagation();
                                        }
                                        notice::copy(
                                            details.clone(),
                                            locale,
                                            Message::EngineErrorCopied,
                                            window,
                                            cx,
                                        );
                                    },
                                ),
                            ),
                        )
                    });
                })),
            )
    }

    pub(in crate::view) fn overview(
        &self,
        layout: home_dashboard::Layout,
        tools: &mut PageTools,
        cx: &mut Context<Self>,
    ) -> Div {
        let palette = self.content_palette();
        let chrome = self.chrome_palette();
        let customize_label = self.locale.message(Message::HomeCustomizeCards);
        let customize = themed_secondary_button(chrome, "home-cards-settings", customize_label)
            .track_focus(&self.home_cards_focus)
            .on_click(cx.listener(|paw, event, window, cx| {
                if matches!(event, ClickEvent::Keyboard(_)) {
                    cx.stop_propagation();
                }
                paw.open_home_cards_dialog(window, cx);
            }));
        tools.actions = Some(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(self.session_header_status())
                .child(customize)
                .into_any_element(),
        );

        let visible = self.preferences.home_cards();
        let profile = visible.profile.then(|| self.home_profile_card(cx));
        let route = visible.route.then(|| self.overview_route(cx));
        let network = visible.network.then(|| self.home_network_card(cx));
        let mode = visible
            .mode
            .then(|| self.home_mode(layout.is_compact(), cx));
        let traffic = visible.traffic.then(|| self.home_traffic_card(layout.is_compact(), cx));
        let engine_info = visible.engine_info.then(|| self.home_engine_info_card(cx));
        let system_info = visible.system_info.then(|| self.home_system_info_card(cx));
        let site_test = visible.site_test.then(|| self.home_site_test_card(cx));
        let ip_info = visible.ip_info.then(|| self.home_ip_info_card(cx));

        let summary = home_dashboard::Layout::pair_row(profile, route, !layout.is_compact());
        let controls = home_dashboard::Layout::pair_row(network, mode, !layout.is_compact());
        let info = home_dashboard::Layout::pair_row(engine_info, system_info, !layout.is_compact());
        let diagnostics =
            home_dashboard::Layout::pair_row(site_test, ip_info, !layout.is_compact());

        if summary.is_none()
            && controls.is_none()
            && traffic.is_none()
            && info.is_none()
            && diagnostics.is_none()
        {
            return div().child(empty_state::themed_panel_with_action(
                palette,
                EmptyArt::NoTelemetry,
                self.locale.message(Message::HomeAllCardsHidden),
                self.locale.message(Message::HomeAllCardsHiddenDetail),
                Some(
                    themed_secondary_button(
                        palette,
                        "home-cards-reset-empty",
                        self.locale.message(Message::HomeCardsReset),
                    )
                    .on_click(cx.listener(|paw, _, window, cx| {
                        paw.save_home_cards(HomeCards::default(), window, cx);
                    }))
                    .into_any_element(),
                ),
            ));
        }

        div()
            .flex()
            .flex_col()
            .gap_3()
            .children(summary)
            .children(controls)
            .children(traffic)
            .children(diagnostics)
            .children(info)
    }

    fn home_profile_card(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let palette = self.content_palette();
        let (raw_phase, _) = self.state();
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        let (running, applying, active) = (
            self.state().1.is_some(),
            self.snapshot.applying_profile.is_some(),
            self.snapshot.profile.as_deref(),
        );
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        let (running, applying, active) = (false, false, None);
        let current = overview_current_profile(running, applying, active);
        let current_label = current.map_or_else(
            || {
                self.locale
                    .message(overview_missing_profile_message(raw_phase, running))
                    .to_owned()
            },
            |path| self.display_profile_name(path),
        );
        let next_label = self.profile.as_deref().map_or_else(
            || self.locale.message(Message::NoProfileSelected).to_owned(),
            |path| self.display_profile_name(path),
        );
        let refresh = overview_refresh_path(current, &self.subscription_paths).and_then(|path| {
            self.subscription_for(path)
                .map(|(_, id)| (id, path.to_owned()))
        });
        let source_chip = current.map(|path| {
            let is_sub = self.subscription_paths.iter().any(|p| p.as_path() == path);
            compact_chip(
                self.locale.message(if is_sub {
                    Message::Subscription
                } else {
                    Message::LocalFile
                }),
                if is_sub {
                    palette.accent
                } else {
                    palette.muted
                },
                if is_sub {
                    palette.accent_fill
                } else {
                    palette.canvas
                },
            )
        });
        let subscription_meta = current
            .filter(|path| self.subscription_paths.iter().any(|p| p.as_path() == *path))
            .and_then(|path| self.subscription_metadata.get(path))
            .and_then(Option::as_ref);
        let usage = subscription_meta
            .and_then(|meta| meta.user_info.as_ref())
            .and_then(|info| info.traffic)
            .filter(|usage| usage.total_bytes > 0);
        let expiry = subscription_meta
            .and_then(|meta| meta.user_info.as_ref())
            .and_then(|info| info.expires_unix)
            .and_then(provider_date);
        let schedule_label = subscription_meta.map(|meta| {
            if meta.automatic_refresh_due_at.is_some() {
                Message::SubscriptionAutoEnabled
            } else {
                Message::SubscriptionManualOnly
            }
        });

        let profiles = themed_secondary_button(
            palette,
            "home-profiles",
            self.locale.message(Message::Profiles),
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.navigate_to(Page::Profiles);
            this.load_subscription_metadata(cx);
            cx.notify();
        }));
        home_dashboard::card_header(
            palette,
            "home-profile-card",
            Page::Profiles.icon(),
            self.locale.message(Message::OverviewCurrentProfile),
            Some(profiles.into_any_element()),
        )
        .child(
            div()
                .min_w_0()
                .px_4()
                .py_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(px(14.))
                                .font_weight(FontWeight::MEDIUM)
                                .child(current_label.clone().test_text(current_label)),
                        )
                        .children(source_chip),
                )
                .when_some(usage, |body, usage| {
                    let label = self
                        .locale
                        .subscription_usage(&bytes(usage.used_bytes), &bytes(usage.total_bytes));
                    let percent = (100.0 * usage.used_bytes as f64 / usage.total_bytes as f64)
                        .clamp(0.0, 100.0);
                    let bar_color = if percent >= 95.0 {
                        palette.error
                    } else if percent >= 80.0 {
                        palette.warn
                    } else {
                        palette.accent
                    };
                    body.child(
                        div()
                            .mt_2()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .text_xs()
                                    .text_color(rgb(palette.muted))
                                    .child(label.clone())
                                    .when_some(expiry.clone(), |row, date| {
                                        row.child(self.locale.subscription_expiry(&date))
                                    }),
                            )
                            .child(
                                gpui_kit::component::progress::Progress::new("home-profile-usage")
                                    .accessibility_label(label)
                                    .value(percent as f32)
                                    .color(rgb(bar_color))
                                    .h(px(6.)),
                            ),
                    )
                })
                .when(usage.is_none() && expiry.is_some(), |body| {
                    body.when_some(expiry.clone(), |body, date| {
                        body.child(
                            div()
                                .mt_1()
                                .text_xs()
                                .text_color(rgb(palette.muted))
                                .child(self.locale.subscription_expiry(&date)),
                        )
                    })
                })
                .when_some(schedule_label, |body, msg| {
                    body.child(
                        div()
                            .mt_1()
                            .child(typography::caption(palette, self.locale.message(msg))),
                    )
                })
                .when(
                    overview_show_next_profile(current, self.profile.as_deref()),
                    |body| {
                        body.child(div().mt_1().text_xs().text_color(rgb(palette.muted)).child(
                            format!(
                                "{}: {next_label}",
                                self.locale.message(Message::OverviewNextProfile)
                            ),
                        ))
                    },
                ),
        )
        .when_some(
            refresh.filter(|_| !self.subscription_busy && self.subscription_rename.is_none()),
            |card, (id, path)| {
                card.child(
                    div().px_4().pb_2().child(
                        themed_secondary_button(
                            palette,
                            "home-refresh-subscription",
                            self.locale.message(Message::OverviewRefreshSubscription),
                        )
                        .on_click(cx.listener(move |paw, _, _, cx| {
                            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
                            if overview_current_profile(
                                paw.state().1.is_some(),
                                paw.snapshot.applying_profile.is_some(),
                                paw.snapshot.profile.as_deref(),
                            ) == Some(path.as_path())
                                && paw.subscription_paths.contains(&path)
                            {
                                paw.refresh_subscription(id, cx);
                            }
                            #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
                            let _ = (paw, id, &path, cx);
                        })),
                    ),
                )
            },
        )
        .when(
            self.subscription_busy || self.subscription_notice.is_some(),
            |card| {
                card.child(
                    div()
                        .px_4()
                        .pb_3()
                        .text_sm()
                        .text_color(rgb(palette.muted))
                        .child(if self.subscription_busy {
                            self.locale.message(self.subscription_busy_message)
                        } else {
                            self.subscription_notice
                                .map(|notice| self.locale.message(notice))
                                .unwrap_or_default()
                        }),
                )
            },
        )
    }

    fn home_network_card(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let palette = self.content_palette();
        let (raw_phase, port) = self.state();
        let address = port.map_or_else(
            || {
                self.locale
                    .message(overview_missing_listener_message(raw_phase))
                    .into()
            },
            |p| format!("127.0.0.1:{p}"),
        );
        let copy = port.map(|port| {
            themed_secondary_button(palette, "copy-listener", self.locale.message(Message::Copy))
                .on_click(cx.listener(move |this, _, window, cx| {
                    notice::copy(
                        format!("127.0.0.1:{port}"),
                        this.locale,
                        Message::ListenerAddressCopied,
                        window,
                        cx,
                    );
                }))
                .into_any_element()
        });
        #[cfg(any(
            target_os = "linux",
            windows,
            all(target_os = "macos", feature = "macos-proxy-preview")
        ))]
        let (proxy_status, proxy_error) = overview_proxy_status(
            self.visible_proxy_state(),
            self.desktop
                .as_ref()
                .and(self.snapshot.system_proxy_error.as_deref()),
        );
        #[cfg(not(any(
            target_os = "linux",
            windows,
            all(target_os = "macos", feature = "macos-proxy-preview")
        )))]
        let (proxy_status, proxy_error) = (Message::SystemProxyUnavailable, None);
        #[cfg(any(
            target_os = "linux",
            windows,
            all(target_os = "macos", feature = "macos-proxy-preview")
        ))]
        let proxy_action = overview_proxy_action(proxy_status, proxy_error)
            .map(|action| self.home_proxy_control(action, cx));
        #[cfg(not(any(
            target_os = "linux",
            windows,
            all(target_os = "macos", feature = "macos-proxy-preview")
        )))]
        let proxy_action = None;
        // The local listener row already shows the owned address. Repeating
        // it next to a longer restore action clips the port in this card.
        let mut proxy_text = self.locale.message(proxy_status).to_owned();
        if let Some(error) = proxy_error {
            proxy_text.push_str(" · ");
            proxy_text.push_str(self.locale.message(error));
        }
        let status_row =
            |label: &'static str, value: Div, action: Option<AnyElement>, top_border: bool| {
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .min_h(px(32.))
                    .when(top_border, |row| {
                        row.border_t_1().border_color(rgb(palette.divider)).pt_1()
                    })
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_xs()
                            .text_color(rgb(palette.muted))
                            .child(label),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(value),
                            )
                            .children(action),
                    )
            };
        let network = div()
            .px_4()
            .py_3()
            .flex()
            .flex_col()
            .gap_1()
            .child(status_row(
                self.locale.message(Message::LocalListener),
                div()
                    .font_features(typography::tabular_nums())
                    .child(address.clone().test_text(address)),
                copy,
                false,
            ))
            .child(status_row(
                self.locale.message(Message::SystemProxy),
                div().child(proxy_text),
                proxy_action,
                true,
            ));
        #[cfg(any(
            target_os = "linux",
            windows,
            all(target_os = "macos", feature = "macos-proxy-preview")
        ))]
        let network = network.children(self.home_proxy_consent_panel(cx));
        home_dashboard::card(
            palette,
            "home-network-card",
            "icons/radio-tower.svg",
            self.locale.message(Message::Network),
        )
        .child(network)
    }

    pub(in crate::view) fn memory_usage_text(&self) -> Option<String> {
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if active_telemetry(&self.snapshot)
            && let Some(memory) = self.snapshot.memory
        {
            return Some(bytes(memory.inuse));
        }
        None
    }

    pub(in crate::view) fn traffic(&self) -> (String, String, String) {
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if active_telemetry(&self.snapshot)
            && let Some(t) = self.snapshot.traffic.as_ref()
        {
            return (
                format!("{}/s", bytes(t.up)),
                format!("{}/s", bytes(t.down)),
                bytes(t.up_total.saturating_add(t.down_total)),
            );
        }
        ("—".into(), "—".into(), "—".into())
    }
}
