use super::super::*;
use crate::preferences::{LanguagePreference, ProxyShell};
use crate::view::settings_search::{self, SettingTarget};
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use meow_paw::i18n::system_locale;
use std::path::Path;

pub(in crate::view) fn open_directory_in_file_manager(path: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(path)?;
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut cmd = std::process::Command::new("open");
        cmd.arg(path);
        cmd
    };
    #[cfg(target_os = "linux")]
    let mut command = {
        let mut cmd = std::process::Command::new("xdg-open");
        cmd.arg(path);
        cmd
    };
    #[cfg(windows)]
    let mut command = {
        let mut cmd = std::process::Command::new("explorer");
        cmd.arg(path);
        cmd
    };
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = path;
        return Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "Opening folders is not supported on this platform",
        ));
    }
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        command
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()?;
        Ok(())
    }
}

const START_PAGE_CHOICES: [(&str, Message); 8] = [
    ("home", Message::Home),
    ("proxies", Message::Proxies),
    ("profiles", Message::Profiles),
    ("connections", Message::Connections),
    ("rules", Message::Rules),
    ("logs", Message::Logs),
    ("unlock", Message::Unlock),
    ("settings", Message::Settings),
];

fn settings_choice<T: Copy + Eq + 'static>(
    id: &'static str,
    label: &'static str,
    selected: T,
    choices: Vec<(T, &'static str)>,
    save: fn(&mut Preferences, T) -> std::io::Result<()>,
    paw: &Paw,
    cx: &Context<Paw>,
) -> impl IntoElement {
    let selected_label = choices
        .iter()
        .find(|(value, _)| *value == selected)
        .map_or(choices[0].1, |(_, title)| *title);
    let palette = paw.content_palette();
    let locale = paw.locale;
    let owner = cx.weak_entity();
    Button::new(id)
        .small()
        .w(px(130.))
        .h(px(30.))
        .accessibility_label(format!("{label}: {selected_label}"))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .w_full()
                .gap_2()
                .child(selected_label)
                .child(line_icon("icons/chevron-down.svg", palette.muted, 13.)),
        )
        .dropdown_menu_with_anchor(Anchor::BottomRight, move |menu, _, _| {
            choices.iter().fold(menu, |menu, &(value, title)| {
                let owner = owner.clone();
                menu.item(
                    PopupMenuItem::new(title)
                        .checked(value == selected)
                        .on_click(move |_, window, cx| {
                            let _ = owner.update(cx, |paw, cx| {
                                if save(&mut paw.preferences, value).is_err() {
                                    notice::report(
                                        id,
                                        locale,
                                        Err(Message::SettingsSaveFailed),
                                        window,
                                        cx,
                                    );
                                }
                                cx.notify();
                            });
                        }),
                )
            })
        })
}

impl Paw {
    pub(in crate::view) fn proxy_env_command(&self) -> String {
        let port = self.state().1.unwrap_or_else(|| {
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            {
                self.preferences.mixed_port()
            }
            #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
            {
                meow_paw::engine::session::DEFAULT_MIXED_PORT
            }
        });
        self.preferences.proxy_shell().command(port)
    }

    pub(in crate::view) fn apply_language(
        &mut self,
        choice: LanguagePreference,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.preferences.has_persistent_file() && self.preferences.language() != choice {
            if self.preferences.set_language(choice).is_err() {
                self.language_save_failed = true;
                cx.notify();
                return;
            }
            self.language_save_failed = false;
        } else {
            self.language_save_failed = false;
        }
        let next_locale = Locale::select(choice.locale_name(), system_locale().as_deref());
        self.locale = next_locale;
        window.set_window_title(next_locale.message(Message::AppTitle));
        if let Some(tray) = cx.try_global::<crate::tray::SettingsSignals>() {
            tray.0.set_locale(next_locale);
        }
        if let Some(input) = &self.subscription_url {
            input.update(cx, |input, cx| {
                input.set_placeholder(next_locale.message(Message::SubscriptionUrl), window, cx);
            });
        }
        self.settings_query.update(cx, |input, cx| {
            input.set_placeholder(next_locale.message(Message::SearchSettings), window, cx);
        });
        self.profile_filter.update(cx, |input, cx| {
            input.set_placeholder(next_locale.message(Message::ProfileNameFilter), window, cx);
        });
        let filter_label = next_locale.message(Message::Filter);
        self.rule_filter.update(cx, |input, cx| {
            input.set_placeholder(filter_label, window, cx);
        });
        self.connection_filter.update(cx, |input, cx| {
            input.set_placeholder(filter_label, window, cx);
        });
        self.log_filter.update(cx, |input, cx| {
            input.set_placeholder(filter_label, window, cx);
        });
        self.default_probe_timeout_input.update(cx, |input, cx| {
            input.set_placeholder("5000", window, cx);
        });
        #[cfg(any(target_os = "linux", windows))]
        for tools in self.group_route_tools.values() {
            if let Some(filter_input) = tools.filter.as_ref() {
                filter_input.input.update(cx, |input, cx| {
                    input.set_placeholder(
                        next_locale.message(Message::ProxyFilterPlaceholder),
                        window,
                        cx,
                    );
                });
            }
        }
        cx.notify();
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    pub(in crate::view) fn save_mixed_port_setting(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let value = self.mixed_port_input.read(cx).value();
        let result = match value.trim().parse::<std::num::NonZeroU16>() {
            Err(_) => Err(Message::MixedProxyPortInvalid),
            Ok(port) => match self.preferences.save_mixed_port(port) {
                Err(_) => Err(Message::MixedProxyPortSaveFailed),
                Ok(()) => {
                    if !self.preferences.has_mixed_port_override()
                        && let Some(desktop) = &self.desktop
                    {
                        desktop.set_next_mixed_port(port);
                    }
                    Ok(Message::MixedProxyPortSaved)
                }
            },
        };
        self.mixed_port_notice = Some(notice::report(
            "save-mixed-port",
            self.locale,
            result,
            window,
            cx,
        ));
        cx.notify();
    }

    pub(in crate::view) fn save_default_probe_settings(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let url_raw = self.default_probe_url_input.read(cx).value();
        let timeout_raw = self.default_probe_timeout_input.read(cx).value();
        let parsed_timeout = timeout_raw
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|ms| (500..=15_000).contains(ms));
        let url_trimmed = url_raw.trim();
        let url_valid =
            url_trimmed.is_empty() || meow_paw::app::parse_probe_url(url_trimmed).is_some();
        let result = match (url_valid, parsed_timeout) {
            (true, Some(timeout)) => {
                let url_opt = (!url_trimmed.is_empty()).then_some(url_trimmed);
                if self.preferences.set_default_probe(url_opt, timeout).is_ok() {
                    let effective = self
                        .preferences
                        .default_probe_url()
                        .unwrap_or(route_controls::DEFAULT_PROBE_URL)
                        .to_owned();
                    self.probe_url.update(cx, |input, cx| {
                        input.set_value(effective, window, cx);
                    });
                    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
                    if let Some(desktop) = &self.desktop {
                        desktop.set_probe_timeout_ms(timeout);
                    }
                    window.close_dialog(cx);
                    Ok(Message::DefaultProbeSaved)
                } else {
                    Err(Message::DefaultProbeInvalid)
                }
            }
            _ => Err(Message::DefaultProbeInvalid),
        };
        notice::report("save-default-probe", self.locale, result, window, cx);
        cx.notify();
    }

    pub(in crate::view) fn jump_to_setting(
        &mut self,
        target: SettingTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.settings_highlight = Some(target);
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        {
            self.settings_port_shortcut = false;
        }

        let anchor_target = if target == SettingTarget::DefaultProbeTimeout {
            SettingTarget::DefaultProbe
        } else {
            target
        };
        if let Some(anchor) = self.settings_anchors.get(&anchor_target) {
            anchor.scroll_to(window, cx);
        }
        match target {
            SettingTarget::MixedProxyPort => {
                #[cfg(any(target_os = "linux", target_os = "macos", windows))]
                self.mixed_port_input.focus_handle(cx).focus(window, cx);
            }
            SettingTarget::DefaultProbe | SettingTarget::DefaultProbeTimeout => {
                self.open_default_probe_dialog(
                    target == SettingTarget::DefaultProbeTimeout,
                    window,
                    cx,
                );
            }
            SettingTarget::Dns => self.open_dns_merge_dialog(window, cx),
            SettingTarget::NetworkAdvanced => self.open_network_advanced_dialog(window, cx),
            SettingTarget::BackupAndRestore if self.preferences.config_dir().is_some() => {
                self.open_backup_dialog(window, cx);
            }
            SettingTarget::Language => self.language_choice_focus[0].focus(window, cx),
            SettingTarget::EngineExecutable if self.can_change_binary() => {
                self.engine_browse_focus.focus(window, cx);
            }
            _ => self.settings_row_focus.focus(window, cx),
        }
        cx.notify();
    }

    fn open_default_probe_dialog(
        &mut self,
        focus_timeout: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let palette = self.content_palette();
        let locale = self.locale;
        let url = self.default_probe_url_input.clone();
        let timeout = self.default_probe_timeout_input.clone();
        let current_url = self
            .preferences
            .default_probe_url()
            .unwrap_or(route_controls::DEFAULT_PROBE_URL)
            .to_owned();
        let current_timeout = self.preferences.default_probe_timeout_ms().to_string();
        url.update(cx, |state, cx| state.set_value(current_url, window, cx));
        timeout.update(cx, |state, cx| state.set_value(current_timeout, window, cx));
        let focus = if focus_timeout {
            timeout.focus_handle(cx)
        } else {
            url.focus_handle(cx)
        };
        let owner = cx.entity();
        window.open_dialog(cx, move |dialog, _, _| {
            let owner = owner.clone();
            dialog::themed(
                dialog,
                locale.message(Message::DefaultProbeUrl),
                px(520.),
                palette,
            )
            .on_ok(|_, _, _| false)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(palette.muted))
                            .child(locale.message(Message::DefaultProbeUrlDescription)),
                    )
                    .child(
                        Input::new(&url)
                            .id("default-probe-url")
                            .aria_label(locale.message(Message::DefaultProbeUrl)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(locale.message(Message::DefaultProbeTimeout))
                            .child(
                                div().w(px(120.)).child(
                                    Input::new(&timeout)
                                        .id("default-probe-timeout")
                                        .aria_label(locale.message(Message::DefaultProbeTimeout)),
                                ),
                            ),
                    ),
            )
            .footer(
                semantic_secondary_button(
                    palette,
                    "save-default-probe",
                    locale.message(Message::DefaultProbeSave),
                )
                .on_click(move |_, window, cx| {
                    owner.update(cx, |paw, cx| paw.save_default_probe_settings(window, cx))
                }),
            )
        });
        window.on_next_frame(move |window, cx| focus.focus(window, cx));
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    pub(in crate::view) fn handle_settings_search_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.page != Page::Settings || !self.settings_query.focus_handle(cx).is_focused(window) {
            return false;
        }
        let query = self.settings_query.read(cx).value();
        let hits = settings_search::search_items(self.locale, &query);
        if hits.is_empty() {
            if key == "escape" && (!query.is_empty() || self.settings_port_shortcut) {
                self.settings_highlight = None;
                self.settings_port_shortcut = false;
                self.settings_query.update(cx, |input, cx| {
                    input.set_value("", window, cx);
                });
                cx.notify();
                return true;
            }
            return false;
        }
        match key {
            "down" => {
                self.settings_search_selected = (self.settings_search_selected + 1) % hits.len();
                cx.notify();
                true
            }
            "up" => {
                self.settings_search_selected = if self.settings_search_selected == 0 {
                    hits.len() - 1
                } else {
                    self.settings_search_selected - 1
                };
                cx.notify();
                true
            }
            "enter" => {
                let idx = self.settings_search_selected.min(hits.len() - 1);
                let target = hits[idx].target;
                self.jump_to_setting(target, window, cx);
                true
            }
            "escape" => {
                self.settings_highlight = None;
                self.settings_port_shortcut = false;
                self.settings_query.update(cx, |input, cx| {
                    input.set_value("", window, cx);
                });
                cx.notify();
                true
            }
            _ => false,
        }
    }

    pub(in crate::view) fn settings(&self, wide: bool, cx: &mut Context<Self>) -> Div {
        let palette = self.content_palette();
        let highlight = self.settings_highlight;
        let highlight_wrap = |target: SettingTarget, inner: Div| -> Div {
            let selected = highlight == Some(target)
                || target == SettingTarget::DefaultProbe
                    && highlight == Some(SettingTarget::DefaultProbeTimeout);
            div().child(
                div()
                    .id(("settings-target", target as usize))
                    .test_support()
                    .anchor_scroll(self.settings_anchors.get(&target).cloned())
                    .when(selected, |row| {
                        row.track_focus(&self.settings_row_focus)
                            .rounded_md()
                            .bg(rgb(palette.accent_fill))
                    })
                    .child(inner),
            )
        };

        let (phase, port) = self.state();
        // 1. SYSTEM CARD (Keep TunMode + SystemProxy at exact top position for smoke invariants)
        let system = settings_card(
            palette,
            self.locale.message(Message::System),
            "icons/settings.svg",
        )
        .id("settings-system-card")
        .test_support()
        .child(highlight_wrap(
            SettingTarget::TunMode,
            form_row(
                palette,
                self.locale.message(Message::TunMode),
                self.locale.message(Message::TunDescription),
                chip(
                    self.locale.message(Message::Unavailable),
                    palette.muted,
                    palette.canvas,
                ),
            ),
        ));
        #[cfg(any(
            target_os = "linux",
            windows,
            all(target_os = "macos", feature = "macos-proxy-preview")
        ))]
        let system = system.child(div().id("settings-system-proxy").test_support().child(
            highlight_wrap(SettingTarget::SystemProxy, self.system_proxy_settings(cx)),
        ));
        let system = system
            .child(highlight_wrap(
                SettingTarget::LocalListener,
                form_row(
                    palette,
                    self.locale.message(Message::LocalListener),
                    self.locale.message(Message::ListenerDescription),
                    chip(
                        self.locale.message(Message::Loopback),
                        palette.muted,
                        palette.canvas,
                    ),
                ),
            ))
            .child(highlight_wrap(
                SettingTarget::CopyProxyEnv,
                settings_value_row(
                    palette,
                    self.locale.message(Message::ProxyEnvironment),
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(settings_choice(
                            "proxy-env-shell",
                            self.locale.message(Message::ProxyEnvironment),
                            self.preferences.proxy_shell(),
                            ProxyShell::ALL.map(|shell| (shell, shell.label())).to_vec(),
                            Preferences::set_proxy_shell,
                            self,
                            cx,
                        ))
                        .child(
                            Button::new("copy-proxy-env")
                                .small()
                                .w(px(30.))
                                .h(px(30.))
                                .child(line_icon("icons/copy.svg", palette.text, 15.))
                                .accessibility_label(self.locale.message(Message::CopyProxyEnv))
                                .tooltip(self.locale.message(Message::CopyProxyEnv))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    notice::copy(
                                        this.proxy_env_command(),
                                        this.locale,
                                        Message::ProxyEnvCopied,
                                        window,
                                        cx,
                                    );
                                })),
                        ),
                ),
            ))
            .child(highlight_wrap(
                SettingTarget::NetworkAdvanced,
                settings_value_row(
                    palette,
                    self.locale.message(Message::NetAdvTitle),
                    semantic_secondary_button(
                        palette,
                        "settings-open-net-advanced",
                        self.locale.message(Message::NetAdvOpenDialog),
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_network_advanced_dialog(window, cx)
                    })),
                ),
            ))
            .child(highlight_wrap(
                SettingTarget::Dns,
                settings_value_row(
                    palette,
                    self.locale.message(Message::SettingsDns),
                    semantic_secondary_button(
                        palette,
                        "settings-open-dns",
                        self.locale.message(Message::NetAdvOpenDialog),
                    )
                    .on_click(
                        cx.listener(|this, _, window, cx| this.open_dns_merge_dialog(window, cx)),
                    ),
                ),
            ));

        // 2. ENGINE CARD
        let binary = self.binary.as_ref().map_or_else(
            || self.locale.message(Message::NoExecutableSelected).into(),
            |p| p.display().to_string(),
        );
        let shown_path = binary.clone();
        let path_detail = div()
            .id("engine-path-preview")
            .min_w_0()
            .truncate()
            .child(shown_path.clone())
            .when(self.binary.is_some(), |detail| {
                detail.tooltip(move |window, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(shown_path.clone()).build(window, cx)
                })
            });
        let status = self
            .locale
            .message(session_affordance::phase_message(phase));
        let config_dir = self.preferences.config_dir();
        let config_dir_label = config_dir.as_ref().map_or_else(
            || {
                self.locale
                    .message(Message::ConfigDirUnavailable)
                    .to_owned()
            },
            |dir| dir.display().to_string(),
        );
        let engine = settings_card(
            palette,
            self.locale.message(Message::MeowEngine),
            "icons/server.svg",
        )
        .child(highlight_wrap(
            SettingTarget::EngineSession,
            settings_value_row(
                palette,
                self.locale.message(Message::EngineSession),
                session_affordance::status_chip(
                    palette,
                    status,
                    session_affordance::phase_color(palette, phase),
                    port.is_some(),
                ),
            ),
        ))
        .child(highlight_wrap(
            SettingTarget::EngineExecutable,
            form_row_with_detail(
                palette,
                self.locale.message(Message::MeowExecutable),
                path_detail,
                if self.can_change_binary() || self.file_picker.waiting(file_picker::Kind::Engine) {
                    subscription_button(
                        "select-binary",
                        self.file_picker_caption(file_picker::Kind::Engine, Message::Browse),
                        false,
                        cx,
                    )
                    .track_focus(&self.engine_browse_focus)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.engine_browse_focus.focus(window, cx);
                        this.choose_file(file_picker::Kind::Engine, cx);
                    }))
                    .into_any_element()
                } else {
                    chip(
                        self.locale.message(Message::EngineLocked),
                        palette.muted,
                        palette.canvas,
                    )
                    .into_any_element()
                },
            ),
        ))
        .when_some(
            self.file_picker_status(file_picker::Kind::Engine),
            |engine, notice| engine.child(div().px_4().pb_3().child(notice)),
        )
        .when(self.binary.is_some(), |engine| {
            engine.child(
                div()
                    .mx_4()
                    .pb_3()
                    .child(
                        subscription_button(
                            "engine-path-reveal",
                            if self.show_engine_path {
                                self.locale.message(Message::HideFullPath)
                            } else {
                                self.locale.message(Message::ShowFullPath)
                            },
                            false,
                            cx,
                        )
                        .track_focus(&self.engine_reveal_focus)
                        .aria_expanded(self.show_engine_path)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.engine_reveal_focus.focus(window, cx);
                            this.show_engine_path = !this.show_engine_path;
                            cx.notify();
                        })),
                    )
                    .when(self.show_engine_path, |row| {
                        row.child(
                            div()
                                .mt_2()
                                .min_w_0()
                                .text_xs()
                                .text_color(rgb(palette.muted))
                                .child(binary.clone()),
                        )
                        .child(
                            subscription_button(
                                "engine-path-copy",
                                self.locale.message(Message::CopyPath),
                                false,
                                cx,
                            )
                            .track_focus(&self.engine_copy_focus)
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.engine_copy_focus.focus(window, cx);
                                    notice::copy(
                                        binary.clone(),
                                        this.locale,
                                        Message::EnginePathCopied,
                                        window,
                                        cx,
                                    );
                                },
                            )),
                        )
                    }),
            )
        });
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        let port_field = div()
            .id("settings-mixed-port")
            .test_support()
            .anchor_scroll(
                self.settings_anchors
                    .get(&SettingTarget::MixedProxyPort)
                    .cloned(),
            )
            .mx_4()
            .py_3()
            .border_t_1()
            .border_color(rgb(if highlight == Some(SettingTarget::MixedProxyPort) {
                palette.accent
            } else {
                palette.divider
            }))
            .when(highlight == Some(SettingTarget::MixedProxyPort), |el| {
                el.mx_2()
                    .px_2()
                    .rounded_lg()
                    .bg(rgb(palette.accent_fill))
                    .border_1()
                    .border_color(rgb(palette.accent))
            })
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .child(self.locale.message(Message::MixedProxyPort)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(palette.muted))
                    .child(self.locale.message(Message::MixedProxyPortHelp)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().w(px(125.)).child(Input::new(&self.mixed_port_input)))
                    .child(
                        subscription_button(
                            "save-mixed-port",
                            self.locale.message(Message::MixedProxyPortSave),
                            false,
                            cx,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.save_mixed_port_setting(window, cx);
                        })),
                    ),
            )
            .when(self.preferences.has_mixed_port_override(), |row| {
                row.child(
                    div()
                        .text_xs()
                        .text_color(rgb(palette.muted))
                        .child(self.locale.message(Message::MixedProxyPortCli)),
                )
            })
            .when_some(self.mixed_port_notice, |row, notice| {
                row.child(div().text_xs().child(self.locale.message(notice)))
            });
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        let (engine, port_shortcut) = if self.settings_port_shortcut {
            (engine, Some(port_field))
        } else {
            (engine.child(port_field), None)
        };
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        let port_shortcut: Option<Stateful<Div>> = None;

        let engine = engine.child(highlight_wrap(
            SettingTarget::OpenConfigDir,
            form_row_with_detail(
                palette,
                self.locale.message(Message::OpenConfigDir),
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(self.locale.message(Message::OpenConfigDirDescription))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(palette.muted))
                            .truncate()
                            .child(config_dir_label),
                    ),
                subscription_button(
                    "open-config-dir",
                    self.locale.message(Message::OpenConfigDir),
                    false,
                    cx,
                )
                .disabled(config_dir.is_none())
                .on_click(cx.listener(move |this, _, window, cx| {
                    let result = match config_dir.as_ref() {
                        Some(dir) => match open_directory_in_file_manager(dir) {
                            Ok(()) => Ok(Message::ConfigDirOpened),
                            Err(_) => Err(Message::ConfigDirOpenFailed),
                        },
                        None => Err(Message::ConfigDirUnavailable),
                    };
                    notice::report("open-config-dir", this.locale, result, window, cx);
                })),
            ),
        ));

        // 3. BASIC CARD (Language live switch, Theme, Reduce Motion, Default Start Page, Default Probe, Sidebar)
        let saved_language = self.preferences.language();
        let can_save_language = self.preferences.has_persistent_file();
        let language_name = |language| match language {
            LanguagePreference::System => self.locale.message(Message::LanguageSystem),
            LanguagePreference::En => "English",
            LanguagePreference::ZhCn => "简体中文",
        };
        let reduce_motion = self.preferences.reduce_motion();
        let sidebar_collapsed = self.preferences.sidebar_collapsed();
        let basic = settings_card(
            palette,
            self.locale.message(Message::SettingsBasic),
            "icons/globe.svg",
        )
        .child(highlight_wrap(
            SettingTarget::Language,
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
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(self.locale.message(Message::Language)),
                                )
                                .child(
                                    div()
                                        .mt_1()
                                        .text_xs()
                                        .text_color(rgb(palette.muted))
                                        .child(self.locale.message(Message::LanguageLiveApplied)),
                                ),
                        )
                        .child(
                            segmented_trough(palette)
                                .id("language-options")
                                .role(Role::Group)
                                .aria_label(self.locale.message(Message::SavedLanguage))
                                .flex_shrink_0()
                                .children(
                                    [
                                        LanguagePreference::System,
                                        LanguagePreference::En,
                                        LanguagePreference::ZhCn,
                                    ]
                                    .into_iter()
                                    .enumerate()
                                    .map(|(index, choice)| {
                                        let selected = if can_save_language {
                                            choice == saved_language
                                        } else {
                                            matches!(
                                                (choice, self.locale),
                                                (LanguagePreference::En, Locale::En)
                                                    | (LanguagePreference::ZhCn, Locale::ZhCn)
                                            )
                                        };
                                        segmented_item(
                                            palette,
                                            ("language-choice", index),
                                            language_name(choice),
                                            selected,
                                            false,
                                        )
                                        .track_focus(&self.language_choice_focus[index])
                                        .on_click(
                                            cx.listener(move |this, _, window, cx| {
                                                this.language_choice_focus[index].focus(window, cx);
                                                this.apply_language(choice, window, cx);
                                            }),
                                        )
                                    }),
                                ),
                        ),
                )
                .when(!can_save_language, |el| {
                    el.child(
                        div()
                            .text_xs()
                            .text_color(rgb(palette.muted))
                            .child(self.locale.message(Message::LanguageUnavailable)),
                    )
                })
                .when(self.language_save_failed, |el| {
                    el.child(
                        div()
                            .text_sm()
                            .text_color(rgb(palette.error))
                            .child(self.locale.message(Message::LanguageSaveFailed)),
                    )
                }),
        ))
        .child(highlight_wrap(
            SettingTarget::Theme,
            self.theme_settings(cx),
        ))
        .child(highlight_wrap(
            SettingTarget::ReduceMotion,
            form_row(
                palette,
                self.locale.message(Message::ReduceMotion),
                self.locale.message(Message::ReduceMotionDescription),
                gpui_kit::component::switch::Switch::new("reduce-motion")
                    .accessibility_label(self.locale.message(Message::ReduceMotion))
                    .checked(reduce_motion)
                    .on_change(cx.listener(|this, next: &bool, _, cx| {
                        this.motion_save_failed =
                            this.preferences.set_reduce_motion(*next).is_err();
                        if !this.motion_save_failed {
                            theme::sync_motion(*next, cx);
                        }
                        cx.notify();
                    })),
            ),
        ))
        .when(self.motion_save_failed, |el| {
            el.child(
                div()
                    .px_4()
                    .pb_3()
                    .text_sm()
                    .text_color(rgb(palette.error))
                    .child(self.locale.message(Message::ReduceMotionSaveFailed)),
            )
        })
        .child(highlight_wrap(
            SettingTarget::DefaultStartPage,
            settings_value_row(
                palette,
                self.locale.message(Message::DefaultStartPage),
                settings_choice(
                    "settings-start-page",
                    self.locale.message(Message::DefaultStartPage),
                    START_PAGE_CHOICES
                        .iter()
                        .find(|(key, _)| Some(*key) == self.preferences.default_start_page())
                        .map_or("home", |(key, _)| *key),
                    START_PAGE_CHOICES
                        .iter()
                        .map(|&(key, title)| (key, self.locale.message(title)))
                        .collect(),
                    |prefs, page| prefs.set_default_start_page((page != "home").then_some(page)),
                    self,
                    cx,
                ),
            ),
        ))
        .child(highlight_wrap(
            SettingTarget::DefaultProbe,
            settings_value_row(
                palette,
                self.locale.message(Message::DefaultProbeUrl),
                semantic_secondary_button(
                    palette,
                    "settings-open-default-probe",
                    self.locale.message(Message::NetAdvOpenDialog),
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open_default_probe_dialog(false, window, cx)
                })),
            ),
        ))
        .child(highlight_wrap(
            SettingTarget::SidebarLayout,
            form_row(
                palette,
                self.locale.message(Message::SidebarLayout),
                self.locale.message(Message::SidebarLayoutDescription),
                gpui_kit::component::switch::Switch::new("settings-sidebar-compact")
                    .accessibility_label(self.locale.message(Message::SidebarLayout))
                    .checked(sidebar_collapsed)
                    .on_change(cx.listener(|this, next: &bool, window, cx| {
                        if this.preferences.set_sidebar_collapsed(*next).is_err() {
                            notice::report(
                                "settings-sidebar-compact",
                                this.locale,
                                Err(Message::NavigationSaveFailed),
                                window,
                                cx,
                            );
                        }
                        cx.notify();
                    })),
            ),
        ));

        // 4. ADVANCED CARD
        let (tray_status, tray_detail, tray_ready) =
            crate::tray::settings_messages(cx.try_global::<crate::tray::SettingsSignals>());
        let autostart_enabled = self.preferences.autostart();
        let silent_start_enabled = self.preferences.silent_start();
        let lightweight_enabled = self.preferences.lightweight_mode();
        let has_config_dir = self.preferences.config_dir().is_some();
        let advanced = settings_card(
            palette,
            self.locale.message(Message::SettingsAdvanced),
            "icons/list-filter.svg",
        )
        .child(highlight_wrap(
            SettingTarget::BackupAndRestore,
            form_row(
                palette,
                self.locale.message(Message::BackupAndRestore),
                self.locale.message(Message::BackupAndRestoreDescription),
                subscription_button(
                    "settings-open-backup",
                    self.locale.message(Message::BackupOpenDialog),
                    false,
                    cx,
                )
                .disabled(!has_config_dir)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open_backup_dialog(window, cx);
                })),
            ),
        ))
        .child(highlight_wrap(
            SettingTarget::Autostart,
            form_row(
                palette,
                self.locale.message(Message::LifecycleAutostart),
                self.locale.message(Message::LifecycleAutostartDescription),
                gpui_kit::component::switch::Switch::new("settings-autostart")
                    .accessibility_label(self.locale.message(Message::LifecycleAutostart))
                    .checked(autostart_enabled)
                    .on_change(cx.listener(|this, next: &bool, window, cx| {
                        let silent = this.preferences.silent_start();
                        match meow_paw::lifecycle::set_autostart(*next, silent) {
                            Ok(()) => {
                                if this.preferences.set_autostart(*next).is_err() {
                                    notice::report(
                                        "settings-autostart",
                                        this.locale,
                                        Err(Message::SettingsSaveFailed),
                                        window,
                                        cx,
                                    );
                                }
                            }
                            Err(_) => {
                                notice::report(
                                    "settings-autostart",
                                    this.locale,
                                    Err(Message::LifecycleAutostartFailed),
                                    window,
                                    cx,
                                );
                            }
                        }
                        cx.notify();
                    })),
            ),
        ))
        .child(highlight_wrap(
            SettingTarget::SilentStart,
            form_row(
                palette,
                self.locale.message(Message::LifecycleSilentStart),
                self.locale
                    .message(Message::LifecycleSilentStartDescription),
                gpui_kit::component::switch::Switch::new("settings-silent-start")
                    .accessibility_label(self.locale.message(Message::LifecycleSilentStart))
                    .checked(silent_start_enabled)
                    .on_change(cx.listener(|this, next: &bool, window, cx| {
                        if this.preferences.set_silent_start(*next).is_err() {
                            notice::report(
                                "settings-silent-start",
                                this.locale,
                                Err(Message::SettingsSaveFailed),
                                window,
                                cx,
                            );
                        } else if this.preferences.autostart()
                            && meow_paw::lifecycle::set_autostart(true, *next).is_err()
                        {
                            notice::report(
                                "settings-silent-start",
                                this.locale,
                                Err(Message::LifecycleAutostartFailed),
                                window,
                                cx,
                            );
                        }
                        cx.notify();
                    })),
            ),
        ))
        .child(highlight_wrap(
            SettingTarget::LightweightMode,
            form_row(
                palette,
                self.locale.message(Message::LifecycleLightweightMode),
                self.locale
                    .message(Message::LifecycleLightweightModeDescription),
                gpui_kit::component::switch::Switch::new("settings-lightweight-mode")
                    .accessibility_label(self.locale.message(Message::LifecycleLightweightMode))
                    .checked(lightweight_enabled)
                    .on_change(cx.listener(|this, next: &bool, window, cx| {
                        if this.preferences.set_lightweight_mode(*next).is_err() {
                            notice::report(
                                "settings-lightweight-mode",
                                this.locale,
                                Err(Message::SettingsSaveFailed),
                                window,
                                cx,
                            );
                        }
                        cx.notify();
                    })),
            ),
        ))
        .child(highlight_wrap(
            SettingTarget::LogFiles,
            form_row(
                palette,
                self.locale.message(Message::LifecycleLogFiles),
                self.locale.message(Message::LifecycleLogFilesDescription),
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        subscription_button(
                            "settings-export-logs",
                            self.locale.message(Message::LifecycleExportLogs),
                            false,
                            cx,
                        )
                        .disabled(!has_config_dir)
                        .on_click(cx.listener(|this, _, window, cx| {
                            let result = match this.preferences.config_dir() {
                                Some(dir) => {
                                    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
                                    let lines: Vec<String> = this
                                        .snapshot
                                        .logs
                                        .as_ref()
                                        .map(|h| {
                                            h.recent()
                                                .into_iter()
                                                .map(|e| {
                                                    format!(
                                                        "[{}] [{}] {}",
                                                        e.time, e.level, e.message
                                                    )
                                                })
                                                .collect()
                                        })
                                        .unwrap_or_default();
                                    #[cfg(not(any(
                                        target_os = "linux",
                                        target_os = "macos",
                                        windows
                                    )))]
                                    let lines: Vec<String> = Vec::new();
                                    match meow_paw::backup::export_log_lines(&dir, &lines) {
                                        Ok(_) => Ok(Message::LifecycleLogsExported),
                                        Err(_) => Err(Message::BackupFailed),
                                    }
                                }
                                None => Err(Message::ConfigDirUnavailable),
                            };
                            notice::report("export-logs", this.locale, result, window, cx);
                        })),
                    )
                    .child(
                        subscription_button(
                            "settings-clear-logs",
                            self.locale.message(Message::LifecycleClearLogs),
                            false,
                            cx,
                        )
                        .disabled(!has_config_dir)
                        .on_click(cx.listener(|this, _, window, cx| {
                            let result = match this.preferences.config_dir() {
                                Some(dir) => match meow_paw::backup::clear_log_files(&dir) {
                                    Ok(_) => Ok(Message::LifecycleLogsCleared),
                                    Err(_) => Err(Message::BackupFailed),
                                },
                                None => Err(Message::ConfigDirUnavailable),
                            };
                            notice::report("clear-logs", this.locale, result, window, cx);
                        })),
                    ),
            ),
        ))
        .child(highlight_wrap(
            SettingTarget::TrayBehavior,
            form_row(
                palette,
                self.locale.message(Message::TrayBehavior),
                self.locale.message(tray_detail),
                chip(
                    self.locale.message(tray_status),
                    if tray_ready {
                        palette.accent
                    } else {
                        palette.muted
                    },
                    if tray_ready {
                        palette.accent_fill
                    } else {
                        palette.canvas
                    },
                ),
            ),
        ))
        .child(highlight_wrap(
            SettingTarget::ApplicationVersion,
            settings_value_row(
                palette,
                self.locale.message(Message::ApplicationVersion),
                chip(
                    format!("{} · {}", env!("CARGO_PKG_VERSION"), std::env::consts::OS),
                    palette.muted,
                    palette.canvas,
                ),
            ),
        ))
        .child(highlight_wrap(
            SettingTarget::QuitApplication,
            form_row(
                palette,
                self.locale.message(Message::QuitApplication),
                self.locale.message(Message::QuitDescription),
                danger_button(palette, "quit-paw", self.locale.message(Message::QuitPaw))
                    .h(px(32.))
                    .on_click(cx.listener(|this, _, _, cx| this.request_quit(cx))),
            ),
        ));

        let query = self.settings_query.read(cx).value();
        let search_hits = settings_search::search_items(self.locale, &query);
        let visible = settings_search::Visibility::from_query(self.locale, &query);
        let has_shortcut = port_shortcut.is_some();
        let engine = visible.engine.then(|| engine.into_any_element());
        let system = visible.system.then(|| system.into_any_element());
        let (first, second) = if has_shortcut {
            (engine, system)
        } else {
            (system, engine)
        };
        let left = has_shortcut || first.is_some() || second.is_some();
        let right = visible.basic || visible.advanced;
        let columns = left && right && wide;
        let no_matches = !left && !right;

        let quick_jump = (!search_hits.is_empty()).then(|| {
            let selected_idx = self.settings_search_selected.min(search_hits.len() - 1);
            themed_card(palette)
                .p_3()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(typography::card_title(
                            palette,
                            self.locale.message(Message::SettingsJumpResults),
                        ))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(palette.muted))
                                .child(self.locale.message(Message::SettingsJumpHint)),
                        ),
                )
                .child(div().flex().flex_wrap().gap_1().children(
                    search_hits.iter().enumerate().map(|(idx, hit)| {
                        let active = idx == selected_idx;
                        let target = hit.target;
                        let label = format!(
                            "{} · {}",
                            self.locale.message(hit.section.title()),
                            self.locale.message(hit.label)
                        );
                        subscription_button(("settings-jump", idx), label, active, cx)
                            .px_2()
                            .py_1()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.settings_search_selected = idx;
                                this.jump_to_setting(target, window, cx);
                            }))
                    }),
                ))
        });

        div()
            .flex()
            .flex_col()
            .gap_3()
            .children(quick_jump)
            .when(no_matches, |page| {
                page.child(
                    themed_card(palette)
                        .text_sm()
                        .text_color(rgb(palette.muted))
                        .child(self.locale.message(Message::NoMatchingSettings)),
                )
            })
            .when(!no_matches, |page| {
                page.child(
                    div()
                        .flex()
                        .gap_3()
                        .items_start()
                        .when(!columns, |layout| layout.flex_col())
                        .when(left, |layout| {
                            layout.child(
                                div()
                                    .min_w_0()
                                    .w_full()
                                    .when(columns, |col| col.flex_1())
                                    .flex()
                                    .flex_col()
                                    .gap_3()
                                    .children(port_shortcut.map(|field| {
                                        settings_card(
                                            palette,
                                            self.locale.message(Message::MixedProxyPort),
                                            "icons/server.svg",
                                        )
                                        .child(field)
                                    }))
                                    .children(first)
                                    .children(second),
                            )
                        })
                        .when(right, |layout| {
                            layout.child(
                                div()
                                    .min_w_0()
                                    .w_full()
                                    .when(columns, |col| col.flex_1())
                                    .flex()
                                    .flex_col()
                                    .gap_3()
                                    .children(visible.basic.then_some(basic))
                                    .children(visible.advanced.then_some(advanced)),
                            )
                        }),
                )
            })
    }
}
