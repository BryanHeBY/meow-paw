use super::*;
use meow_paw::engine::controller::RoutingMode;

impl Paw {
    pub(super) fn runtime_settings_toggle(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let palette = self.content_palette();
        let shown = self.show_runtime_settings;
        let receipt = self.snapshot.runtime_summary()?;
        let label = self.locale.message(if shown == Some(receipt.epoch) {
            Message::HideRuntimeSettings
        } else {
            Message::ShowRuntimeSettings
        });
        Some(
            semantic_secondary_button(palette, "toggle-runtime-settings", label).on_click(
                cx.listener(move |paw, event, _, cx| {
                    if matches!(event, ClickEvent::Keyboard(_)) {
                        cx.stop_propagation();
                    }
                    if paw.page == Page::Profiles
                        && paw
                            .snapshot
                            .runtime_summary()
                            .is_some_and(|current| current.epoch == receipt.epoch)
                    {
                        paw.show_runtime_settings = (paw.show_runtime_settings
                            != Some(receipt.epoch))
                        .then_some(receipt.epoch);
                        cx.notify();
                    }
                }),
            ),
        )
    }

    pub(super) fn runtime_settings_panel(&self) -> Option<impl IntoElement> {
        let palette = self.content_palette();
        let receipt = self.snapshot.runtime_summary()?;
        if self.show_runtime_settings != Some(receipt.epoch) {
            return None;
        }
        let mode = self.locale.message(match receipt.mode {
            Some(RoutingMode::Rule) => Message::ModeRule,
            Some(RoutingMode::Global) => Message::ModeGlobal,
            Some(RoutingMode::Direct) => Message::ModeDirect,
            _ => Message::Unavailable,
        });
        let row = |label, value: String| {
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .text_sm()
                .child(self.locale.message(label))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(value))
        };
        // The mixed listener bind and TUN policy are enforced by Profile::managed.
        Some(
            themed_card(palette)
                .id("runtime-settings-preview")
                .test_support()
                .flex()
                .flex_col()
                .gap_2()
                .child(section_label(
                    palette,
                    self.locale.message(Message::RuntimeSettings),
                ))
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(palette.muted))
                        .child(self.locale.message(Message::RuntimeSettingsPrivate)),
                )
                .child(row(
                    Message::LocalListener,
                    format!("127.0.0.1:{}", receipt.mixed_port),
                ))
                .child(row(Message::RuntimeRoutingMode, mode.to_owned()))
                .child(row(
                    Message::TunMode,
                    self.locale.message(Message::RuntimeTunDisabled).to_owned(),
                )),
        )
    }
}
