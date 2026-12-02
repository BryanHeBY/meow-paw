//! Local backup/restore history and HTTPS-only WebDAV sync dialog.
use super::*;
use meow_paw::backup::{
    BackupBundle, LocalBackupInfo, WebDavConfig, build_bundle, create_local_backup,
    delete_local_backup, encode_bundle, list_local_backups, read_local_backup, webdav_delete,
    webdav_download, webdav_list_backups, webdav_test, webdav_upload,
};

struct BackupDialogPanel {
    owner: Entity<Paw>,
    config_dir: PathBuf,
    backups: Vec<LocalBackupInfo>,
    remote_backups: Vec<String>,
    webdav_url: Entity<InputState>,
    webdav_user: Entity<InputState>,
    webdav_pass: Entity<InputState>,
    confirm_restore: Option<String>,
    confirm_remote_restore: Option<String>,
    status_text: Option<(String, bool)>,
    busy: bool,
}

impl BackupDialogPanel {
    fn reload_list(&mut self) {
        self.backups = list_local_backups(&self.config_dir);
    }

    fn save_webdav_prefs(&self, cx: &mut Context<Self>) -> WebDavConfig {
        let cfg = WebDavConfig {
            url: self.webdav_url.read(cx).value().trim().to_owned(),
            username: self.webdav_user.read(cx).value().trim().to_owned(),
            auto_interval_hours: self.owner.read(cx).preferences.webdav().auto_interval_hours,
        };
        self.owner.update(cx, |paw, _| {
            let _ = paw.preferences.set_webdav(cfg.clone());
        });
        cfg
    }
}

impl Render for BackupDialogPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let paw = self.owner.read(cx);
        let palette = paw.content_palette();
        let locale = paw.locale;

        let history = if self.backups.is_empty() {
            div()
                .p_3()
                .rounded_md()
                .bg(rgb(palette.canvas))
                .text_xs()
                .text_color(rgb(palette.muted))
                .child(locale.message(Message::BackupHistoryEmpty))
                .into_any_element()
        } else {
            div()
                .id("backup-history-list")
                .max_h(window.viewport_size().height * 0.24)
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_1()
                .children(self.backups.iter().enumerate().map(|(index, item)| {
                    let fname_restore = item.filename.clone();
                    let fname_delete = item.filename.clone();
                    let size_kb = (item.bytes / 1024).max(1);
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .border_1()
                        .border_color(rgb(palette.divider))
                        .bg(rgb(palette.canvas))
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_xs()
                                        .font_family(typography::mono_font(cx))
                                        .child(item.filename.clone()),
                                )
                                .child(
                                    compact_chip(
                                        format!("{size_kb} KB"),
                                        palette.muted,
                                        palette.surface,
                                    )
                                    .font_features(typography::tabular_nums()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    if self.confirm_restore.as_deref()
                                        == Some(item.filename.as_str())
                                    {
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .child(
                                                subscription_button(
                                                    ("backup-restore-confirm", index),
                                                    locale.message(Message::BackupRestore),
                                                    true,
                                                    cx,
                                                )
                                                .disabled(self.busy)
                                                .on_click(cx.listener(
                                                    move |this, _, window, cx| {
                                                        this.confirm_restore = None;
                                                        let res =
                                                            this.owner.update(cx, |paw, cx| {
                                                                paw.restore_local_backup(
                                                                    &this.config_dir,
                                                                    &fname_restore,
                                                                    window,
                                                                    cx,
                                                                )
                                                            });
                                                        let msg = match res {
                                                            Ok(()) => Ok(Message::BackupRestored),
                                                            Err(_) => Err(Message::BackupFailed),
                                                        };
                                                        notice::report(
                                                            "backup-restore",
                                                            locale,
                                                            msg,
                                                            window,
                                                            cx,
                                                        );
                                                        this.status_text = Some(match msg {
                                                            Ok(m) => {
                                                                (locale.message(m).to_owned(), true)
                                                            }
                                                            Err(m) => (
                                                                locale.message(m).to_owned(),
                                                                false,
                                                            ),
                                                        });
                                                        cx.notify();
                                                    },
                                                )),
                                            )
                                            .child(
                                                semantic_secondary_button(
                                                    palette,
                                                    ("backup-restore-cancel", index),
                                                    locale.message(Message::CloseMatchingCancel),
                                                )
                                                .disabled(self.busy)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.confirm_restore = None;
                                                    cx.notify();
                                                })),
                                            )
                                            .into_any_element()
                                    } else {
                                        semantic_secondary_button(
                                            palette,
                                            ("backup-restore", index),
                                            locale.message(Message::BackupRestore),
                                        )
                                        .disabled(self.busy)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.confirm_restore = Some(fname_restore.clone());
                                            cx.notify();
                                        }))
                                        .into_any_element()
                                    },
                                )
                                .child(
                                    ghost_icon_button(
                                        palette,
                                        ("backup-delete", index),
                                        "icons/close.svg",
                                        match locale {
                                            Locale::En => "Delete",
                                            Locale::ZhCn => "删除",
                                        },
                                        self.busy,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            let _ = delete_local_backup(
                                                &this.config_dir,
                                                &fname_delete,
                                            );
                                            this.reload_list();
                                            cx.notify();
                                        },
                                    )),
                                ),
                        )
                }))
                .into_any_element()
        };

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
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child(locale.message(Message::BackupHistoryTitle)),
                    )
                    .child(
                        subscription_button(
                            "backup-create-now",
                            locale.message(Message::BackupCreateLocal),
                            true,
                            cx,
                        )
                        .disabled(self.busy)
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                let res = create_local_backup(&this.config_dir);
                                let msg = match res {
                                    Ok(_) => {
                                        this.reload_list();
                                        Ok(Message::BackupCreated)
                                    }
                                    Err(_) => Err(Message::BackupFailed),
                                };
                                notice::report("backup-create", locale, msg, window, cx);
                                this.status_text = Some(match msg {
                                    Ok(m) => (locale.message(m).to_owned(), true),
                                    Err(m) => (locale.message(m).to_owned(), false),
                                });
                                cx.notify();
                            },
                        )),
                    ),
            )
            .child(history)
            .child(
                div()
                    .pt_3()
                    .border_t_1()
                    .border_color(rgb(palette.divider))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child(locale.message(Message::BackupWebDavTitle)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(typography::caption(
                                palette,
                                locale.message(Message::BackupWebDavUrlPlaceholder),
                            ))
                            .child(Input::new(&self.webdav_url)),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(typography::caption(
                                        palette,
                                        locale.message(Message::BackupWebDavUserPlaceholder),
                                    ))
                                    .child(Input::new(&self.webdav_user)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(typography::caption(
                                        palette,
                                        locale.message(Message::BackupWebDavPassPlaceholder),
                                    ))
                                    .child(Input::new(&self.webdav_pass)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap_2()
                            .child(
                                semantic_secondary_button(
                                    palette,
                                    "webdav-test",
                                    locale.message(Message::BackupWebDavTest),
                                )
                                .disabled(self.busy)
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        let cfg = this.save_webdav_prefs(cx);
                                        let pass = this.webdav_pass.read(cx).value().to_string();
                                        this.busy = true;
                                        cx.notify();
                                        cx.spawn(async move |weak, cx| {
                                            let outcome = cx
                                                .background_executor()
                                                .spawn(async move {
                                                    webdav_test(&cfg.url, &cfg.username, &pass)
                                                })
                                                .await;
                                            let _ = weak.update(cx, |this, cx| {
                                                this.busy = false;
                                                this.status_text = Some(match outcome {
                                                    Ok(()) => (
                                                        locale
                                                            .message(Message::BackupWebDavSuccess)
                                                            .to_owned(),
                                                        true,
                                                    ),
                                                    Err(err) => (err, false),
                                                });
                                                cx.notify();
                                            });
                                        })
                                        .detach();
                                    },
                                )),
                            )
                            .child(
                                semantic_secondary_button(
                                    palette,
                                    "webdav-list",
                                    locale.message(Message::Refresh),
                                )
                                .disabled(self.busy)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let cfg = this.save_webdav_prefs(cx);
                                    let pass = this.webdav_pass.read(cx).value().to_string();
                                    this.busy = true;
                                    cx.notify();
                                    cx.spawn(async move |weak, cx| {
                                        let outcome = cx
                                            .background_executor()
                                            .spawn(async move {
                                                webdav_list_backups(&cfg.url, &cfg.username, &pass)
                                            })
                                            .await;
                                        let _ = weak.update(cx, |this, cx| {
                                            this.busy = false;
                                            match outcome {
                                                Ok(files) => {
                                                    this.remote_backups = files;
                                                    this.status_text = Some((
                                                        locale
                                                            .message(Message::BackupWebDavSuccess)
                                                            .to_owned(),
                                                        true,
                                                    ));
                                                }
                                                Err(err) => {
                                                    this.status_text = Some((err, false));
                                                }
                                            }
                                            cx.notify();
                                        });
                                    })
                                    .detach();
                                })),
                            )
                            .child(
                                subscription_button(
                                    "webdav-upload",
                                    locale.message(Message::BackupWebDavUpload),
                                    true,
                                    cx,
                                )
                                .disabled(self.busy)
                                    .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        let cfg = this.save_webdav_prefs(cx);
                                        let pass = this.webdav_pass.read(cx).value().to_string();
                                        let dir = this.config_dir.clone();
                                        this.busy = true;
                                        cx.notify();
                                        cx.spawn(async move |weak, cx| {
                                            let outcome = cx
                                                .background_executor()
                                                .spawn(async move {
                                                    let bundle = build_bundle(&dir)
                                                        .map_err(|e| e.to_string())?;
                                                    let payload =
                                                        encode_bundle(&bundle)
                                                            .map_err(|e| e.to_string())?;
                                                    let stamp = bundle
                                                        .created_at
                                                        .replace(['-', ':', ' '], "");
                                                    let name = format!("paw-backup-{stamp}.json");
                                                    webdav_upload(
                                                        &cfg.url,
                                                        &cfg.username,
                                                        &pass,
                                                        &name,
                                                        &payload,
                                                    )?;
                                                    let listed = webdav_list_backups(
                                                        &cfg.url,
                                                        &cfg.username,
                                                        &pass,
                                                    )
                                                    .ok();
                                                    Ok::<_, String>(listed)
                                                })
                                                .await;
                                            let _ = weak.update(cx, |this, cx| {
                                                this.busy = false;
                                                this.status_text = Some(match outcome {
                                                    Ok(listed) => {
                                                        if let Some(files) = listed {
                                                            this.remote_backups = files;
                                                        }
                                                        (
                                                            locale
                                                                .message(
                                                                    Message::BackupWebDavSuccess,
                                                                )
                                                                .to_owned(),
                                                            true,
                                                        )
                                                    }
                                                    Err(err) => (err, false),
                                                });
                                                cx.notify();
                                            });
                                        })
                                        .detach();
                                    },
                                )),
                            ),
                    )
                    .when(!self.remote_backups.is_empty(), |section| {
                        section.child(
                            div()
                                .id("webdav-remote-list")
                                .max_h(window.viewport_size().height * 0.18)
                                .overflow_y_scroll()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .children(self.remote_backups.iter().enumerate().map(
                                    |(index, fname)| {
                                        let fname_restore = fname.clone();
                                        let fname_delete = fname.clone();
                                        let armed = self.confirm_remote_restore.as_deref()
                                            == Some(fname.as_str());
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .px_2()
                                            .py_1()
                                            .rounded_md()
                                            .border_1()
                                            .border_color(rgb(palette.line))
                                            .bg(rgb(palette.canvas))
                                            .child(
                                                div()
                                                    .min_w_0()
                                                    .flex_1()
                                                    .truncate()
                                                    .text_xs()
                                                    .font_family(typography::mono_font(cx))
                                                    .child(fname.clone()),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_1()
                                                    .child(if armed {
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap_1()
                                                            .child(
                                                                subscription_button(
                                                                    ("webdav-restore-confirm", index),
                                                                    locale.message(Message::BackupRestore),
                                                                    true,
                                                                    cx,
                                                                )
                                                                .disabled(self.busy)
                                                                .on_click(cx.listener(
                                                                    move |this, _, window, cx| {
                                                                        this.confirm_remote_restore = None;
                                                                        let cfg = this.save_webdav_prefs(cx);
                                                                        let pass = this
                                                                            .webdav_pass
                                                                            .read(cx)
                                                                            .value()
                                                                            .to_string();
                                                                        let remote_name =
                                                                            fname_restore.clone();
                                                                        let window_handle =
                                                                            window.window_handle();
                                                                        this.busy = true;
                                                                        cx.notify();
                                                                        cx.spawn(async move |weak, cx| {
                                                                            let downloaded = cx
                                                                                .background_executor()
                                                                                .spawn(async move {
                                                                                    webdav_download(
                                                                                        &cfg.url,
                                                                                        &cfg.username,
                                                                                        &pass,
                                                                                        &remote_name,
                                                                                    )
                                                                                })
                                                                                .await;
                                                                            let _ = weak.update(cx, |this, cx| {
                                                                                this.busy = false;
                                                                                match downloaded {
                                                                                    Ok(bundle) => {
                                                                                        let dir = this.config_dir.clone();
                                                                                        let owner = this.owner.clone();
                                                                                        let applied = window_handle
                                                                                            .update(cx, |_, window, cx| {
                                                                                                owner.update(cx, |paw, cx| {
                                                                                                    paw.restore_bundle_in_memory(
                                                                                                        &dir, &bundle, window, cx,
                                                                                                    )
                                                                                                })
                                                                                            })
                                                                                            .unwrap_or_else(|_| {
                                                                                                Err(std::io::Error::other(
                                                                                                    "Window unavailable",
                                                                                                ))
                                                                                            });
                                                                                        this.status_text = Some(match applied {
                                                                                            Ok(()) => (
                                                                                                locale
                                                                                                    .message(Message::BackupRestored)
                                                                                                    .to_owned(),
                                                                                                true,
                                                                                            ),
                                                                                            Err(err) => (err.to_string(), false),
                                                                                        });
                                                                                    }
                                                                                    Err(err) => {
                                                                                        this.status_text = Some((err, false));
                                                                                    }
                                                                                }
                                                                                cx.notify();
                                                                            });
                                                                        })
                                                                        .detach();
                                                                    },
                                                                )),
                                                            )
                                                            .child(
                                                                semantic_secondary_button(
                                                                    palette,
                                                                    ("webdav-restore-cancel", index),
                                                                    locale.message(
                                                                        Message::CloseMatchingCancel,
                                                                    ),
                                                                )
                                                                .disabled(self.busy)
                                                                .on_click(cx.listener(
                                                                    |this, _, _, cx| {
                                                                        this.confirm_remote_restore =
                                                                            None;
                                                                        cx.notify();
                                                                    },
                                                                )),
                                                            )
                                                            .into_any_element()
                                                    } else {
                                                        semantic_secondary_button(
                                                            palette,
                                                            ("webdav-restore", index),
                                                            locale.message(Message::BackupRestore),
                                                        )
                                                        .disabled(self.busy)
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                this.confirm_remote_restore =
                                                                    Some(fname_restore.clone());
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .into_any_element()
                                                    })
                                                    .child(
                                                        ghost_icon_button(
                                                            palette,
                                                            ("webdav-delete", index),
                                                            "icons/close.svg",
                                                            match locale {
                                                                Locale::En => "Delete",
                                                                Locale::ZhCn => "删除",
                                                            },
                                                            self.busy,
                                                        )
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                let cfg = this.save_webdav_prefs(cx);
                                                                let pass = this
                                                                    .webdav_pass
                                                                    .read(cx)
                                                                    .value()
                                                                    .to_string();
                                                                let name = fname_delete.clone();
                                                                this.busy = true;
                                                                cx.notify();
                                                                cx.spawn(async move |weak, cx| {
                                                                    let outcome = cx
                                                                        .background_executor()
                                                                        .spawn(async move {
                                                                            webdav_delete(
                                                                                &cfg.url,
                                                                                &cfg.username,
                                                                                &pass,
                                                                                &name,
                                                                            )?;
                                                                            Ok::<_, String>(name)
                                                                        })
                                                                        .await;
                                                                    let _ = weak.update(cx, |this, cx| {
                                                                        this.busy = false;
                                                                        match outcome {
                                                                            Ok(deleted) => {
                                                                                this.remote_backups
                                                                                    .retain(|n| n != &deleted);
                                                                            }
                                                                            Err(err) => {
                                                                                this.status_text =
                                                                                    Some((err, false));
                                                                            }
                                                                        }
                                                                        cx.notify();
                                                                    });
                                                                })
                                                                .detach();
                                                            },
                                                        )),
                                                    ),
                                            )
                                    },
                                )),
                        )
                    }),
            )
            .when_some(self.status_text.as_ref(), |el, (msg, ok)| {
                el.child(
                    div()
                        .text_xs()
                        .text_color(rgb(if *ok { palette.good } else { palette.error }))
                        .child(msg.clone()),
                )
            })
    }
}

impl Paw {
    pub(super) fn open_backup_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(config_dir) = self.preferences.config_dir() else {
            notice::report(
                "backup-open",
                self.locale,
                Err(Message::ConfigDirUnavailable),
                window,
                cx,
            );
            return;
        };
        let palette = self.content_palette();
        let locale = self.locale;
        let owner = cx.entity();
        let saved = self.preferences.webdav().clone();
        let backups = list_local_backups(&config_dir);
        let webdav_url = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(locale.message(Message::BackupWebDavUrlPlaceholder))
                .default_value(saved.url)
        });
        let webdav_user = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(locale.message(Message::BackupWebDavUserPlaceholder))
                .default_value(saved.username)
        });
        let webdav_pass = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(locale.message(Message::BackupWebDavPassPlaceholder))
                .masked(true)
        });
        let panel = cx.new(|_| BackupDialogPanel {
            owner,
            config_dir,
            backups,
            remote_backups: Vec::new(),
            webdav_url,
            webdav_user,
            webdav_pass,
            confirm_restore: None,
            confirm_remote_restore: None,
            status_text: None,
            busy: false,
        });
        let title = locale.message(Message::BackupAndRestore);
        window.open_dialog(cx, move |dialog, _, _| {
            dialog::themed(dialog, title, px(600.), palette).child(panel.clone())
        });
    }

    pub(super) fn restore_local_backup(
        &mut self,
        config_dir: &Path,
        filename: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> std::io::Result<()> {
        let bundle = read_local_backup(config_dir, filename)?;
        self.restore_bundle_in_memory(config_dir, &bundle, window, cx)
    }

    pub(super) fn restore_bundle_in_memory(
        &mut self,
        config_dir: &Path,
        bundle: &BackupBundle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> std::io::Result<()> {
        self.preferences.restore_from_bundle(config_dir, bundle)?;
        match subscription_paths(config_dir.join("subscriptions")) {
            Ok(paths) => {
                self.subscription_paths = paths;
                self.subscription_metadata.clear();
                self.subscription_metadata_started = false;
                self.subscription_metadata_generation =
                    self.subscription_metadata_generation.wrapping_add(1);
                self.load_subscription_metadata(cx);
            }
            Err(error) => self.error = Some(error.to_string()),
        }
        // Reload live state after the preferences and records are committed.
        let lang = self.preferences.language();
        self.apply_language(lang, window, cx);
        self.apply_theme(cx);
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        if let Some(desktop) = &self.desktop {
            desktop.set_enhance_config(self.preferences.enhance_config().clone());
            desktop.set_probe_timeout_ms(self.preferences.default_probe_timeout_ms());
        }
        self.media_unlock =
            pages::unlock::MediaUnlockState::from_saved(self.preferences.unlock_media_results());
        let saved_probe = self
            .preferences
            .default_probe_url()
            .unwrap_or("")
            .to_owned();
        let saved_timeout = self.preferences.default_probe_timeout_ms().to_string();
        self.default_probe_url_input.update(cx, |input, cx| {
            input.set_value(saved_probe, window, cx);
        });
        self.default_probe_timeout_input.update(cx, |input, cx| {
            input.set_value(saved_timeout, window, cx);
        });
        cx.notify();
        Ok(())
    }
}
