//! Advanced runtime /configs controls, system proxy bypass/PAC, and privileged service inspection.
use super::*;
use gpui_kit::component::{
    input::{Textarea, TextareaState},
    switch::Switch,
};
use meow_paw::{
    engine::controller::RuntimeConfigPatch,
    network_service::{
        NetworkAdvancedPrefs, ServiceInspection, ServiceState, generate_pac_script,
        inspect_privileged_service, platform_service_template,
    },
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum NetTab {
    Runtime,
    BypassPac,
    ServiceTun,
}

struct NetworkAdvancedPanel {
    owner: Entity<Paw>,
    tab: NetTab,
    bypass_input: Entity<TextareaState>,
    inspection: Option<ServiceInspection>,
    checking_service: bool,
}

impl NetworkAdvancedPanel {
    fn trigger_service_check(&mut self, cx: &mut Context<Self>) {
        if self.checking_service {
            return;
        }
        self.checking_service = true;
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async { inspect_privileged_service() })
                .await;
            let _ = weak.update(cx, |this, cx| {
                this.inspection = Some(result);
                this.checking_service = false;
                cx.notify();
            });
        })
        .detach();
    }
    fn patch_runtime(&self, patch: RuntimeConfigPatch, cx: &mut Context<Self>) {
        self.owner.update(cx, |paw, cx| {
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            if let Some(desktop) = &paw.desktop {
                let epoch = paw.snapshot.probe_epoch;
                paw.error = desktop
                    .patch_runtime_config(epoch, patch)
                    .err()
                    .map(|err| err.to_string());
                cx.notify();
            }
            #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
            let _ = (patch, cx);
        });
    }

    fn save_bypass_prefs(&self, window: &mut Window, cx: &mut Context<Self>) {
        let bypass: Vec<String> = self
            .bypass_input
            .read(cx)
            .value()
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect();
        let existing = self.owner.read(cx).preferences.network_advanced().clone();
        let next = NetworkAdvancedPrefs {
            bypass,
            proxy_guard: existing.proxy_guard,
            pac_enabled: existing.pac_enabled,
        };
        self.owner.update(cx, |paw, cx| {
            let res = paw
                .preferences
                .set_network_advanced(next)
                .map(|()| Message::EnhanceSaved)
                .map_err(|_| Message::EnhanceSaveFailed);
            notice::report("net-adv-save", paw.locale, res, window, cx);
            cx.notify();
        });
    }
}

impl Render for NetworkAdvancedPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paw = self.owner.read(cx);
        let palette = paw.content_palette();
        let locale = paw.locale;
        let (_, port) = paw.state();
        let effective_port = port.unwrap_or_else(|| {
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            {
                paw.preferences.mixed_port()
            }
            #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
            {
                meow_paw::engine::session::DEFAULT_MIXED_PORT
            }
        });
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        let live_cfg = paw.snapshot.runtime_config.clone();
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        let live_error = paw.snapshot.action_error.clone();
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        let live_error: Option<String> = None;
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        let live_cfg: Option<meow_paw::engine::controller::RuntimeConfig> = None;

        let engine_bin = paw
            .binary
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "/usr/local/bin/meow".into());

        let tabs = div().flex().child(
            segmented_trough(palette)
                .child(
                    segmented_item(
                        palette,
                        "net-tab-runtime",
                        locale.message(Message::NetAdvTabRuntime),
                        self.tab == NetTab::Runtime,
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.tab = NetTab::Runtime;
                        cx.notify();
                    })),
                )
                .child(
                    segmented_item(
                        palette,
                        "net-tab-bypass",
                        locale.message(Message::NetAdvTabBypassPac),
                        self.tab == NetTab::BypassPac,
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.tab = NetTab::BypassPac;
                        cx.notify();
                    })),
                )
                .child(
                    segmented_item(
                        palette,
                        "net-tab-service",
                        locale.message(Message::NetAdvTabServiceTun),
                        self.tab == NetTab::ServiceTun,
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.tab = NetTab::ServiceTun;
                        cx.notify();
                    })),
                ),
        );

        let body = match self.tab {
            NetTab::Runtime => {
                if let Some(cfg) = live_cfg {
                    type ToggleCb = Box<
                        dyn Fn(&mut NetworkAdvancedPanel, bool, &mut Context<NetworkAdvancedPanel>),
                    >;
                    let toggle_row =
                        |id: &'static str,
                         title: &'static str,
                         subtitle: Option<&'static str>,
                         checked: bool,
                         first: bool,
                         on_change: Option<ToggleCb>| {
                            let switch = Switch::new(id)
                                .checked(checked)
                                .disabled(on_change.is_none());
                            let switch = match on_change {
                                Some(on_change) => switch.on_change(cx.listener(
                                    move |this, next: &bool, _, cx| {
                                        on_change(this, *next, cx);
                                    },
                                )),
                                None => switch,
                            };
                            div()
                                .py_2()
                                .when(!first, |row| {
                                    row.border_t_1().border_color(rgb(palette.divider))
                                })
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(
                                    div()
                                        .min_w_0()
                                        .flex_1()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(title),
                                        )
                                        .when_some(subtitle, |el, s| {
                                            el.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(palette.muted))
                                                    .child(s),
                                            )
                                        }),
                                )
                                .child(switch)
                        };
                    div()
                        .flex()
                        .flex_col()
                        .child(toggle_row(
                            "rt-ipv6",
                            locale.message(Message::NetAdvIpv6),
                            Some(locale.message(Message::NetAdvLiveReadOnly)),
                            cfg.ipv6,
                            true,
                            None,
                        ))
                        .child(toggle_row(
                            "rt-unified-delay",
                            locale.message(Message::NetAdvUnifiedDelay),
                            Some(locale.message(Message::NetAdvLiveReadOnly)),
                            cfg.unified_delay,
                            false,
                            None,
                        ))
                        .child(toggle_row(
                            "rt-tcp-concurrent",
                            locale.message(Message::NetAdvTcpConcurrent),
                            None,
                            cfg.tcp_concurrent,
                            false,
                            Some(Box::new(|this, next, cx| {
                                this.patch_runtime(
                                    RuntimeConfigPatch {
                                        tcp_concurrent: Some(next),
                                        ..Default::default()
                                    },
                                    cx,
                                );
                            })),
                        ))
                        .child(toggle_row(
                            "rt-allow-lan",
                            locale.message(Message::NetAdvAllowLan),
                            Some(locale.message(Message::NetAdvLiveReadOnly)),
                            cfg.allow_lan,
                            false,
                            None,
                        ))
                        .child(
                            div()
                                .py_2()
                                .border_t_1()
                                .border_color(rgb(palette.divider))
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(locale.message(Message::NetAdvLogLevel)),
                                )
                                .child(
                                    segmented_trough(palette).children(
                                        ["debug", "info", "warning", "error", "silent"]
                                            .into_iter()
                                            .enumerate()
                                            .map(|(i, lvl)| {
                                                let active =
                                                    cfg.log_level.eq_ignore_ascii_case(lvl);
                                                segmented_item(
                                                    palette,
                                                    ("rt-log-lvl", i),
                                                    lvl,
                                                    active,
                                                    false,
                                                )
                                                .px_2()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.patch_runtime(
                                                        RuntimeConfigPatch {
                                                            log_level: Some(lvl.to_owned()),
                                                            ..Default::default()
                                                        },
                                                        cx,
                                                    );
                                                }))
                                            }),
                                    ),
                                ),
                        )
                        .child(
                            div()
                                .py_2()
                                .border_t_1()
                                .border_color(rgb(palette.divider))
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(locale.message(Message::NetAdvFindProcess)),
                                )
                                .child(segmented_trough(palette).children(
                                    ["strict", "always", "off"].into_iter().enumerate().map(
                                        |(i, mode)| {
                                            let active =
                                                cfg.find_process_mode.eq_ignore_ascii_case(mode);
                                            segmented_item(
                                                palette,
                                                ("rt-proc-mode", i),
                                                mode,
                                                active,
                                                false,
                                            )
                                            .px_2()
                                            .on_click(
                                                cx.listener(move |this, _, _, cx| {
                                                    this.patch_runtime(
                                                        RuntimeConfigPatch {
                                                            find_process_mode: Some(
                                                                mode.to_owned(),
                                                            ),
                                                            ..Default::default()
                                                        },
                                                        cx,
                                                    );
                                                }),
                                            )
                                        },
                                    ),
                                )),
                        )
                        .when_some(live_error, |panel, error| {
                            panel.child(div().text_sm().text_color(rgb(palette.error)).child(error))
                        })
                        .into_any_element()
                } else {
                    div()
                        .p_3()
                        .rounded_md()
                        .bg(rgb(palette.canvas))
                        .text_xs()
                        .text_color(rgb(palette.muted))
                        .child(locale.message(Message::HomeIpNeedEngine))
                        .into_any_element()
                }
            }
            NetTab::BypassPac => {
                let current_bypass: Vec<String> = self
                    .bypass_input
                    .read(cx)
                    .value()
                    .lines()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect();
                let pac = generate_pac_script(effective_port, &current_bypass);
                let pac_copy = pac.clone();
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(palette.muted))
                            .child(locale.message(Message::NetAdvBypassTitle)),
                    )
                    .child(
                        Textarea::new(&self.bypass_input)
                            .h(px(120.))
                            .font_family(typography::mono_font(cx))
                            .text_xs(),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(palette.muted))
                                    .child(locale.message(Message::NetAdvPacPreview)),
                            )
                            .child(
                                semantic_secondary_button(
                                    palette,
                                    "net-copy-pac",
                                    locale.message(Message::NetAdvCopyPac),
                                )
                                .on_click(move |_, window, cx| {
                                    notice::copy(
                                        pac_copy.clone(),
                                        locale,
                                        Message::NetAdvPacCopied,
                                        window,
                                        cx,
                                    );
                                }),
                            ),
                    )
                    .child(
                        div()
                            .id("net-pac-preview")
                            .max_h(window.viewport_size().height * 0.2)
                            .overflow_y_scroll()
                            .rounded_md()
                            .border_1()
                            .border_color(rgb(palette.line))
                            .bg(rgb(palette.canvas))
                            .p_2()
                            .text_xs()
                            .font_family(typography::mono_font(cx))
                            .child(pac),
                    )
                    .child(
                        div()
                            .pt_3()
                            .border_t_1()
                            .border_color(rgb(palette.divider))
                            .flex()
                            .justify_end()
                            .child(
                                subscription_button(
                                    "net-bypass-save",
                                    locale.message(Message::EnhanceSave),
                                    true,
                                    cx,
                                )
                                .on_click(cx.listener(
                                    |this, _, window, cx| {
                                        this.save_bypass_prefs(window, cx);
                                    },
                                )),
                            ),
                    )
                    .into_any_element()
            }
            NetTab::ServiceTun => {
                let (badge_msg, fg, bg, detail, note) = match self.inspection.as_ref() {
                    Some(info) => {
                        let (msg, fg, bg) = match info.state {
                            ServiceState::Running => (
                                Message::NetAdvServiceRunning,
                                palette.good,
                                palette.good_fill,
                            ),
                            ServiceState::Installed => (
                                Message::NetAdvServiceInstalled,
                                palette.up,
                                palette.warn_fill,
                            ),
                            ServiceState::NotInstalled => (
                                Message::NetAdvServiceNotInstalled,
                                palette.muted,
                                palette.canvas,
                            ),
                            ServiceState::Unsupported => {
                                (Message::Unavailable, palette.muted, palette.canvas)
                            }
                        };
                        (msg, fg, bg, info.detail.clone(), info.platform_note)
                    }
                    None => (
                        Message::SystemProxyChecking,
                        palette.accent,
                        palette.accent_fill,
                        locale.message(Message::SystemProxyChecking).to_owned(),
                        "",
                    ),
                };
                let unit = platform_service_template(&engine_bin);
                let unit_copy = unit.clone();
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(locale.message(Message::NetAdvServiceStatus)),
                                    )
                                    .child(compact_chip(locale.message(badge_msg), fg, bg)),
                            )
                            .child(
                                semantic_secondary_button(
                                    palette,
                                    "net-service-recheck",
                                    locale.message(Message::NetAdvServiceRecheck),
                                )
                                .disabled(self.checking_service)
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.trigger_service_check(cx);
                                    },
                                )),
                            ),
                    )
                    .child(div().text_xs().text_color(rgb(palette.text)).child(detail))
                    .when(!note.is_empty(), |el| {
                        el.child(div().text_xs().text_color(rgb(palette.muted)).child(note))
                    })
                    .child(
                        div().flex().justify_end().child(
                            semantic_secondary_button(
                                palette,
                                "net-copy-systemd-unit",
                                locale.message(Message::NetAdvCopySystemdUnit),
                            )
                            .on_click(move |_, window, cx| {
                                notice::copy(
                                    unit_copy.clone(),
                                    locale,
                                    Message::NetAdvUnitCopied,
                                    window,
                                    cx,
                                );
                            }),
                        ),
                    )
                    .child(
                        div()
                            .id("net-systemd-preview")
                            .max_h(window.viewport_size().height * 0.24)
                            .overflow_y_scroll()
                            .rounded_md()
                            .border_1()
                            .border_color(rgb(palette.line))
                            .bg(rgb(palette.canvas))
                            .p_2()
                            .text_xs()
                            .font_family(typography::mono_font(cx))
                            .child(unit),
                    )
                    .into_any_element()
            }
        };

        div().flex().flex_col().gap_3().child(tabs).child(body)
    }
}

impl Paw {
    pub(super) fn open_network_advanced_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let palette = self.content_palette();
        let locale = self.locale;
        let owner = cx.entity();
        let prefs = self.preferences.network_advanced().clone();
        let initial_bypass = prefs.effective_bypass().join("\n");
        let bypass_input =
            cx.new(|cx| TextareaState::new(window, cx).default_value(initial_bypass));
        let panel = cx.new(|cx| {
            cx.observe(&owner, |_: &mut NetworkAdvancedPanel, _, cx| cx.notify())
                .detach();
            let mut panel = NetworkAdvancedPanel {
                owner,
                tab: NetTab::Runtime,
                bypass_input,
                inspection: None,
                checking_service: false,
            };
            panel.trigger_service_check(cx);
            panel
        });
        let title = locale.message(Message::NetAdvTitle);
        window.open_dialog(cx, move |dialog, _, _| {
            dialog::themed(dialog, title, px(620.), palette).child(panel.clone())
        });
    }
}
