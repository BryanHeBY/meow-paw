use super::*;
use gpui_kit::component::input::{Textarea, TextareaState};
use meow_paw::profile::local_editor::{Draft, SaveError, is_imported_copy};
use std::sync::Arc;

#[derive(Default)]
pub(super) struct State {
    opening: bool,
    working: bool,
    notice: Option<Message>,
    editor: Option<Editor>,
}

impl State {
    pub(super) fn rebind_window(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(editor) = self.editor.as_mut() {
            let value = editor.textarea.read(cx).value().to_string();
            editor.textarea = cx.new(|cx| TextareaState::new(window, cx).default_value(value));
        }
    }
}

struct Editor {
    draft: Arc<Draft>,
    textarea: Entity<TextareaState>,
}

impl Paw {
    pub(super) fn edit_local_profile_action(
        &self,
        path: &Path,
        name: &str,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let palette = self.content_palette();
        if self.profile_editor.opening
            || self.profile_editor.editor.is_some()
            || !self
                .preferences
                .profiles()
                .iter()
                .any(|candidate| candidate == path)
        {
            return None;
        }
        let directory = self
            .preferences
            .subscription_dir()?
            .with_file_name("local-profiles");
        if !is_imported_copy(&directory, path) {
            return None;
        }
        let id = SharedString::from(format!("edit-imported-yaml:{path:?}"));
        let path = path.to_owned();
        Some(
            profile_action_button(
                palette,
                id,
                self.locale.message(Message::EditLocalProfile),
                name,
            )
            .on_click(cx.listener(move |paw, event, _, cx| {
                if matches!(event, ClickEvent::Keyboard(_)) {
                    cx.stop_propagation();
                }
                paw.open_local_profile_editor(directory.clone(), path.clone(), cx);
            })),
        )
    }

    pub(super) fn local_profile_editor_panel(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let palette = self.content_palette();
        let state = &self.profile_editor;
        if !state.opening && state.editor.is_none() && state.notice.is_none() {
            return None;
        }
        let panel = themed_card(palette)
            .id("local-profile-editor")
            .test_support()
            .flex()
            .flex_col()
            .gap_2()
            .child(section_label(
                palette,
                self.locale.message(Message::EditLocalProfile),
            ));
        if state.opening {
            return Some(panel.child(self.locale.message(Message::EditLocalProfileLoading)));
        }
        let panel = panel.when_some(state.notice, |panel, notice| {
            panel.child(div().text_sm().child(self.locale.message(notice)))
        });
        let Some(editor) = state.editor.as_ref() else {
            return Some(panel);
        };
        let validate = subscription_button(
            "validate-imported-yaml",
            self.locale.message(Message::EditLocalProfileValidate),
            false,
            cx,
        )
        .disabled(state.working)
        .on_click(cx.listener(|paw, _, _, cx| paw.check_local_profile_editor(false, cx)));
        let save = subscription_button(
            "save-imported-yaml",
            self.locale.message(Message::EditLocalProfileSave),
            true,
            cx,
        )
        .disabled(state.working)
        .on_click(cx.listener(|paw, _, _, cx| paw.check_local_profile_editor(true, cx)));
        let close = subscription_button(
            "close-imported-yaml",
            self.locale.message(Message::EditLocalProfileClose),
            false,
            cx,
        )
        .disabled(state.working)
        .on_click(cx.listener(|paw, _, _, cx| {
            if !paw.profile_editor.working {
                paw.profile_editor = State::default();
                cx.notify();
            }
        }));
        Some(
            panel
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(palette.muted))
                        .child(self.locale.message(Message::EditLocalProfileWarning)),
                )
                .child(
                    Textarea::new(&editor.textarea)
                        .h(px(240.))
                        .disabled(state.working)
                        .aria_label(self.locale.message(Message::EditLocalProfile)),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(validate)
                        .child(save)
                        .child(close),
                ),
        )
    }

    fn open_local_profile_editor(
        &mut self,
        directory: PathBuf,
        path: PathBuf,
        cx: &mut Context<Self>,
    ) {
        if self.page != Page::Profiles
            || self.profile_editor.opening
            || self.profile_editor.editor.is_some()
            || !self.preferences.profiles().contains(&path)
            || self
                .preferences
                .subscription_dir()
                .map(|p| p.with_file_name("local-profiles"))
                .as_ref()
                != Some(&directory)
        {
            return;
        }
        self.profile_editor = State {
            opening: true,
            ..Default::default()
        };
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let mut result = Some(
                cx.background_executor()
                    .spawn(async move { Draft::load(&directory, &path) })
                    .await,
            );
            let Ok(handle) = weak.update(cx, |paw, _| paw.subscription_window) else {
                return;
            };
            let _ = handle.update(cx, |_, window, cx| {
                let _ = weak.update(cx, |paw, cx| {
                    paw.profile_editor.opening = false;
                    match result.take().expect("first editor completion") {
                        Ok(draft) => {
                            let textarea = cx.new(|cx| {
                                TextareaState::new(window, cx)
                                    .default_value(draft.original().to_owned())
                            });
                            paw.profile_editor.editor = Some(Editor {
                                draft: Arc::new(draft),
                                textarea,
                            });
                        }
                        Err(_) => {
                            paw.profile_editor.notice = Some(Message::EditLocalProfileOpenFailed)
                        }
                    }
                    cx.notify();
                });
            });
            if result.is_some() {
                let _ = weak.update(cx, |paw, cx| {
                    paw.profile_editor.opening = false;
                    paw.profile_editor.notice = Some(Message::EditLocalProfileOpenFailed);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn check_local_profile_editor(&mut self, save: bool, cx: &mut Context<Self>) {
        if self.page != Page::Profiles || self.profile_editor.working {
            return;
        }
        let Some(editor) = self.profile_editor.editor.as_ref() else {
            return;
        };
        let draft = editor.draft.clone();
        let value = editor.textarea.read(cx).value().to_string();
        self.profile_editor.working = true;
        self.profile_editor.notice = Some(Message::EditLocalProfileSaving);
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    if save {
                        draft.save(&value)
                    } else {
                        Draft::validate(&value)
                    }
                })
                .await;
            let _ = weak.update(cx, |paw, cx| {
                paw.profile_editor.working = false;
                paw.profile_editor.notice = Some(match result {
                    Ok(()) if save => {
                        paw.profile_editor.editor = None;
                        Message::EditLocalProfileSaved
                    }
                    Ok(()) => Message::EditLocalProfileValid,
                    Err(SaveError::Invalid) => Message::EditLocalProfileInvalid,
                    Err(SaveError::Changed) => Message::EditLocalProfileConflict,
                    Err(SaveError::Unavailable) => Message::EditLocalProfileSaveFailed,
                });
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(all(test, feature = "visual-test", target_os = "linux"))]
mod ui_tests {
    extern crate gpui_kit as gpui;

    use super::{Arc, Draft, Editor, Locale, Page, Preferences, TextareaState, open};
    use gpui_kit::{AppContext, TestAppContext, test::TestWindowExt};

    #[gpui_kit::test]
    fn local_import_editor_has_explicit_save_and_cancel_does_not_write(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let files = tempfile::tempdir().unwrap();
        let source = files.path().join("original.yaml");
        std::fs::write(&source, "mode: direct\n").unwrap();
        let directory = files.path().join("copies");
        let staged = meow_paw::profile::local_import::stage_yaml(&source, &directory).unwrap();
        let copied = staged.path().to_owned();
        staged.keep();
        let draft = Draft::load(&directory, &copied).unwrap();
        let (_, ui) = cx.add_window_view(move |window, cx| {
            let paw = open(
                None,
                None,
                (Page::Profiles, Locale::En),
                false,
                (Preferences::discover(false).0, None),
                window,
                cx,
            );
            paw.update(cx, |paw, cx| {
                let textarea = cx.new(|cx| {
                    TextareaState::new(window, cx).default_value(draft.original().to_owned())
                });
                textarea.update(cx, |input, cx| input.set_value("mode: rule\n", window, cx));
                paw.profile_editor.editor = Some(Editor {
                    draft: Arc::new(draft),
                    textarea,
                });
            });
            gpui_kit::base::Root::new(paw, window, cx)
        });
        ui.update(|window, cx| {
            window.activate_window();
            window.render_frame(cx);
            assert!(window.find("local-profile-editor").visible());
            assert!(window.find("save-imported-yaml").visible());
            window.click("close-imported-yaml", cx);
            window.render_frame(cx);
            assert!(window.try_find("local-profile-editor").is_none());
        });
        assert_eq!(std::fs::read_to_string(&copied).unwrap(), "mode: direct\n");
        assert_eq!(std::fs::read_to_string(&source).unwrap(), "mode: direct\n");
    }
}
