//! Engine status is global; mutating session controls belong to Settings.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    ChooseEngine,
    ChooseProfile,
    Start,
    Retry,
    CancelStart,
    Stop,
}

impl Action {
    fn message(self) -> Message {
        match self {
            Self::ChooseEngine => Message::ChooseEngine,
            Self::ChooseProfile => Message::ChooseProfile,
            Self::Start => Message::StartSession,
            Self::Retry => Message::RetrySession,
            Self::CancelStart => Message::CancelSessionStart,
            Self::Stop => Message::StopSession,
        }
    }
}

fn offered(phase: &str, ready: bool, selected: bool, quitting: bool) -> Option<Action> {
    if quitting {
        return None;
    }
    match phase {
        "Not enabled" | "Stopping" => None,
        "Starting" => Some(Action::CancelStart),
        "Running" => Some(Action::Stop),
        _ if !ready => Some(Action::ChooseEngine),
        _ if !selected => Some(Action::ChooseProfile),
        "Needs attention" => Some(Action::Retry),
        _ => Some(Action::Start),
    }
}

pub(super) fn phase_message(phase: &str) -> Message {
    match phase {
        "Running" => Message::Running,
        "Starting" => Message::OverviewStarting,
        "Stopping" => Message::Stopping,
        "Needs attention" => Message::OverviewNeedsAttention,
        "Not enabled" => Message::Unavailable,
        _ => Message::OverviewStopped,
    }
}

pub(super) fn status_chip(label: impl Into<SharedString>, color: u32, running: bool) -> Div {
    if running {
        // 5.80:1 contrast for the small text; other GREEN uses are not labels.
        chip(label, 0x176a50, 0xe2f6ec)
    } else {
        chip(label, color, BG)
    }
}

impl Paw {
    pub(super) fn session_header_status(&self) -> Div {
        let (phase, color, port) = self.state();
        status_chip(
            format!(
                "{} · {}",
                self.locale.message(Message::MeowEngine),
                self.locale.message(phase_message(phase)),
            ),
            color,
            port.is_some(),
        )
    }

    fn session_action(&self, phase: &str) -> Option<Action> {
        offered(
            phase,
            self.desktop_available() && self.binary.is_some(),
            self.profile.is_some(),
            self.quit_pending(),
        )
    }

    pub(super) fn settings_session_action(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(action) = self.session_action(self.state().0) else {
            return div().into_any_element();
        };
        semantic_secondary_button(
            "settings-session-control",
            self.locale.message(action.message()),
        )
        .on_click(cx.listener(move |this, event, _, cx| {
            if matches!(event, ClickEvent::Keyboard(_)) {
                cx.stop_propagation();
            }
            // A stale Retry/Start must never become a Stop (or vice versa)
            // between paint and click. Re-read the worker rather than
            // treating the render snapshot as command authority.
            let phase = this.fresh_session_phase();
            if this.page != Page::Settings || this.session_action(phase) != Some(action) {
                return;
            }
            match action {
                Action::ChooseEngine => this.navigate_to(Page::Settings),
                Action::ChooseProfile => {
                    this.navigate_to(Page::Profiles);
                    this.load_subscription_metadata(cx);
                }
                Action::Start | Action::Retry => this.start(),
                Action::Stop | Action::CancelStart => this.stop(),
            }
            cx.notify();
        }))
        .into_any_element()
    }

    fn fresh_session_phase(&self) -> &'static str {
        #[cfg(any(target_os = "linux", windows))]
        if let Some(desktop) = &self.desktop {
            return super::session_phase(&desktop.snapshot().engine).0;
        }
        self.state().0
    }
}

#[cfg(test)]
mod tests {
    use super::{Action::*, offered};

    #[test]
    fn contextual_session_actions_do_not_mask_missing_inputs_or_stop_state() {
        for (phase, ready, selected, quit, expected) in [
            ("Stopped", false, true, false, Some(ChooseEngine)),
            ("Stopped", true, false, false, Some(ChooseProfile)),
            ("Stopped", true, true, false, Some(Start)),
            ("Needs attention", true, true, false, Some(Retry)),
            ("Needs attention", true, false, false, Some(ChooseProfile)),
            ("Starting", true, true, false, Some(CancelStart)),
            ("Running", true, true, false, Some(Stop)),
            ("Stopping", true, true, false, None),
            ("Not enabled", false, false, false, None),
            ("Running", true, true, true, None),
        ] {
            assert_eq!(offered(phase, ready, selected, quit), expected);
        }
    }
}
