//! Local backup/restore history and HTTPS-only WebDAV sync dialog.
use super::*;
use meow_paw::backup::{
    LocalBackupInfo, WebDavConfig, build_bundle, create_local_backup, delete_local_backup,
    list_local_backups, restore_local_backup, webdav_test, webdav_upload,
};

struct BackupDialogPanel {
    owner: Entity<Paw>,
    config_dir: PathBuf,
    backups: Vec<LocalBackupInfo>,
    webdav_url: Entity<InputState>,
    webdav_user: Entity<InputState>,
    webdav_pass: Entity<InputState>,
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
                        .border_color(rgb(palette.line))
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
                                        .font_family("monospace")
                                        .child(item.filename.clone()),
                                )
                                .child(compact_chip(
                                    format!("{size_kb} KB"),
                                    palette.muted,
                                    palette.surface,
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    semantic_secondary_button(
                                        palette,
                                        ("backup-restore", index),
                                        locale.message(Message::BackupRestore),
                                    )
                                    .disabled(self.busy)
                                    .on_click(cx.listener(
                                        move |this, _, window, cx| {
                                            let res = restore_local_backup(
                                                &this.config_dir,
                                                &fname_restore,
                                            );
                                            let msg = match res {
                                                Ok(_) => Ok(Message::BackupRestored),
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
                                                Ok(m) => (locale.message(m).to_owned(), true),
                                                Err(m) => (locale.message(m).to_owned(), false),
                                            });
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(
                                    semantic_secondary_button(
                                        palette,
                                        ("backup-delete", index),
                                        "✕",
                                    )
                                    .disabled(self.busy)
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
                            .font_weight(FontWeight::SEMIBOLD)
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
                    .pt_2()
                    .border_t_1()
                    .border_color(rgb(palette.line))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(locale.message(Message::BackupWebDavTitle)),
                    )
                    .child(Input::new(&self.webdav_url))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(div().flex_1().child(Input::new(&self.webdav_user)))
                            .child(div().flex_1().child(Input::new(&self.webdav_pass))),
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
                                                        serde_json::to_vec_pretty(&bundle)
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
                                                    )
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
                            ),
                    ),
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
            webdav_url,
            webdav_user,
            webdav_pass,
            status_text: None,
            busy: false,
        });
        let title = locale.message(Message::BackupAndRestore);
        window.open_dialog(cx, move |dialog, _, _| {
            dialog::themed(dialog, title, px(600.), palette).child(panel.clone())
        });
    }
}
