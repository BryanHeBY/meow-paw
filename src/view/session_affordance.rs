//! Read-only engine presentation shared by the page header and Settings.
use super::*;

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
}
