//! Profiles and subscriptions workspace page.
use super::super::*;
use gpui_kit::component::menu::{ContextMenuExt, DropdownMenu, PopupMenu, PopupMenuItem};

struct DraggedProfile {
    label: String,
    palette: Palette,
}

impl Render for DraggedProfile {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .rounded_md()
            .border_1()
            .border_color(rgb(self.palette.accent))
            .bg(rgb(self.palette.surface))
            .px_3()
            .py_1()
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(self.palette.text))
            .child(self.label.clone())
    }
}

#[derive(Clone)]
struct ProfileMenuTarget {
    profile: PathBuf,
    all_order: Vec<PathBuf>,
    subscription: Option<SubscriptionId>,
    web_page_url: Option<String>,
    can_remove: bool,
    display_name: String,
    next: bool,
    unreadable: bool,
}

impl Paw {
    fn profile_context_menu(
        &self,
        target: ProfileMenuTarget,
        cx: &Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + use<> {
        let paw = cx.weak_entity();
        let locale = self.locale;
        let ProfileMenuTarget {
            profile,
            all_order,
            subscription,
            web_page_url,
            can_remove,
            display_name,
            next,
            unreadable,
        } = target;
        let metadata = self
            .subscription_metadata
            .get(&profile)
            .and_then(Option::as_ref);
        let can_manage = !self.subscription_busy
            && self.subscription_rename.is_none()
            && self.subscription_removal.is_none();
        let rename = metadata.map(|item| item.name.clone().unwrap_or_default());
        let auto_enabled = metadata.map(|item| item.automatic_refresh_due_at.is_some());
        let can_detach = subscription.is_some()
            && self.preferences.profiles().contains(&profile)
            && !self.subscription_detach_blocked(&profile);
        let edit_dir = subscription
            .is_none()
            .then(|| self.local_profile_edit_directory(&profile))
            .flatten();
        let idx = all_order.iter().position(|p| p == &profile);
        let prev = idx
            .and_then(|i| i.checked_sub(1))
            .and_then(|i| all_order.get(i))
            .cloned();
        let next_peer = idx.and_then(|i| all_order.get(i + 1)).cloned();
        move |mut menu, _, _| {
            if !next && !unreadable {
                let paw = paw.clone();
                let path = profile.clone();
                menu = menu.item(
                    PopupMenuItem::new(locale.message(Message::UseOnNextStart)).on_click(
                        move |_, _, cx| {
                            let _ = paw.update(cx, |paw, cx| {
                                paw.select_local_profile(path.clone());
                                cx.notify();
                            });
                        },
                    ),
                );
            }
            if let Some(id) = subscription.filter(|_| can_manage) {
                let paw = paw.clone();
                let label = locale.message(if unreadable {
                    Message::CheckSavedSubscription
                } else {
                    Message::Refresh
                });
                menu = menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                    let _ = paw.update(cx, |paw, cx| {
                        if unreadable {
                            paw.check_saved_subscription(id, cx);
                        } else {
                            paw.refresh_subscription(id, cx);
                        }
                    });
                }));
            }
            if let (Some(id), Some(enable)) = (subscription, auto_enabled.filter(|_| can_manage)) {
                let paw = paw.clone();
                let message = if enable {
                    Message::SubscriptionDisableAuto
                } else {
                    Message::SubscriptionEnableAuto
                };
                menu = menu.item(PopupMenuItem::new(locale.message(message)).on_click(
                    move |_, _, cx| {
                        let _ =
                            paw.update(cx, |paw, cx| paw.set_subscription_auto(id, !enable, cx));
                    },
                ));
            }
            if let Some(saved_name) = rename.as_ref().filter(|_| can_manage) {
                let paw = paw.clone();
                let path = profile.clone();
                let saved_name = saved_name.clone();
                let display_name = display_name.clone();
                menu = menu.item(
                    PopupMenuItem::new(locale.message(Message::RenameSubscription)).on_click(
                        move |_, window, cx| {
                            let _ = paw.update(cx, |paw, cx| {
                                paw.open_profile_rename(
                                    path.clone(),
                                    &display_name,
                                    saved_name.clone(),
                                    window,
                                    cx,
                                )
                            });
                        },
                    ),
                );
            }
            if let Some(directory) = edit_dir.clone() {
                let paw = paw.clone();
                let path = profile.clone();
                menu = menu.item(
                    PopupMenuItem::new(locale.message(Message::EditLocalProfile)).on_click(
                        move |_, _, cx| {
                            let _ = paw.update(cx, |paw, cx| {
                                paw.open_local_profile_editor(directory.clone(), path.clone(), cx)
                            });
                        },
                    ),
                );
            }
            if let Some(url) = web_page_url
                .as_ref()
                .filter(|url| url.starts_with("https://"))
                .cloned()
            {
                menu = menu.item(
                    PopupMenuItem::new(locale.message(Message::ProfileOpenWebsite)).on_click(
                        move |_, _, cx| {
                            cx.open_url(&url);
                        },
                    ),
                );
            }
            if !unreadable {
                let paw = paw.clone();
                let key = profile.to_string_lossy().into_owned();
                let display_name = display_name.clone();
                menu = menu.item(
                    PopupMenuItem::new(locale.message(Message::EnhanceProfileMerge)).on_click(
                        move |_, window, cx| {
                            let key = key.clone();
                            let name = display_name.clone();
                            let _ = paw.update(cx, |paw, cx| {
                                paw.open_merge_editor_dialog(Some((key, name)), window, cx);
                            });
                        },
                    ),
                );
            }
            if prev.is_some() || next_peer.is_some() {
                menu = menu.separator();
            }
            if let Some(target) = prev.clone() {
                let paw = paw.clone();
                let src = profile.clone();
                let order = all_order.clone();
                menu = menu.item(
                    PopupMenuItem::new(locale.message(Message::ProfileMoveUp)).on_click(
                        move |_, _, cx| {
                            let _ = paw.update(cx, |paw, cx| {
                                let _ = paw.preferences.move_profile(&order, &src, &target);
                                cx.notify();
                            });
                        },
                    ),
                );
            }
            if let Some(target) = next_peer.clone() {
                let paw = paw.clone();
                let src = profile.clone();
                let order = all_order.clone();
                menu = menu.item(
                    PopupMenuItem::new(locale.message(Message::ProfileMoveDown)).on_click(
                        move |_, _, cx| {
                            let _ = paw.update(cx, |paw, cx| {
                                let _ = paw.preferences.move_profile(&order, &src, &target);
                                cx.notify();
                            });
                        },
                    ),
                );
            }
            if subscription.is_none() {
                let paw = paw.clone();
                let path = profile.clone();
                let name = display_name.clone();
                menu = menu.separator().item(
                    PopupMenuItem::new(locale.message(Message::ShowProfilePath)).on_click(
                        move |_, window, cx| {
                            let (paw, path, name) = (paw.clone(), path.clone(), name.clone());
                            window.defer(cx, move |window, cx| {
                                let _ = paw.update(cx, |paw, cx| {
                                    paw.open_profile_path(&path, &name, window, cx)
                                });
                            });
                        },
                    ),
                );
            }
            if can_detach && can_manage {
                let paw = paw.clone();
                let path = profile.clone();
                menu = menu.item(
                    PopupMenuItem::new(locale.message(Message::DetachSubscription)).on_click(
                        move |_, _, cx| {
                            let _ = paw.update(cx, |paw, cx| {
                                paw.subscription_notice =
                                    Some(if paw.subscription_detach_blocked(&path) {
                                        Message::SubscriptionRemoveBlocked
                                    } else {
                                        match paw.preferences.detach_inactive_profile(&path) {
                                            Ok(()) => Message::SubscriptionDetached,
                                            Err(error)
                                                if error.kind()
                                                    == std::io::ErrorKind::AlreadyExists =>
                                            {
                                                Message::SubscriptionRemoveBlocked
                                            }
                                            Err(error) => subscription_write_feedback(
                                                error,
                                                Message::SubscriptionRemoveFailed,
                                            ),
                                        }
                                    });
                                cx.notify();
                            });
                        },
                    ),
                );
            }
            if can_remove && (subscription.is_none() || can_manage) {
                let paw = paw.clone();
                let path = profile.clone();
                let label = locale.message(if subscription.is_some() {
                    Message::RemoveSubscription
                } else {
                    Message::Forget
                });
                menu = menu.separator().item(PopupMenuItem::new(label).on_click(
                    move |_, window, cx| {
                        let _ = paw.update(cx, |paw, cx| {
                            if subscription.is_some() {
                                let path = path.clone();
                                let owner = cx.weak_entity();
                                window.defer(cx, move |window, cx| {
                                    let _ = owner.update(cx, |paw, cx| {
                                        paw.open_profile_removal(path, window, cx)
                                    });
                                });
                            } else {
                                match paw.preferences.forget_profile(&path) {
                                    Ok(()) => {
                                        if paw.profile.as_ref() == Some(&path) {
                                            paw.profile = None;
                                            #[cfg(any(target_os = "linux", windows))]
                                            paw.log_review.reset_pause();
                                        }
                                        paw.error = None;
                                    }
                                    Err(error) => paw.error = Some(error.to_string()),
                                }
                                cx.notify();
                            }
                        });
                    },
                ));
            }
            menu
        }
    }

    fn delete_selected_profiles(&mut self, cx: &mut Context<Self>) {
        let targets: Vec<PathBuf> = self.selected_profiles.drain().collect();
        let mut removed = 0usize;
        let mut skipped = 0usize;
        for path in targets {
            #[cfg(any(target_os = "linux", target_os = "macos", windows))]
            let busy_profile = (self.state().1.is_some()
                && self.snapshot.profile.as_ref() == Some(&path))
                || self.snapshot.applying_profile.as_ref() == Some(&path);
            #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
            let busy_profile = false;
            if busy_profile {
                skipped += 1;
                continue;
            }
            if let Some((mut store, id)) = self.subscription_for(&path) {
                let was_selected = self.profile.as_deref() == Some(path.as_path());
                let detached = if was_selected {
                    self.preferences.forget_profile(&path).is_ok()
                } else {
                    self.preferences.detach_inactive_profile(&path).is_ok()
                        || !self.preferences.profiles().contains(&path)
                };
                if !detached {
                    skipped += 1;
                    continue;
                }
                if was_selected {
                    self.profile = None;
                }
                if let Ok(snapshot) = store.prepare_removal(id)
                    && self
                        .preferences
                        .with_unreferenced_profile(&path, || {
                            store.remove_if_unchanged(id, &snapshot)
                        })
                        .is_ok()
                {
                    self.subscription_paths.retain(|p| p != &path);
                    self.subscription_metadata.remove(&path);
                    removed += 1;
                } else {
                    skipped += 1;
                }
            } else if self.preferences.forget_profile(&path).is_ok() {
                if self.profile.as_ref() == Some(&path) {
                    self.profile = None;
                }
                removed += 1;
            } else {
                skipped += 1;
            }
        }
        self.profile_select_mode = false;
        if removed > 0 {
            self.subscription_notice = Some(Message::SubscriptionRemoved);
        } else if skipped > 0 {
            self.subscription_notice = Some(Message::SubscriptionRemoveBlocked);
        }
        cx.notify();
    }
    pub(in crate::view) fn display_profile_name(&self, path: &std::path::Path) -> String {
        if let Some((_, id)) = self.subscription_for(path) {
            return subscription_display_name(
                self.locale,
                id,
                self.subscription_metadata
                    .get(path)
                    .and_then(Option::as_ref),
            );
        }
        local_profile_display_name(path)
    }

    fn open_profile_path(
        &self,
        path: &Path,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let palette = self.content_palette();
        let locale = self.locale;
        let title = locale.profile_action_label(Message::ShowProfilePath, name);
        let path = path.display().to_string();
        window.open_dialog(cx, move |dialog, _, _| {
            let clipboard = path.clone();
            dialog::themed(dialog, title.clone(), px(520.), palette)
                .child(
                    div()
                        .id("profile-path-details")
                        .test_support()
                        .min_w_0()
                        .overflow_x_scroll()
                        .whitespace_nowrap()
                        .text_sm()
                        .child(path.clone().test_text(path.clone())),
                )
                .footer(
                    semantic_secondary_button(
                        palette,
                        "copy-path",
                        locale.message(Message::CopyProfilePath),
                    )
                    .on_click(move |_, window, cx| {
                        notice::copy(
                            clipboard.clone(),
                            locale,
                            Message::ProfilePathCopied,
                            window,
                            cx,
                        )
                    }),
                )
        });
    }

    fn open_profile_rename(
        &mut self,
        path: PathBuf,
        name: &str,
        saved_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.subscription_busy
            || self.subscription_rename.is_some()
            || self.subscription_removal.is_some()
        {
            return;
        }
        self.subscription_rename = Some(path);
        self.subscription_notice = None;
        let input = self.subscription_name.clone();
        input.update(cx, |state, cx| state.set_value(saved_name, window, cx));
        let focus = input.focus_handle(cx);
        let palette = self.content_palette();
        let locale = self.locale;
        let title = locale.profile_action_label(Message::RenameSubscription, name);
        let owner = cx.entity();
        window.open_dialog(cx, move |dialog, _, cx| {
            let busy = owner.read(cx).subscription_busy;
            let status = owner.read(cx).subscription_notice;
            let save = owner.clone();
            let confirm = owner.clone();
            let cancel = owner.clone();
            let close = owner.clone();
            dialog::themed(dialog, title.clone(), px(460.), palette)
                .on_ok(move |_, _, cx| {
                    confirm.update(cx, |paw, cx| paw.save_rename(cx));
                    false
                })
                .on_cancel(move |_, _, cx| !cancel.read(cx).subscription_busy)
                .on_close(move |_, window, cx| {
                    close.update(cx, |paw, cx| paw.cancel_rename(window, cx))
                })
                .overlay_closable(false)
                .close_button(!busy)
                .child(
                    div()
                        .id("rename-editor")
                        .test_support()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(locale.message(Message::SubscriptionName))
                        .child(
                            Input::new(&input)
                                .id("rename-profile-input")
                                .cleanable(true)
                                .disabled(busy),
                        )
                        .when_some(status, |form, message| {
                            form.child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(palette.error))
                                    .child(locale.message(message)),
                            )
                        }),
                )
                .footer(
                    semantic_secondary_button(
                        palette,
                        "rename-profile-save",
                        locale.message(Message::SaveSubscriptionName),
                    )
                    .disabled(busy)
                    .on_click(move |_, _, cx| save.update(cx, |paw, cx| paw.save_rename(cx))),
                )
        });
        window.on_next_frame(move |window, cx| focus.focus(window, cx));
        cx.notify();
    }

    fn open_profile_removal(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.prepare_subscription_removal(path.clone(), window, cx);
        if self
            .subscription_removal
            .as_ref()
            .is_none_or(|(target, _)| target != &path)
        {
            return;
        }
        let palette = self.content_palette();
        let locale = self.locale;
        let title = locale.profile_action_label(
            Message::RemoveSubscription,
            &self.profiles_display_name(&path),
        );
        let owner = cx.entity();
        let cancel_focus = self.subscription_removal_focus.clone();
        let focus = cancel_focus.clone();
        window.open_dialog(cx, move |dialog, _, _| {
            let confirm = owner.clone();
            let cancel = owner.clone();
            let dismiss = owner.clone();
            dialog::themed(dialog, title.clone(), px(480.), palette)
                .overlay_closable(false)
                .on_ok(|_, _, _| false)
                .on_close(move |_, _, cx| {
                    cancel.update(cx, |paw, cx| {
                        paw.subscription_removal = None;
                        cx.notify();
                    })
                })
                .child(
                    div()
                        .id("removal-confirmation")
                        .test_support()
                        .child(locale.message(Message::RemoveSubscriptionDetail)),
                )
                .footer(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            semantic_secondary_button(
                                palette,
                                "cancel-profile-removal",
                                locale.message(Message::CancelSubscription),
                            )
                            .track_focus(&cancel_focus)
                            .on_click(move |_, window, cx| {
                                dismiss.update(cx, |paw, cx| {
                                    paw.subscription_removal = None;
                                    cx.notify();
                                });
                                window.close_dialog(cx);
                            }),
                        )
                        .child(
                            danger_button(
                                palette,
                                "confirm-profile-removal",
                                locale.message(Message::ConfirmRemoveSubscription),
                            )
                            .on_click(move |_, window, cx| {
                                confirm.update(cx, |paw, cx| paw.confirm_subscription_removal(cx));
                                window.close_dialog(cx);
                            }),
                        ),
                )
        });
        window.on_next_frame(move |window, cx| focus.focus(window, cx));
    }

    fn profiles_display_name(&self, path: &std::path::Path) -> String {
        if path.file_name().is_none() {
            // An invalid persisted local path has no filename; don't use
            // the raw path as a substitute for a display name.
            self.locale.message(Message::NoProfileSelected).to_owned()
        } else {
            self.display_profile_name(path)
        }
    }

    pub(in crate::view) fn profiles(
        &self,
        layout: profiles_layout::Layout,
        tools: &mut PageTools,
        cx: &mut Context<Self>,
    ) -> Div {
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        let can_stage_on_card =
            (self.binary.is_none() || !self.desktop_available()) && !self.quit_pending();
        let palette = self.content_palette();
        let locale = self.locale;
        let available = self.preferences.subscription_dir().is_some();
        let busy = self.subscription_busy
            || self.subscription_rename.is_some()
            || self.subscription_removal.is_some();
        let owner = cx.weak_entity();
        let attach_label =
            self.file_picker_caption(file_picker::Kind::Profile, Message::AttachLocalYaml);
        let sources = controls::menu_button("profiles-new", locale.message(Message::ProfileNew))
            .dropdown_menu_with_anchor(Anchor::BottomRight, move |menu, _, _| {
                let create = owner.clone();
                let attach = owner.clone();
                let import = owner.clone();
                menu.item(
                    PopupMenuItem::new(locale.message(Message::ProfileNewLocal))
                        .disabled(!available)
                        .on_click(move |_, window, cx| {
                            let create = create.clone();
                            window.defer(cx, move |window, cx| {
                                let _ = create
                                    .update(cx, |paw, cx| paw.open_new_local_profile(window, cx));
                            });
                        }),
                )
                .item(PopupMenuItem::new(attach_label).on_click(move |_, _, cx| {
                    let _ = attach.update(cx, |paw, cx| {
                        paw.choose_file(file_picker::Kind::Profile, cx)
                    });
                }))
                .item(
                    PopupMenuItem::new(locale.message(Message::ImportYamlCopies))
                        .disabled(!available)
                        .on_click(move |_, _, cx| {
                            let _ = import.update(cx, |paw, cx| paw.choose_yaml_copies(cx));
                        }),
                )
            });
        let input = self.subscription_url.as_ref();
        let has_url = input.is_some_and(|input| !input.read(cx).value().trim().is_empty());
        let source_actions = controls::row()
            .id("profiles-source-actions")
            .test_support()
            .min_w_0()
            .when_some(input, |row, input| {
                row.child(
                    div().flex_1().min_w_0().child(
                        Input::new(input)
                            .id("subscription-entry")
                            .h(px(32.))
                            .aria_label(locale.message(Message::SubscriptionUrl))
                            .cleanable(true)
                            .disabled(!available),
                    ),
                )
                .child(
                    controls::icon_button(
                        palette,
                        "paste-subscription-url",
                        UiIcon::ClipboardPaste,
                        locale.message(Message::ProfilePasteUrl),
                        busy || !available,
                    )
                    .on_click(cx.listener(|paw, _, window, cx| {
                        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text())
                            && let Some(input) = &paw.subscription_url
                        {
                            input.update(cx, |input, cx| input.set_value(text.trim(), window, cx));
                            input.focus_handle(cx).focus(window, cx);
                        }
                    })),
                )
                .child(
                    subscription_button(
                        "confirm-subscription",
                        locale.message(Message::ProfileImport),
                        true,
                        cx,
                    )
                    .accessibility_label(locale.message(Message::ImportSubscription))
                    .h(px(32.))
                    .disabled(!has_url || busy || !available)
                    .on_click(cx.listener(|paw, _, _, cx| paw.import_subscription(cx))),
                )
            })
            .child(sources);
        let filter = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div().max_w(px(290.)).flex_1().min_w_0().child(
                    Input::new(&self.profile_filter)
                        .id("profiles-filter-field")
                        .aria_label(locale.message(Message::ProfileNameFilter))
                        .cleanable(true),
                ),
            )
            .child(page_search::options_menu(self, Page::Profiles, cx));
        let pattern = self.search_pattern(Page::Profiles, &self.profile_filter.read(cx).value());
        let options = div()
            .flex()
            .items_center()
            .gap_2()
            .child(filter)
            .children(self.subscription_batch_action(cx));
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        let options = options.children(self.runtime_settings_toggle(cx));
        tools.toolbar = Some(
            profiles_layout::toolbar()
                .id("profiles-toolbar")
                .test_support()
                .child(source_actions)
                .child(options)
                .when(
                    matches!(pattern, page_search::Pattern::Invalid),
                    |toolbar| toolbar.child(page_search::invalid_message(self.locale, palette)),
                )
                .into_any_element(),
        );
        let chrome = self.chrome_palette();
        let use_proxy = self.preferences.subscription_use_proxy();
        let proxy_toggle = semantic_secondary_button(
            chrome,
            "profiles-proxy-update",
            self.locale.message(Message::ProfileUpdateViaProxy),
        )
        .aria_toggled(if use_proxy {
            accesskit::Toggled::True
        } else {
            accesskit::Toggled::False
        })
        .when(use_proxy, |button| {
            button
                .border_color(rgb(chrome.accent))
                .bg(rgb(chrome.accent_fill))
                .text_color(rgb(chrome.accent))
        })
        .on_click(cx.listener(move |paw, _, _, cx| {
            let _ = paw.preferences.set_subscription_use_proxy(!use_proxy);
            cx.notify();
        }));
        let select_label = self.locale.message(if self.profile_select_mode {
            Message::ProfileSelectDone
        } else {
            Message::ProfileSelectMode
        });
        let select_toggle = themed_secondary_button(chrome, "profiles-select-mode", select_label)
            .when(self.profile_select_mode, |btn| {
                btn.border_color(rgb(chrome.accent))
                    .bg(rgb(chrome.accent_fill))
                    .text_color(rgb(chrome.accent))
            })
            .on_click(cx.listener(|paw, _, _, cx| {
                paw.profile_select_mode = !paw.profile_select_mode;
                if !paw.profile_select_mode {
                    paw.selected_profiles.clear();
                }
                cx.notify();
            }));
        let enhance_menu_btn = {
            let paw_entity = cx.weak_entity();
            let locale = self.locale;
            controls::menu_button(
                "profiles-enhance-menu",
                locale.message(Message::ProfileEnhanceTools),
            )
            .dropdown_menu_with_anchor(Anchor::BottomRight, move |menu, _, _| {
                let p1 = paw_entity.clone();
                let p2 = paw_entity.clone();
                let p3 = paw_entity.clone();
                let p4 = paw_entity.clone();
                let p5 = paw_entity.clone();
                menu.item(
                    PopupMenuItem::new(locale.message(Message::EnhanceGlobalMerge)).on_click(
                        move |_, window, cx| {
                            let _ = p1.update(cx, |paw, cx| {
                                paw.open_merge_editor_dialog(None, window, cx);
                            });
                        },
                    ),
                )
                .item(
                    PopupMenuItem::new(locale.message(Message::EnhanceRulesEditor)).on_click(
                        move |_, window, cx| {
                            let _ = p2.update(cx, |paw, cx| {
                                paw.open_rules_editor_dialog(
                                    Vec::new(),
                                    Message::EnhanceRulesEditor,
                                    window,
                                    cx,
                                );
                            });
                        },
                    ),
                )
                .item(
                    PopupMenuItem::new(locale.message(Message::EnhanceProxiesGroupsEditor))
                        .on_click(move |_, window, cx| {
                            let _ = p3.update(cx, |paw, cx| {
                                paw.open_proxies_groups_editor_dialog(window, cx);
                            });
                        }),
                )
                .item(
                    PopupMenuItem::new(locale.message(Message::EnhanceProxyChain)).on_click(
                        move |_, window, cx| {
                            let _ = p4.update(cx, |paw, cx| {
                                paw.open_proxy_chain_dialog(window, cx);
                            });
                        },
                    ),
                )
                .item(
                    PopupMenuItem::new(locale.message(Message::EnhanceScriptEditor)).on_click(
                        move |_, window, cx| {
                            let _ = p5.update(cx, |paw, cx| {
                                paw.open_script_editor_dialog(window, cx);
                            });
                        },
                    ),
                )
            })
        };
        tools.actions = Some(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(enhance_menu_btn)
                .child(proxy_toggle)
                .child(select_toggle)
                .into_any_element(),
        );
        let selected = self.profile.as_ref();
        let extra_paths = self.subscription_paths.clone();
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        let extra_paths = {
            let mut paths = extra_paths;
            if self.state().1.is_some() {
                paths.extend(self.snapshot.profile.iter().cloned());
            }
            paths.extend(self.snapshot.applying_profile.iter().cloned());
            paths
        };
        let ordered_paths = self.preferences.ordered_profiles(selected, &extra_paths);
        let mut page = div()
            .flex()
            .flex_col()
            .gap_3()
            .children(self.local_yaml_import_status())
            .children(self.file_picker_status(file_picker::Kind::Profile))
            .children(self.local_profile_editor_panel(cx))
            .children(self.subscription_batch_summary(cx));
        if self.profile_select_mode && !ordered_paths.is_empty() {
            let selected_count = self.selected_profiles.len();
            let all_paths = ordered_paths.clone();
            let select_all_btn = semantic_secondary_button(
                palette,
                "profiles-select-all",
                self.locale.message(Message::ProfileSelectAll),
            )
            .text_xs()
            .on_click(cx.listener(move |paw, _, _, cx| {
                if paw.selected_profiles.len() == all_paths.len() {
                    paw.selected_profiles.clear();
                } else {
                    paw.selected_profiles = all_paths.iter().cloned().collect();
                }
                cx.notify();
            }));
            let selected_sub_ids: Vec<SubscriptionId> = ordered_paths
                .iter()
                .filter(|path| self.selected_profiles.contains(*path))
                .filter_map(|path| self.subscription_for(path).map(|(_, id)| id))
                .collect();
            let can_update_selected = !selected_sub_ids.is_empty() && !self.subscription_busy;
            let update_btn = semantic_secondary_button(
                palette,
                "profiles-batch-update",
                self.locale.message(Message::ProfileUpdateSelected),
            )
            .text_xs()
            .disabled(!can_update_selected)
            .on_click(cx.listener(move |paw, _, _, cx| {
                paw.refresh_subscription_ids(selected_sub_ids.clone(), cx);
            }));
            let locale = self.locale;
            let owner = cx.entity();
            let delete_btn = semantic_secondary_button(
                palette,
                "profiles-batch-delete",
                self.locale.message(Message::ProfileDeleteSelected),
            )
            .text_xs()
            .disabled(selected_count == 0 || self.subscription_busy)
            .on_click(cx.listener(move |_, _, window, cx| {
                let owner = owner.clone();
                window.open_dialog(cx, move |dialog, _, _| {
                    let owner = owner.clone();
                    dialog::themed(
                        dialog,
                        locale.message(Message::ProfileDeleteSelected),
                        px(420.),
                        palette,
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(palette.text))
                            .child(locale.message(Message::ProfileDeleteSelectedConfirm)),
                    )
                    .footer(
                        div()
                            .w_full()
                            .flex()
                            .justify_end()
                            .gap_2()
                            .child(
                                semantic_secondary_button(
                                    palette,
                                    "profiles-batch-delete-cancel",
                                    locale.message(Message::CancelSubscription),
                                )
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                            )
                            .child(
                                danger_button(
                                    palette,
                                    "profiles-batch-delete-confirm",
                                    locale.message(Message::ConfirmRemoveSubscription),
                                )
                                .on_click(move |_, window, cx| {
                                    owner.update(cx, |paw, cx| paw.delete_selected_profiles(cx));
                                    window.close_dialog(cx);
                                }),
                            ),
                    )
                });
            }));
            page = page.child(
                themed_card(palette)
                    .id("profiles-batch-bar")
                    .test_support()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child(format!("{selected_count} / {}", ordered_paths.len())),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(select_all_btn)
                            .child(update_btn)
                            .child(delete_btn),
                    ),
            );
        }
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        {
            page = page.children(self.runtime_settings_panel(cx));
        }
        if self.subscription_rename.is_none() {
            page = page.children(
                subscription_form_status(
                    self.subscription_busy,
                    self.subscription_busy_message,
                    self.subscription_notice,
                )
                .map(|message| {
                    div()
                        .text_sm()
                        .text_color(rgb(palette.muted))
                        .child(locale.message(message))
                }),
            );
        }
        #[cfg(any(target_os = "linux", windows))]
        if !ordered_paths.is_empty() && self.binary.is_none() {
            page = page.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_sm()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(rgb(palette.muted))
                            .child(self.locale.message(Message::ProfileApplyNeedsEngine)),
                    )
                    .child(
                        semantic_secondary_button(
                            palette,
                            "profile-engine-settings",
                            self.locale.message(Message::ChooseEngine),
                        )
                        .flex_shrink_0()
                        .on_click(cx.listener(|paw, event, _, cx| {
                            if matches!(event, ClickEvent::Keyboard(_)) {
                                cx.stop_propagation();
                            }
                            paw.navigate_to(Page::Settings);
                            cx.notify();
                        })),
                    ),
            );
        }
        if profile_list_state(ordered_paths.len(), 0) == ProfileListState::Empty {
            page = page.child(div().id("profiles-empty").test_support().child(
                empty_state::themed_panel(
                    palette,
                    EmptyArt::MissingConfig,
                    self.locale.message(Message::NoLocalProfiles),
                    self.locale.message(Message::ImportYamlDetail),
                ),
            ));
        } else {
            let total = ordered_paths.len();
            let mut matching = 0;
            let profiles = ordered_paths
                .iter()
                .filter_map(|profile| {
                    let name = self.profiles_display_name(profile);
                    // Match only the displayed card title, never file paths or metadata.
                    let matches = pattern.matches(&name);
                    matching += usize::from(matches);
                    matches.then_some((profile, name))
                })
                .collect::<Vec<_>>();
            if !matches!(pattern, page_search::Pattern::Invalid)
                && profile_list_state(total, matching) == ProfileListState::NoMatches
            {
                page = page.child(
                    div().id("profiles-no-matches").test_support().child(
                        empty_state::themed_panel_with_action(
                            palette,
                            EmptyArt::NoMatches,
                            self.locale.message(Message::NoMatchingProfiles),
                            self.locale.message(Message::ProfileFilterDetail),
                            Some(
                                empty_state::clear_search(
                                    self.locale,
                                    palette,
                                    &self.profile_filter,
                                )
                                .into_any_element(),
                            ),
                        ),
                    ),
                );
            }
            let cards = profiles.into_iter().map(|(profile, name)| {
                let next = selected == Some(profile);
                #[cfg(any(target_os = "linux", target_os = "macos", windows))]
                let active =
                    self.state().1.is_some() && self.snapshot.profile.as_ref() == Some(profile);
                #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
                let active = false;
                #[cfg(any(target_os = "linux", target_os = "macos", windows))]
                let applying = self.snapshot.applying_profile.as_ref();
                #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
                let applying: Option<&PathBuf> = None;
                #[cfg(any(target_os = "linux", target_os = "macos", windows))]
                let confirmed_active = overview_current_profile(
                    self.state().1.is_some(),
                    applying.is_some(),
                    self.snapshot.profile.as_deref(),
                ) == Some(profile.as_path());
                #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
                let confirmed_active = false;
                let subscription = self.subscription_for(profile).map(|(_, id)| id);
                let metadata = self
                    .subscription_metadata
                    .get(profile)
                    .and_then(Option::as_ref);
                let unreadable = subscription.is_some()
                    && self
                        .subscription_metadata
                        .get(profile)
                        .is_some_and(Option::is_none);
                let action_id = |action: &str| SharedString::from(format!("{action}:{profile:?}"));
                #[cfg(any(target_os = "linux", target_os = "macos", windows))]
                let apply_intent = self
                    .profile_apply_intent(&self.snapshot)
                    .filter(|_| !unreadable);
                let is_selected_batch =
                    self.profile_select_mode && self.selected_profiles.contains(profile);
                let web_page_url = metadata.and_then(|metadata| metadata.web_page_url.clone());
                let can_remove = !active
                    && applying.is_none()
                    && (subscription.is_some() || self.preferences.profiles().contains(profile));
                let target = ProfileMenuTarget {
                    profile: profile.clone(),
                    display_name: name.clone(),
                    all_order: ordered_paths.clone(),
                    subscription,
                    web_page_url,
                    can_remove,
                    next,
                    unreadable,
                };
                let menu_builder = self.profile_context_menu(target.clone(), cx);
                let context_builder = self.profile_context_menu(target, cx);
                let more = controls::compact_icon_menu_button(
                    palette,
                    action_id("profile-more"),
                    UiIcon::Ellipsis,
                    self.locale
                        .profile_action_label(Message::ProfileMoreActions, &name),
                )
                .dropdown_menu_with_anchor(Anchor::BottomRight, menu_builder);
                let card_border = if is_selected_batch {
                    palette.accent
                } else {
                    profile_card_border(palette, confirmed_active, applying == Some(profile), next)
                };
                let content = div()
                    .min_w_0()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .min_w_0()
                            .min_h(px(26.))
                            .when(!self.profile_select_mode, |row| row.pr(px(34.)))
                            .when(self.profile_select_mode, |row| {
                                row.child(line_icon(
                                    if is_selected_batch {
                                        UiIcon::CircleCheck
                                    } else {
                                        UiIcon::Square
                                    },
                                    if is_selected_batch {
                                        palette.accent
                                    } else {
                                        palette.muted
                                    },
                                    15.,
                                ))
                            })
                            .child(line_icon(
                                if subscription.is_some() {
                                    UiIcon::CloudDownload
                                } else {
                                    UiIcon::FileText
                                },
                                if confirmed_active {
                                    palette.accent
                                } else {
                                    palette.muted
                                },
                                15.,
                            ))
                            .child(
                                div()
                                    .id(action_id("profile-heading"))
                                    .test_support()
                                    .min_w_0()
                                    .flex_1()
                                    .line_clamp(2)
                                    .text_ellipsis()
                                    .text_size(px(16.))
                                    .line_height(px(22.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(if next || confirmed_active {
                                        palette.accent
                                    } else {
                                        palette.text
                                    }))
                                    .child(
                                        SharedString::from(name.clone()).test_text(name.clone()),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .id(action_id("profile-status"))
                            .test_support()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1()
                            .child(div().text_xs().text_color(rgb(palette.muted)).child(
                                locale.message(if subscription.is_some() {
                                    Message::SubscriptionDetail
                                } else {
                                    Message::LocalProfileSource
                                }),
                            ))
                            .when(confirmed_active, |row| {
                                row.child(compact_chip(
                                    locale.message(Message::Running),
                                    palette.good,
                                    palette.good_fill,
                                ))
                            })
                            .when(next, |row| {
                                row.child(compact_chip(
                                    locale.message(Message::NextSession),
                                    palette.accent,
                                    palette.accent_fill,
                                ))
                            })
                            .when(applying == Some(profile), |row| {
                                row.child(compact_chip(
                                    locale.message(Message::Applying),
                                    palette.accent,
                                    palette.accent_fill,
                                ))
                            }),
                    )
                    .when(unreadable, |card| {
                        card.child(profiles_layout::metadata_row(
                            palette,
                            UiIcon::SearchX,
                            locale.message(Message::SubscriptionReadFailed),
                        ))
                    })
                    .when_some(metadata, |card, metadata| {
                        let schedule = metadata.interval.map(|interval| {
                            let (label, minutes) = match interval {
                                DisplayInterval::Local(minutes) => {
                                    (Message::SubscriptionLocalInterval, minutes)
                                }
                                DisplayInterval::Provider(minutes) => {
                                    (Message::SubscriptionProviderInterval, minutes)
                                }
                            };
                            locale.subscription_interval(label, minutes)
                        });
                        let update = if metadata.automatic_refresh_due_at.is_some() {
                            schedule.unwrap_or_else(|| {
                                locale.message(Message::SubscriptionAutoEnabled).to_owned()
                            })
                        } else {
                            locale.message(Message::SubscriptionManualOnly).to_owned()
                        };
                        card.child(profiles_layout::metadata_row(
                            palette,
                            UiIcon::Clock,
                            update,
                        ))
                        .when_some(
                            metadata
                                .user_info
                                .and_then(|info| info.traffic)
                                .filter(|usage| usage.total_bytes > 0),
                            |card, usage| {
                                let label = locale.subscription_usage(
                                    &bytes(usage.used_bytes),
                                    &bytes(usage.total_bytes),
                                );
                                let percent = (100. * usage.used_bytes as f64
                                    / usage.total_bytes as f64)
                                    .clamp(0., 100.);
                                let color = if percent >= 95. {
                                    palette.error
                                } else if percent >= 80. {
                                    palette.warn
                                } else {
                                    palette.accent
                                };
                                card.child(profiles_layout::metadata_row(
                                    palette,
                                    UiIcon::CloudDownload,
                                    label.clone(),
                                ))
                                .child(
                                    gpui_kit::component::progress::Progress::new(action_id(
                                        "profile-usage",
                                    ))
                                    .accessibility_label(label)
                                    .value(percent as f32)
                                    .color(rgb(color))
                                    .h(px(4.)),
                                )
                            },
                        )
                        .when_some(
                            metadata
                                .user_info
                                .and_then(|info| info.expires_unix)
                                .and_then(provider_date),
                            |card, date| {
                                card.child(profiles_layout::metadata_row(
                                    palette,
                                    UiIcon::Clock,
                                    locale.subscription_expiry(&date),
                                ))
                            },
                        )
                    });
                let path = profile.clone();
                let clickable = |id, label: String| {
                    profiles_layout::card_padding(SemanticButton::new(id))
                        .accessibility_label(label)
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .items_start()
                        .justify_start()
                        .rounded_md()
                        .cursor_pointer()
                        .hover(move |s| s.bg(rgb(palette.hover)))
                        .focus_visible(move |s| s.bg(rgb(palette.hover)))
                };
                let primary = if self.profile_select_mode {
                    clickable(action_id("profile-select"), name.clone())
                        .aria_toggled(if is_selected_batch {
                            accesskit::Toggled::True
                        } else {
                            accesskit::Toggled::False
                        })
                        .child(content)
                        .on_click(cx.listener(move |paw, _, _, cx| {
                            if !paw.selected_profiles.remove(&path) {
                                paw.selected_profiles.insert(path.clone());
                            }
                            cx.notify();
                        }))
                        .into_any_element()
                } else {
                    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
                    if let Some(intent) = apply_intent {
                        let action = match (intent, active) {
                            (ProfileApplyIntent::Cold(_), _) => Message::ApplyProfile,
                            (ProfileApplyIntent::Live(_), true) => Message::Reload,
                            (ProfileApplyIntent::Live(_), false) => Message::ApplyLive,
                        };
                        clickable(
                            action_id("profile-apply"),
                            locale.profile_action_label(action, &name),
                        )
                        .child(content)
                        .child(profiles_layout::card_action(
                            palette,
                            locale.message(action),
                        ))
                        .on_click(cx.listener(move |paw, _, _, cx| {
                            paw.apply_local_profile(path.clone(), intent);
                            cx.notify();
                        }))
                        .into_any_element()
                    } else if can_stage_on_card && !next && !unreadable {
                        clickable(
                            action_id("profile-use"),
                            locale.profile_action_label(Message::UseOnNextStart, &name),
                        )
                        .child(content)
                        .child(profiles_layout::card_action(
                            palette,
                            locale.message(Message::UseOnNextStart),
                        ))
                        .on_click(cx.listener(move |paw, _, _, cx| {
                            paw.select_local_profile(path.clone());
                            cx.notify();
                        }))
                        .into_any_element()
                    } else {
                        profiles_layout::card_padding(div())
                            .child(content)
                            .into_any_element()
                    }
                    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
                    profiles_layout::card_padding(div())
                        .child(content)
                        .into_any_element()
                };
                let drag_path = profile.clone();
                let drop_target = profile.clone();
                let drop_order = ordered_paths.clone();
                profiles_layout::profile_card(palette, card_border)
                    .id(action_id("profile-card"))
                    .test_support()
                    .relative()
                    .when(is_selected_batch, |card| card.bg(rgb(palette.accent_fill)))
                    .when(!self.profile_select_mode, |card| {
                        card.on_drag(drag_path, move |_, _, _, cx| {
                            cx.new(|_| DraggedProfile {
                                label: name.clone(),
                                palette,
                            })
                        })
                        .drag_over::<PathBuf>(move |style, _, _, _| {
                            style.bg(rgb(palette.accent_fill))
                        })
                        .on_drop(cx.listener(
                            move |paw, source: &PathBuf, _, cx| {
                                if source != &drop_target {
                                    let _ = paw.preferences.move_profile(
                                        &drop_order,
                                        source,
                                        &drop_target,
                                    );
                                    cx.notify();
                                }
                            },
                        ))
                    })
                    .child(primary)
                    .when(!self.profile_select_mode, |card| {
                        card.child(div().absolute().top(px(10.)).right_3().child(more))
                    })
                    .context_menu(context_builder)
            });
            page = page.child(layout.cards(cards));
        }
        #[cfg(any(target_os = "linux", windows))]
        if !self.snapshot.diagnostics.is_empty() {
            return page.child(
                themed_card(palette)
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .child(self.locale.message(Message::LastStartDiagnostics)),
                    )
                    .children(self.snapshot.diagnostics.iter().take(40).map(|d| {
                        div()
                            .mt_2()
                            .text_sm()
                            .child(div().font_weight(FontWeight::MEDIUM).child(d.path.clone()))
                            .child(div().text_color(rgb(palette.muted)).child(d.message))
                    })),
            );
        }
        page
    }
}
