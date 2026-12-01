//! Home dashboard page.
use super::super::*;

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
                            .font_weight(FontWeight::SEMIBOLD)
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
        cx: &mut Context<Self>,
    ) -> Div {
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
        let profile = home_dashboard::card_header(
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
                .pb_3()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(current_label.clone().test_text(current_label)),
                )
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
                        .pb_4()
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
        );
        let route = self.overview_route(cx);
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
        let status_row = |label: &'static str, value: Div, action: Option<AnyElement>| {
            div()
                .flex()
                .items_center()
                .gap_3()
                .min_h(px(32.))
                .child(
                    div()
                        .w(px(112.))
                        .flex_shrink_0()
                        .text_sm()
                        .text_color(rgb(palette.muted))
                        .child(label),
                )
                .child(div().min_w_0().flex_1().text_sm().child(value))
                .children(action)
        };
        let network = div()
            .px_4()
            .pb_3()
            .flex()
            .flex_col()
            .child(status_row(
                self.locale.message(Message::LocalListener),
                div().child(address.clone().test_text(address)),
                copy,
            ))
            .child(status_row(
                self.locale.message(Message::SystemProxy),
                div().child(proxy_text),
                proxy_action,
            ));
        #[cfg(any(
            target_os = "linux",
            windows,
            all(target_os = "macos", feature = "macos-proxy-preview")
        ))]
        let network = network.children(self.home_proxy_consent_panel(cx));
        let network = home_dashboard::card(
            palette,
            "home-network-card",
            "icons/radio-tower.svg",
            self.locale.message(Message::Network),
        )
        .child(network);
        let mode = self.home_mode(layout.is_compact(), cx);
        let usage_toggle = themed_secondary_button(
            palette,
            "home-toggle-usage",
            if self.show_usage {
                self.locale.message(Message::HideDetails)
            } else {
                self.locale.message(Message::ShowDetails)
            },
        )
        .aria_expanded(self.show_usage)
        .on_click(cx.listener(|this, _, _, cx| {
            this.show_usage = !this.show_usage;
            cx.notify();
        }));
        let (up, down, total) = self.traffic();
        let traffic = home_dashboard::surface(palette)
            .px_4()
            .py_2()
            .id("home-traffic-card")
            .test_support()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .child(self.locale.message(Message::Traffic)),
                    )
                    .child(usage_toggle),
            )
            .child(
                div()
                    .id("home-traffic-rates")
                    .test_support()
                    .flex()
                    .gap_3()
                    .child(traffic_metric(
                        palette,
                        self.locale.message(Message::Download),
                        down,
                        palette.down,
                    ))
                    .child(traffic_metric(
                        palette,
                        self.locale.message(Message::Upload),
                        up,
                        palette.up,
                    ))
                    .child(traffic_metric(
                        palette,
                        self.locale.message(Message::SessionTotal),
                        total,
                        palette.text,
                    )),
            )
            .when(self.show_usage, |card| card.child(self.traffic_timeline()));
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(layout.summary_row(profile, route))
            .children(layout.status_and_traffic(network, mode, traffic))
    }

    fn traffic_timeline(&self) -> impl IntoElement {
        let palette = self.content_palette();
        div()
            .id("home-traffic-timeline")
            .test_support()
            .border_t_1()
            .border_color(rgb(palette.line))
            .pt_2()
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.locale.message(Message::TrafficActivity)),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_4()
                            .child(traffic_legend(
                                palette,
                                self.locale.message(Message::Download),
                                palette.down,
                            ))
                            .child(traffic_legend(
                                palette,
                                self.locale.message(Message::Upload),
                                palette.up,
                            )),
                    ),
            )
            .child(self.traffic_chart(60.))
    }

    fn traffic_chart(&self, height: f32) -> Div {
        let palette = self.content_palette();
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if active_telemetry(&self.snapshot) {
            const DEFAULT_WINDOW_SECS: usize = 40;
            let samples = self
                .snapshot
                .traffic_history
                .recent_window(DEFAULT_WINDOW_SECS);
            if let Some((peak, bars)) = traffic_bars(&samples, height) {
                let pad = DEFAULT_WINDOW_SECS.saturating_sub(bars.len());
                let columns = std::iter::repeat_n(None, pad).chain(bars).map(|sample| {
                    let column = div().flex_1().flex().items_end().gap(px(1.)).h_full();
                    match sample {
                        Some((0., 0.)) => column
                            .child(div().flex_1().h(px(2.)).rounded_sm().bg(rgb(palette.line))),
                        Some((up, down)) => column
                            .child(
                                div()
                                    .flex_1()
                                    .rounded_sm()
                                    .h(px(down))
                                    .bg(rgb(palette.down)),
                            )
                            .child(div().flex_1().rounded_sm().h(px(up)).bg(rgb(palette.up))),
                        None => column,
                    }
                });
                return div()
                    .child(
                        div()
                            .mt_2()
                            .h(px(height + 1.))
                            .flex()
                            .items_end()
                            .gap(px(2.))
                            .border_b_1()
                            .border_color(rgb(palette.line))
                            .children(columns),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .justify_between()
                            .gap_2()
                            .mt_1()
                            .text_xs()
                            .text_color(rgb(palette.muted))
                            .child(
                                self.locale
                                    .traffic_chart_history(DEFAULT_WINDOW_SECS.saturating_sub(1)),
                            )
                            .child(
                                self.locale
                                    .traffic_chart_peak(&format!("{}/s", bytes(peak))),
                            ),
                    );
            }
        }
        let _ = height;
        div()
            .mt_2()
            .text_xs()
            .text_color(rgb(palette.muted))
            .child(self.locale.message(Message::TrafficNoSamples))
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
