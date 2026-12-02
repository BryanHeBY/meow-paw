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

struct ProfileMenuTarget {
    profile: PathBuf,
    all_order: Vec<PathBuf>,
    subscription: Option<SubscriptionId>,
    web_page_url: Option<String>,
    can_remove: bool,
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
            next,
            unreadable,
        } = target;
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
            if let Some(id) = subscription {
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
                let display_name = profile
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("Profile")
                    .to_owned();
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
                let path_str = profile.to_string_lossy().into_owned();
                menu = menu.separator().item(
                    PopupMenuItem::new(locale.message(Message::CopyProfilePath)).on_click(
                        move |_, window, cx| {
                            notice::copy(
                                path_str.clone(),
                                locale,
                                Message::ProfilePathCopied,
                                window,
                                cx,
                            );
                        },
                    ),
                );
            }
            if can_remove {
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
                                paw.prepare_subscription_removal(path.clone(), window, cx);
                            } else {
                                match paw.preferences.forget_profile(&path) {
                                    Ok(()) => {
                                        if paw.revealed_local_profile_path.as_ref() == Some(&path) {
                                            paw.revealed_local_profile_path = None;
                                        }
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
                if self.revealed_local_profile_path.as_ref() == Some(&path) {
                    self.revealed_local_profile_path = None;
                }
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

    fn local_profile_path_toggle(
        &self,
        profile: &std::path::Path,
        name: &str,
        expanded: bool,
        cx: &mut Context<Self>,
    ) -> SemanticButton {
        let palette = self.content_palette();
        let action = if expanded {
            Message::HideProfilePath
        } else {
            Message::ShowProfilePath
        };
        let path = profile.to_owned();
        semantic_secondary_button(
            palette,
            SharedString::from(format!("profile-path-toggle:{profile:?}")),
            self.locale.message(action),
        )
        .accessibility_label(self.locale.profile_action_label(action, name))
        .aria_expanded(expanded)
        .flex_shrink_0()
        .text_xs()
        .px_2()
        .on_click(cx.listener(move |paw, event, _, cx| {
            if matches!(event, ClickEvent::Keyboard(_)) {
                cx.stop_propagation();
            }
            paw.revealed_local_profile_path =
                (paw.revealed_local_profile_path.as_ref() != Some(&path)).then(|| path.clone());
            cx.notify();
        }))
    }

    fn local_profile_path_details(
        &self,
        profile: &std::path::Path,
        name: &str,
    ) -> impl IntoElement {
        let palette = self.content_palette();
        use gpui_kit::base::TestTextExt;

        let display: SharedString = profile.to_string_lossy().into_owned().into();
        let clipboard = display.clone();
        let locale = self.locale;
        div()
            .id(SharedString::from(format!(
                "profile-path-details:{profile:?}"
            )))
            .test_support()
            .rounded_md()
            .bg(rgb(palette.canvas))
            .p_2()
            .flex()
            .flex_col()
            .gap_1()
            .min_w_0()
            .child(
                div()
                    .id("path-scroll")
                    .overflow_x_scroll()
                    .whitespace_nowrap()
                    .text_xs()
                    .text_color(rgb(palette.muted))
                    .child(display.clone().test_text(display)),
            )
            .child(
                div().child(
                    semantic_secondary_button(
                        palette,
                        "copy-path",
                        self.locale.message(Message::CopyProfilePath),
                    )
                    .accessibility_label(
                        self.locale
                            .profile_action_label(Message::CopyProfilePath, name),
                    )
                    .text_xs()
                    .px_2()
                    .on_click(move |event, window, cx| {
                        if matches!(event, ClickEvent::Keyboard(_)) {
                            cx.stop_propagation();
                        }
                        notice::copy(
                            clipboard.to_string(),
                            locale,
                            Message::ProfilePathCopied,
                            window,
                            cx,
                        );
                    }),
                ),
            )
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
        let palette = self.content_palette();
        let browse = secondary_button(
            palette,
            "select-profile",
            self.file_picker_caption(file_picker::Kind::Profile, Message::AttachLocalYaml),
        )
        .on_click(cx.listener(|this, _, _, cx| this.choose_file(file_picker::Kind::Profile, cx)));
        let subscription_available = self.preferences.subscription_dir().is_some();
        #[cfg(all(test, feature = "visual-test", target_os = "linux"))]
        let subscription_available = subscription_available
            || matches!(
                self.local_yaml_import,
                local_yaml_import::State::TestAvailable
            );
        let can_add_subscription = subscription_available
            && !self.subscription_entry_open
            && !self.subscription_busy
            && self.subscription_rename.is_none();
        let add_subscription = can_add_subscription.then(|| {
            subscription_button(
                "import-subscription",
                self.locale.message(Message::AddSubscription),
                false,
                cx,
            )
            .track_focus(&self.subscription_add_focus)
            .on_click(cx.listener(|paw, _, window, cx| {
                paw.subscription_entry_open = true;
                paw.subscription_notice = None;
                paw.subscription_url
                    .as_ref()
                    .unwrap()
                    .focus_handle(cx)
                    .focus(window, cx);
                cx.notify();
            }))
        });
        let source_actions = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .id("profiles-source-actions")
            .test_support()
            .children(add_subscription)
            .child(browse)
            .children(self.subscription_batch_action(cx));
        #[cfg(any(target_os = "linux", target_os = "macos", windows))]
        let source_actions = source_actions.children(self.runtime_settings_toggle(cx));
        let filter = div()
            .flex_basis(px(200.))
            .flex_grow(1.)
            .min_w_0()
            .flex()
            .items_center()
            .gap_3()
            .child(section_label(
                palette,
                self.locale.message(Message::ProfileNameFilter),
            ))
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(&self.profile_filter)
                        .id("profiles-filter-field")
                        .cleanable(true),
                ),
            )
            .child(page_search::options_menu(self, Page::Profiles, cx));
        let pattern = self.search_pattern(Page::Profiles, &self.profile_filter.read(cx).value());
        let toolbar = profiles_layout::toolbar()
            .id("profiles-toolbar")
            .test_support()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_3()
                    .child(source_actions)
                    .child(filter),
            )
            .when(
                matches!(pattern, page_search::Pattern::Invalid),
                |toolbar| toolbar.child(page_search::invalid_message(self.locale, palette)),
            )
            .children(self.local_yaml_import_panel(cx));
        tools.toolbar = Some(toolbar.into_any_element());
        let chrome = self.chrome_palette();
        let use_proxy = self.preferences.subscription_use_proxy();
        let proxy_toggle = SemanticButton::new("profiles-proxy-update")
            .accessibility_label(self.locale.message(Message::ProfileUpdateViaProxy))
            .aria_toggled(if use_proxy {
                gpui_kit::accesskit::Toggled::True
            } else {
                gpui_kit::accesskit::Toggled::False
            })
            .h(px(30.))
            .px_3()
            .flex()
            .items_center()
            .justify_center()
            .rounded_md()
            .border_1()
            .border_color(rgb(if use_proxy {
                chrome.accent
            } else {
                chrome.line
            }))
            .bg(rgb(if use_proxy {
                chrome.accent_fill
            } else {
                chrome.surface
            }))
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(if use_proxy {
                chrome.accent
            } else {
                chrome.text
            }))
            .cursor_pointer()
            .hover(move |s| s.bg(rgb(chrome.hover)))
            .child(self.locale.message(Message::ProfileUpdateViaProxy))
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
        let enhance_menu_btn =
            {
                use gpui_kit::component::Sizable;
                let paw_entity = cx.weak_entity();
                let locale = self.locale;
                Button::new("profiles-enhance-menu")
                    .small()
                    .h(px(30.))
                    .px_3()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .accessibility_label(locale.message(Message::ProfileEnhanceTools))
                    .label(format!(
                        "{} ▾",
                        locale.message(Message::ProfileEnhanceTools)
                    ))
                    .dropdown_menu_with_anchor(Anchor::BottomRight, move |menu, _, _| {
                        let p1 = paw_entity.clone();
                        let p2 = paw_entity.clone();
                        let p3 = paw_entity.clone();
                        let p4 = paw_entity.clone();
                        let p5 = paw_entity.clone();
                        menu.item(
                            PopupMenuItem::new(locale.message(Message::EnhanceGlobalMerge))
                                .on_click(move |_, window, cx| {
                                    let _ = p1.update(cx, |paw, cx| {
                                        paw.open_merge_editor_dialog(None, window, cx);
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(locale.message(Message::EnhanceRulesEditor))
                                .on_click(move |_, window, cx| {
                                    let _ = p2.update(cx, |paw, cx| {
                                        paw.open_rules_editor_dialog(
                                            Vec::new(),
                                            Message::EnhanceRulesEditor,
                                            window,
                                            cx,
                                        );
                                    });
                                }),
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
                            PopupMenuItem::new(locale.message(Message::EnhanceProxyChain))
                                .on_click(move |_, window, cx| {
                                    let _ = p4.update(cx, |paw, cx| {
                                        paw.open_proxy_chain_dialog(window, cx);
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(locale.message(Message::EnhanceScriptEditor))
                                .on_click(move |_, window, cx| {
                                    let _ = p5.update(cx, |paw, cx| {
                                        paw.open_script_editor_dialog(window, cx);
                                    });
                                }),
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
        let ordered_paths = self
            .preferences
            .ordered_profiles(selected, &self.subscription_paths);
        let mut page = div()
            .flex()
            .flex_col()
            .gap_3()
            .when(self.preferences.has_persistent_file(), |el| {
                el.drag_over::<ExternalPaths>(move |style, _, _, _| {
                    style
                        .rounded_lg()
                        .border_2()
                        .border_color(rgb(palette.accent))
                        .bg(rgb(palette.accent_fill))
                })
                .on_drop(cx.listener(|this, drop: &ExternalPaths, _, cx| {
                    this.import_yaml_copies(drop.paths().to_vec(), cx);
                }))
            })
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
        if self.preferences.subscription_dir().is_some() && self.subscription_entry_open {
            page = page.child(
                themed_card(palette)
                    .id("subscription-entry")
                    .on_key_down(cx.listener(|paw, event: &KeyDownEvent, window, cx| {
                        // Leave input keystrokes to the input's IME and editing handlers.
                        if event.keystroke.key == "escape"
                            && !paw.subscription_busy
                            && !event.keystroke.modifiers.modified()
                            && !paw
                                .subscription_url
                                .as_ref()
                                .unwrap()
                                .focus_handle(cx)
                                .is_focused(window)
                        {
                            paw.cancel_subscription(window, cx);
                            cx.stop_propagation();
                        }
                    }))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(section_label(
                        palette,
                        self.locale.message(Message::SubscriptionUrl),
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(div().flex_basis(px(260.)).flex_grow(1.).min_w_0().child(
                                Input::new(self.subscription_url.as_ref().unwrap()).cleanable(true),
                            ))
                            .child(
                                div()
                                    .flex()
                                    .flex_shrink_0()
                                    .gap_2()
                                    .child(
                                        subscription_button(
                                            "paste-subscription-url",
                                            self.locale.message(Message::ProfilePasteUrl),
                                            false,
                                            cx,
                                        )
                                        .disabled(self.subscription_busy)
                                        .on_click(
                                            cx.listener(|paw, _, window, cx| {
                                                if let Some(text) = cx
                                                    .read_from_clipboard()
                                                    .and_then(|item| item.text())
                                                    && let Some(input) =
                                                        paw.subscription_url.as_ref()
                                                {
                                                    input.update(cx, |state, cx| {
                                                        state.set_value(
                                                            text.trim().to_owned(),
                                                            window,
                                                            cx,
                                                        );
                                                    });
                                                }
                                            }),
                                        ),
                                    )
                                    .child(
                                        subscription_button(
                                            "confirm-subscription",
                                            self.locale.message(Message::ImportSubscription),
                                            true,
                                            cx,
                                        )
                                        .disabled(self.subscription_busy)
                                        .on_click(
                                            cx.listener(|paw, _, _, cx| {
                                                paw.import_subscription(cx)
                                            }),
                                        ),
                                    )
                                    .child(
                                        subscription_button(
                                            "cancel-subscription",
                                            self.locale.message(Message::CancelSubscription),
                                            false,
                                            cx,
                                        )
                                        .disabled(self.subscription_busy)
                                        .on_click(
                                            cx.listener(|paw, _, window, cx| {
                                                paw.cancel_subscription(window, cx)
                                            }),
                                        ),
                                    ),
                            ),
                    )
                    .when_some(
                        subscription_form_status(
                            self.subscription_busy,
                            self.subscription_busy_message,
                            self.subscription_notice,
                        ),
                        |form, message| {
                            form.child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(
                                        if self.subscription_busy
                                            || message == Message::SubscriptionSaved
                                        {
                                            palette.muted
                                        } else {
                                            palette.error
                                        },
                                    ))
                                    .child(self.locale.message(message)),
                            )
                        },
                    ),
            );
        }
        if !self.subscription_entry_open
            && self.subscription_rename.is_none()
            && (self.subscription_busy || self.subscription_notice.is_some())
        {
            page = page.child(div().text_sm().text_color(rgb(palette.muted)).child(
                if self.subscription_busy {
                    self.locale.message(self.subscription_busy_message)
                } else {
                    self.subscription_notice
                        .map(|message| self.locale.message(message))
                        .unwrap_or_default()
                },
            ));
        }
        #[cfg(any(target_os = "linux", windows))]
        if !ordered_paths.is_empty() && self.binary.is_none() {
            page = page.child(
                div()
                    .text_sm()
                    .child(self.locale.message(Message::ProfileApplyNeedsEngine))
                    .child(
                        semantic_secondary_button(
                            palette,
                            "profile-engine-settings",
                            self.locale.message(Message::ChooseEngine),
                        )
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
                empty_state::centered_panel(
                    palette,
                    EmptyArt::MissingConfig,
                    self.locale.message(Message::NoLocalProfiles),
                    self.locale.message(Message::ImportYamlDetail),
                    None,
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
                    profile_card_visible(
                        matches,
                        self.subscription_rename.as_ref() == Some(profile)
                            || self
                                .subscription_removal
                                .as_ref()
                                .is_some_and(|(path, _)| path == profile),
                    )
                    .then_some((profile, name))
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
                let (live, applying) = (
                    self.state().1.is_some(),
                    self.snapshot.applying_profile.as_ref(),
                );
                #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
                let (live, applying): (bool, Option<&PathBuf>) = (false, None);
                #[cfg(any(target_os = "linux", target_os = "macos", windows))]
                let confirmed_active = overview_current_profile(
                    live,
                    applying.is_some(),
                    self.snapshot.profile.as_deref(),
                ) == Some(profile.as_path());
                #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
                let confirmed_active = false;
                let use_path = profile.clone();
                let forget_path = profile.clone();
                let detach_path = profile.clone();
                let remove_path = profile.clone();
                let subscription = self.subscription_for(profile).map(|(_, id)| id);
                let unreadable = subscription.is_some()
                    && self
                        .subscription_metadata
                        .get(profile)
                        .is_some_and(Option::is_none);
                let action_id = |action: &str| SharedString::from(format!("{action}:{profile:?}"));
                #[cfg(any(target_os = "linux", target_os = "macos", windows))]
                let apply_action = self.profile_apply_intent(&self.snapshot)
                    .filter(|_| !unreadable)
                    .map(|intent| {
                        let path = profile.clone();
                        let action = match (intent, active) {
                            (ProfileApplyIntent::Cold(_), _) => Message::ApplyProfile,
                            (ProfileApplyIntent::Live(_), true) => Message::Reload,
                            (ProfileApplyIntent::Live(_), false) => Message::ApplyLive,
                        };
                        subscription_button(action_id("profile-apply"), self.locale.message(action), true, cx)
                            .accessibility_label(self.locale.profile_action_label(action, &name))
                            .on_click(cx.listener(move |paw, _, _, cx| {
                                paw.apply_local_profile(path.clone(), intent);
                                cx.notify();
                            }))
                    });
                #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
                let apply_action: Option<Button> = None;
                let has_live_action = live && apply_action.is_some();
                let path_expanded = subscription.is_none()
                    && self.revealed_local_profile_path.as_deref() == Some(profile.as_path());
                let metadata = self.subscription_metadata.get(profile).and_then(Option::as_ref);
                let user_info = metadata.and_then(|metadata| metadata.user_info);
                let interval = metadata.and_then(|metadata| {
                        metadata.interval.map(|interval| {
                            let (label, minutes) = match interval {
                                DisplayInterval::Local(minutes) => {
                                    (Message::SubscriptionLocalInterval, minutes)
                                }
                                DisplayInterval::Provider(minutes) => {
                                    (Message::SubscriptionProviderInterval, minutes)
                                }
                            };
                            self.locale.subscription_interval(label, minutes)
                        })
                    });
                let is_selected_batch =
                    self.profile_select_mode && self.selected_profiles.contains(profile);
                let drag_path = profile.clone();
                let drop_target = profile.clone();
                let drop_order = ordered_paths.clone();
                let drag_label = name.clone();
                let toggle_select_path = profile.clone();
                let web_page_url = metadata.and_then(|metadata| metadata.web_page_url.clone());
                let can_remove = !confirmed_active && !active && applying.is_none();
                let menu_builder = self.profile_context_menu(
                    ProfileMenuTarget {
                        profile: profile.clone(),
                        all_order: ordered_paths.clone(),
                        subscription,
                        web_page_url: web_page_url.clone(),
                        can_remove,
                        next,
                        unreadable,
                    },
                    cx,
                );
                let more_button = Button::new(action_id("profile-more"))
                    .xsmall()
                    .accessibility_label(
                        self.locale
                            .profile_action_label(Message::ProfileMoreActions, &name),
                    )
                    .label("···")
                    .dropdown_menu_with_anchor(Anchor::BottomRight, menu_builder);
                let context_builder = self.profile_context_menu(
                    ProfileMenuTarget {
                        profile: profile.clone(),
                        all_order: ordered_paths.clone(),
                        subscription,
                        web_page_url,
                        can_remove,
                        next,
                        unreadable,
                    },
                    cx,
                );
                let card_border = if is_selected_batch {
                    palette.accent
                } else {
                    profile_card_border(palette, confirmed_active, applying == Some(profile), next)
                };
                profiles_layout::profile_card(palette, card_border)
                    .id(action_id("profile-card"))
                    .test_support()
                    .when(is_selected_batch, |card| card.bg(rgb(palette.accent_fill)))
                    .when(self.profile_select_mode, |card| {
                        card.cursor_pointer().on_click(cx.listener(move |paw, _, _, cx| {
                            if !paw.selected_profiles.remove(&toggle_select_path) {
                                paw.selected_profiles.insert(toggle_select_path.clone());
                            }
                            cx.notify();
                        }))
                    })
                    .when(!self.profile_select_mode, |card| {
                        card.on_drag(drag_path, move |_, _, _, cx| {
                            cx.new(|_| DraggedProfile {
                                label: drag_label.clone(),
                                palette,
                            })
                        })
                        .drag_over::<PathBuf>(move |style, _, _, _| {
                            style.bg(rgb(palette.accent_fill))
                        })
                        .on_drop(cx.listener(move |paw, source: &PathBuf, _, cx| {
                            if source != &drop_target {
                                let _ = paw.preferences.move_profile(
                                    &drop_order,
                                    source,
                                    &drop_target,
                                );
                                cx.notify();
                            }
                        }))
                    })
                    .child(
                        div().flex().items_center().gap_2().min_w_0()
                        .when(self.profile_select_mode, |row| {
                            row.child(line_icon(
                                if is_selected_batch {
                                    "icons/circle-check.svg"
                                } else {
                                    "icons/square.svg"
                                },
                                if is_selected_batch {
                                    palette.accent
                                } else {
                                    palette.muted
                                },
                                16.,
                            ))
                        })
                        .child(line_icon(
                            if subscription.is_some() { "icons/cloud-download.svg" } else { "icons/file-text.svg" },
                            if confirmed_active { palette.accent } else { palette.muted },
                            18.,
                        ))
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .text_size(px(15.))
                                .line_height(px(22.))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(if confirmed_active {
                                    palette.accent
                                } else {
                                    palette.text
                                }))
                                .truncate()
                                .child(SharedString::from(name.clone()).test_text(name.clone())),
                        )
                        .when(subscription.is_none(), |row| {
                            row.child(
                                div()
                                    .id(action_id("profile-path-toggle-wrap"))
                                    .on_click(|_, _, cx| cx.stop_propagation())
                                    .child(self.local_profile_path_toggle(
                                        profile.as_path(),
                                        &name,
                                        path_expanded,
                                        cx,
                                    )),
                            )
                        })
                        .child(
                            div()
                                .id(action_id("profile-more-wrap"))
                                .flex_shrink_0()
                                .on_click(|_, _, cx| cx.stop_propagation())
                                .child(more_button),
                        ),
                    )
                    .child(
                        div()
                            .id(action_id("profile-source"))
                            .test_support()
                            .text_xs()
                            .text_color(rgb(palette.muted))
                            .child(self.locale.message(if subscription.is_some() {
                                Message::SubscriptionDetail
                            } else {
                                Message::LocalProfileSource
                            })),
                    )
                    .when(path_expanded, |card| card.child(
                        self.local_profile_path_details(profile.as_path(), &name),
                    ))
                    .child(
                        div()
                            .id(action_id("profile-status"))
                            .test_support()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .when(confirmed_active, |el| {
                                el.child(chip(self.locale.message(Message::Running), palette.good, palette.good_fill))
                            })
                            .when(next, |el| {
                                el.child(chip(self.locale.message(Message::NextSession), palette.accent, palette.accent_fill))
                            })
                            .when(applying == Some(profile), |el| {
                                el.child(chip(self.locale.message(Message::Applying), palette.accent, palette.accent_fill))
                            })
                            .when(!confirmed_active && !next && applying != Some(profile), |el| {
                                el.child(compact_chip(
                                    self.locale.message(Message::ProfileSaved),
                                    palette.muted,
                                    palette.canvas,
                                ))
                            }),
                    )
                    .when(subscription.is_some(), |card| {
                        card.child(profiles_layout::metadata_row(palette,
                            if unreadable { "icons/search-x.svg" } else { "icons/clock.svg" },
                            self.locale.message(if unreadable {
                                Message::SubscriptionReadFailed
                            } else if metadata.is_some_and(|metadata| metadata.automatic_refresh_due_at.is_some()) {
                                Message::SubscriptionAutoEnabled
                            } else {
                                Message::SubscriptionManualOnly
                            }),
                        ))
                        .when_some(interval, |card, interval| {
                            card.child(profiles_layout::metadata_row(palette, "icons/clock.svg", interval))
                        })
                        .when_some(user_info.and_then(|info| info.traffic).filter(|usage| usage.total_bytes > 0), |card, usage| {
                            let label = self.locale.subscription_usage(
                                &bytes(usage.used_bytes), &bytes(usage.total_bytes),
                            );
                            let percent = (100.0 * usage.used_bytes as f64 / usage.total_bytes as f64).clamp(0.0, 100.0);
                            let bar_color = if percent >= 95.0 {
                                palette.error
                            } else if percent >= 80.0 {
                                palette.warn
                            } else {
                                palette.accent
                            };
                            card.child(profiles_layout::metadata_row(
                                palette, "icons/cloud-download.svg", label.clone(),
                            )).child(
                                gpui_kit::component::progress::Progress::new(action_id("profile-usage"))
                                    .accessibility_label(label)
                                    .value(percent as f32)
                                    .color(rgb(bar_color))
                                    .h(px(6.))
                            )
                        })
                        .when_some(user_info.and_then(|info| info.expires_unix).and_then(provider_date), |card, date| {
                            card.child(profiles_layout::metadata_row(palette,
                                "icons/clock.svg",
                                self.locale.subscription_expiry(&date),
                            ))
                        })
                    })
                    .when(self.subscription_rename.as_ref() == Some(profile), |card| {
                        card.child(
                            div()
                                .id(action_id("rename-editor"))
                                .on_key_down(cx.listener(
                                    |paw, event: &KeyDownEvent, window, cx| {
                                        // Keep input keystrokes with its IME and editing handlers.
                                        if event.keystroke.key == "escape"
                                            && !paw.subscription_busy
                                            && !event.keystroke.modifiers.modified()
                                            && !paw
                                                .subscription_name
                                                .focus_handle(cx)
                                                .is_focused(window)
                                        {
                                            paw.cancel_rename(window, cx);
                                            cx.stop_propagation();
                                        }
                                    },
                                ))
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(section_label(palette,
                                    self.locale.message(Message::SubscriptionName),
                                ))
                                .child(
                                    Input::new(&self.subscription_name)
                                        .cleanable(true)
                                        .disabled(self.subscription_busy),
                                )
                                .when_some(
                                    subscription_form_status(
                                        self.subscription_busy,
                                        self.subscription_busy_message,
                                        self.subscription_notice,
                                    ),
                                    |form, message| {
                                        form.child(
                                            div()
                                                .text_sm()
                                                .text_color(rgb(if self.subscription_busy {
                                                    palette.muted
                                                } else {
                                                    palette.error
                                                }))
                                                .child(self.locale.message(message)),
                                        )
                                    },
                                )
                                .child(
                                    div()
                                        .flex()
                                        .gap_2()
                                        .child(
                                            subscription_button(
                                                action_id("rename-save"),
                                                self.locale.message(Message::SaveSubscriptionName),
                                                true,
                                                cx,
                                            )
                                            .disabled(self.subscription_busy)
                                            .on_click(
                                                cx.listener(|paw, _, _, cx| paw.save_rename(cx)),
                                            ),
                                        )
                                        .child(
                                            subscription_button(
                                                action_id("rename-cancel"),
                                                self.locale.message(Message::CancelSubscription),
                                                false,
                                                cx,
                                            )
                                            .disabled(self.subscription_busy)
                                            .on_click(
                                                cx.listener(|paw, _, window, cx| {
                                                    paw.cancel_rename(window, cx)
                                                }),
                                            ),
                                        ),
                                ),
                        )
                    })
                    .when(
                        self.subscription_removal
                            .as_ref()
                            .is_some_and(|(path, _)| path == profile),
                        |card| {
                            card.child(
                                div()
                                    .id(action_id("removal-confirmation"))
                                    .on_key_down(cx.listener(|paw, event: &KeyDownEvent, _, cx| {
                                        if event.keystroke.key == "escape"
                                            && !event.keystroke.modifiers.modified()
                                        {
                                            paw.subscription_removal = None;
                                            cx.stop_propagation();
                                            cx.notify();
                                        }
                                    }))
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(self.locale.message(Message::RemoveSubscriptionDetail))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .gap_2()
                                            .child(
                                                subscription_button(
                                                    action_id("removal-confirm"),
                                                    self.locale.message(
                                                        Message::ConfirmRemoveSubscription,
                                                    ),
                                                    false,
                                                    cx,
                                                )
                                                .on_click(cx.listener(|paw, _, _, cx| {
                                                    paw.confirm_subscription_removal(cx)
                                                })),
                                            )
                                            .child(
                                                subscription_button(
                                                    action_id("removal-cancel"),
                                                    self.locale
                                                        .message(Message::CancelSubscription),
                                                    false,
                                                    cx,
                                                )
                                                .track_focus(&self.subscription_removal_focus)
                                                .on_click(cx.listener(|paw, _, _, cx| {
                                                    paw.subscription_removal = None;
                                                    paw.subscription_notice = None;
                                                    cx.notify();
                                                })),
                                            ),
                                    ),
                            )
                        },
                    )
                    .when(has_live_action, |card| {
                        card.child(
                            div()
                                .id(action_id("profiles-live-apply-warning"))
                                .test_support()
                                .text_xs()
                                .text_color(rgb(palette.muted))
                                .child(self.locale.message(Message::LiveApplyWarning)),
                        )
                    })
                    .when_some(apply_action, |card, btn| {
                        card.child(
                            div()
                                .id(action_id("profile-apply-wrap"))
                                .on_click(|_, _, cx| cx.stop_propagation())
                                .child(btn),
                        )
                    })
                    .child(
                        div()
                            .id(action_id("profile-actions-wrap"))
                            .on_click(|_, _, cx| cx.stop_propagation())
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .when_some(
                                subscription.filter(|_| {
                                    !self.subscription_busy
                                        && self.subscription_rename.is_none()
                                        && !self.subscription_entry_open
                                }),
                                |el, id| {
                                    let label = self.locale.message(if unreadable {
                                        Message::CheckSavedSubscription
                                    } else {
                                        Message::Refresh
                                    });
                                    el.child(
                                        profile_action_button(palette,
                                            action_id("profile-refresh"),
                                            label,
                                            &name,
                                        )
                                        .on_click(
                                            cx.listener(move |paw, event, _, cx| {
                                                if matches!(event, ClickEvent::Keyboard(_)) {
                                                    cx.stop_propagation();
                                                }
                                                if unreadable {
                                                    paw.check_saved_subscription(id, cx);
                                                } else {
                                                    paw.refresh_subscription(id, cx);
                                                }
                                            }),
                                        ),
                                    )
                                },
                            )
                            .when(subscription.is_none(), |el| {
                                el.children(self.edit_local_profile_action(profile, &name, cx))
                            })
                            .when_some(subscription, |el, id| {
                                el.children(self.subscription_schedule_action(id, profile, &name, cx))
                            })
                            .when(
                                subscription.is_some()
                                    && !self.subscription_busy
                                    && self.subscription_rename.is_none()
                                    && !self.subscription_entry_open
                                    && self
                                        .subscription_metadata
                                        .get(profile)
                                        .is_some_and(Option::is_some),
                                |el| {
                                    let rename_path = profile.clone();
                                    let saved_name = self
                                        .subscription_metadata
                                        .get(profile)
                                        .and_then(Option::as_ref)
                                        .and_then(|metadata| metadata.name.clone())
                                        .unwrap_or_default();
                                    el.child(
                                        profile_action_button(palette,
                                            action_id("profile-rename"),
                                            self.locale.message(Message::RenameSubscription),
                                            &name,
                                        )
                                        .on_click(
                                            cx.listener(move |paw, event, window, cx| {
                                                if matches!(event, ClickEvent::Keyboard(_)) {
                                                    cx.stop_propagation();
                                                }
                                                if paw.subscription_busy
                                                    || paw.subscription_rename.is_some()
                                                {
                                                    return;
                                                }
                                                paw.subscription_name.update(cx, |input, cx| {
                                                    input.set_value(saved_name.clone(), window, cx)
                                                });
                                                paw.subscription_rename = Some(rename_path.clone());
                                                paw.subscription_notice = None;
                                                paw.error = None;
                                                paw.subscription_name
                                                    .focus_handle(cx)
                                                    .focus(window, cx);
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                },
                            )
                            .when(!next && !unreadable, |el| {
                                el.child(
                                    subscription_button(
                                        action_id("profile-use"),
                                        self.locale.message(Message::UseOnNextStart),
                                        false,
                                        cx,
                                    )
                                    .accessibility_label(
                                        self.locale
                                            .profile_action_label(Message::UseOnNextStart, &name),
                                    )
                                    .on_click(cx.listener(
                                        move |paw, _, _, cx| {
                                            paw.select_local_profile(use_path.clone());
                                            cx.notify();
                                        },
                                    )),
                                )
                            })
                            .when(
                                subscription.is_none()
                                    && !active
                                    && applying != Some(profile)
                                    && self.preferences.profiles().contains(profile),
                                |el| {
                                    el.child(
                                        profile_action_button(palette,
                                            action_id("profile-forget"),
                                            self.locale.message(Message::Forget),
                                            &name,
                                        )
                                        .on_click(
                                            cx.listener(move |paw, event, _, cx| {
                                                if matches!(event, ClickEvent::Keyboard(_)) {
                                                    cx.stop_propagation();
                                                }
                                                match paw.preferences.forget_profile(&forget_path) {
                                                    Ok(()) => {
                                                        if paw.revealed_local_profile_path.as_ref()
                                                            == Some(&forget_path)
                                                        {
                                                            paw.revealed_local_profile_path = None;
                                                        }
                                                        if paw.profile.as_ref()
                                                            == Some(&forget_path)
                                                        {
                                                            paw.profile = None;
                                                            #[cfg(any(
                                                                target_os = "linux",
                                                                windows
                                                            ))]
                                                            paw.log_review.reset_pause();
                                                        }
                                                        paw.error = None;
                                                    }
                                                    Err(error) => {
                                                        paw.error = Some(error.to_string())
                                                    }
                                                }
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                },
                            )
                            .when(
                                subscription.is_some()
                                    && self.preferences.profiles().contains(profile)
                                    && !self.subscription_detach_blocked(profile)
                                    && !self.subscription_busy
                                    && self.subscription_removal.is_none(),
                                |el| {
                                    el.child(
                                        profile_action_button(palette,
                                            action_id("profile-detach-subscription"),
                                            self.locale.message(Message::DetachSubscription),
                                            &name,
                                        )
                                        .on_click(cx.listener(move |paw, event, _, cx| {
                                            if matches!(event, ClickEvent::Keyboard(_)) {
                                                cx.stop_propagation();
                                            }
                                            if paw.subscription_detach_blocked(&detach_path) {
                                                paw.subscription_notice = Some(Message::SubscriptionRemoveBlocked);
                                            } else {
                                                paw.subscription_notice = Some(match paw.preferences.detach_inactive_profile(&detach_path) {
                                                    Ok(()) => Message::SubscriptionDetached,
                                                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Message::SubscriptionRemoveBlocked,
                                                    Err(error) => subscription_write_feedback(error, Message::SubscriptionRemoveFailed),
                                                });
                                            }
                                            cx.notify();
                                        })),
                                    )
                                },
                            )
                            .when(
                                subscription.is_some()
                                    && !self.subscription_busy
                                    && self.subscription_rename.is_none()
                                    && !self.subscription_entry_open
                                    && self.subscription_removal.is_none(),
                                |el| {
                                    el.child(
                                        profile_action_button(palette,
                                            action_id("profile-remove-subscription"),
                                            self.locale.message(Message::RemoveSubscription),
                                            &name,
                                        )
                                        .on_click(
                                            cx.listener(move |paw, event, window, cx| {
                                                if matches!(event, ClickEvent::Keyboard(_)) {
                                                    cx.stop_propagation();
                                                }
                                                paw.prepare_subscription_removal(
                                                    remove_path.clone(),
                                                    window,
                                                    cx,
                                                );
                                            }),
                                        ),
                                    )
                                },
                            ),
                    )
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
