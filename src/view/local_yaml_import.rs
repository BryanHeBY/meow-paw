use super::*;
use gpui_kit::component::input::{Textarea, TextareaState};
use meow_paw::profile::local_import::{StagedYaml, stage_yaml};

const MAX_BATCH: usize = 16;

#[derive(Default)]
pub(super) enum State {
    #[default]
    Idle,
    Picking,
    Importing,
    PickerFailed,
    SaveFailed,
    Finished {
        added: usize,
        rejected: usize,
    },
}

impl State {
    fn busy(&self) -> bool {
        matches!(self, Self::Picking | Self::Importing)
    }
}

fn new_profile_file_name(name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty()
        || name.len() > 120
        || name.starts_with('.')
        || name.ends_with('.')
        || name
            .chars()
            .any(|ch| ch.is_control() || r#"<>:"/\|?*"#.contains(ch))
    {
        return None;
    }
    let extension = Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str());
    Some(
        if extension.is_some_and(|extension| {
            ["yaml", "yml"]
                .iter()
                .any(|expected| extension.eq_ignore_ascii_case(expected))
        }) {
            name.to_owned()
        } else {
            format!("{name}.yaml")
        },
    )
}

fn stage_batch(paths: Vec<PathBuf>, directory: &Path) -> (Vec<StagedYaml>, usize) {
    let count = paths.len();
    let staged: Vec<_> = paths
        .into_iter()
        .take(MAX_BATCH)
        .filter_map(|path| stage_yaml(&path, directory).ok())
        .collect();
    let rejected = count - staged.len();
    (staged, rejected)
}

impl Paw {
    pub(super) fn profiles_drop_available(&self) -> bool {
        let available = self.preferences.has_persistent_file();
        available && !self.local_yaml_import.busy() && !self.quit_pending()
    }

    pub(super) fn local_yaml_import_status(&self) -> Option<Div> {
        let palette = self.content_palette();
        let notice = match self.local_yaml_import {
            State::Idle | State::Picking => None,
            State::Importing => Some(self.locale.message(Message::ImportingYamlCopies).into()),
            State::PickerFailed => Some(self.locale.message(Message::LocalYamlPickerFailed).into()),
            State::SaveFailed => Some(self.locale.message(Message::LocalYamlImportFailed).into()),
            State::Finished { added, rejected } => Some(match self.locale {
                Locale::En => format!("Imported: {added}. Not imported: {rejected}."),
                Locale::ZhCn => format!("已导入 {added}。未导入 {rejected}。"),
            }),
        };
        notice.map(|text| div().text_sm().text_color(rgb(palette.muted)).child(text))
    }

    pub(super) fn open_new_local_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.profiles_drop_available() {
            return;
        }
        let locale = self.locale;
        let palette = self.content_palette();
        let owner = cx.entity();
        let name = cx.new(|cx| {
            InputState::new(window, cx).placeholder(locale.message(Message::ProfileNewName))
        });
        let yaml = cx.new(|cx| {
            TextareaState::new(window, cx).default_value("mode: rule\nrules:\n  - MATCH,DIRECT\n")
        });
        let focus = name.focus_handle(cx);
        window.open_dialog(cx, move |dialog, _, cx| {
            let owner = owner.clone();
            let name = name.clone();
            let yaml = yaml.clone();
            dialog::themed(
                dialog,
                locale.message(Message::ProfileNewLocal),
                px(520.),
                palette,
            )
            .on_ok(|_, _, _| false)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        Input::new(&name)
                            .id("new-local-profile-name")
                            .aria_label(locale.message(Message::ProfileNewName)),
                    )
                    .child(
                        Textarea::new(&yaml)
                            .aria_label("YAML")
                            .h(px(160.))
                            .font_family(typography::mono_font(cx)),
                    ),
            )
            .footer(
                semantic_secondary_button(
                    palette,
                    "create-local-profile",
                    locale.message(Message::ProfileCreate),
                )
                .on_click(move |_, window, cx| {
                    let name = name.read(cx).value();
                    let yaml = yaml.read(cx).value().to_string();
                    let Some(name) = new_profile_file_name(&name) else {
                        notice::report(
                            "new-local-profile",
                            locale,
                            Err(Message::ProfileCreateInvalid),
                            window,
                            cx,
                        );
                        return;
                    };
                    if meow_paw::profile::Profile::parse(&yaml).is_err() {
                        notice::report(
                            "new-local-profile",
                            locale,
                            Err(Message::ProfileCreateInvalid),
                            window,
                            cx,
                        );
                        return;
                    }
                    owner.update(cx, |paw, cx| paw.create_local_profile(name, yaml, cx));
                    window.close_dialog(cx);
                }),
            )
        });
        window.on_next_frame(move |window, cx| focus.focus(window, cx));
    }

    fn create_local_profile(&mut self, name: String, source: String, cx: &mut Context<Self>) {
        if !self.profiles_drop_available() {
            return;
        }
        let Some(directory) = self
            .preferences
            .subscription_dir()
            .map(|path| path.with_file_name("local-profiles"))
        else {
            return;
        };
        self.local_yaml_import = State::Importing;
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let staged = cx
                .background_executor()
                .spawn(async move {
                    meow_paw::profile::local_import::stage_named_yaml(
                        std::ffi::OsStr::new(&name),
                        &source,
                        &directory,
                    )
                })
                .await;
            let _ = weak.update(cx, |paw, cx| {
                if paw.quit_pending() {
                    return;
                }
                let saved =
                    staged.and_then(|staged| paw.preferences.register_local_imports(vec![staged]));
                paw.local_yaml_import = if saved.is_ok() {
                    State::Finished {
                        added: 1,
                        rejected: 0,
                    }
                } else {
                    State::SaveFailed
                };
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn choose_yaml_copies(&mut self, cx: &mut Context<Self>) {
        if self.local_yaml_import.busy() || self.quit_pending() {
            return;
        }
        self.local_yaml_import = State::Picking;
        cx.notify();
        let reply = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(self.locale.message(Message::PickYamlCopies).into()),
        });
        cx.spawn(async move |weak, cx| {
            let reply = reply.await;
            let _ = weak.update(cx, |paw, cx| {
                if !matches!(paw.local_yaml_import, State::Picking) {
                    return;
                }
                match reply {
                    Ok(Ok(paths)) => {
                        paw.local_yaml_import = State::Idle;
                        if let Some(paths) = paths {
                            paw.import_yaml_copies(paths, cx);
                        }
                    }
                    _ => paw.local_yaml_import = State::PickerFailed,
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn import_yaml_copies(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        if paths.is_empty() || self.local_yaml_import.busy() || self.quit_pending() {
            return;
        }
        let Some(directory) = self
            .preferences
            .subscription_dir()
            .map(|p| p.with_file_name("local-profiles"))
        else {
            return;
        };
        self.local_yaml_import = State::Importing;
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let (staged, rejected) = cx
                .background_executor()
                .spawn(async move { stage_batch(paths, &directory) })
                .await;
            let _ = weak.update(cx, |paw, cx| {
                if paw.quit_pending() {
                    return;
                }
                let added = staged.len();
                paw.local_yaml_import = match paw.preferences.register_local_imports(staged) {
                    Ok(()) => State::Finished { added, rejected },
                    Err(_) => State::SaveFailed,
                };
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_BATCH, stage_batch};

    #[test]
    fn local_drop_counts_mixed_and_excess_items_without_touching_sources() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("A \u{6d4b}\u{8bd5}.yaml");
        let invalid = root.path().join("unsupported.txt");
        std::fs::write(&source, "mode: rule").unwrap();
        std::fs::write(&invalid, "mode: rule").unwrap();
        let mut paths = vec![invalid; MAX_BATCH + 1];
        paths[0] = source.clone();
        paths[MAX_BATCH] = source.clone();
        let (staged, rejected) = stage_batch(paths, &root.path().join("imports"));
        assert_eq!(staged.len(), 1);
        assert_eq!(rejected, MAX_BATCH);
        assert_eq!(staged[0].path().file_name(), source.file_name());
        assert_eq!(std::fs::read_to_string(source).unwrap(), "mode: rule");
    }
}
