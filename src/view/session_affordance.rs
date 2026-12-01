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

pub(super) fn status_chip(
    palette: Palette,
    label: impl Into<SharedString>,
    color: u32,
    running: bool,
) -> Div {
    if running {
        // 5.80:1 contrast for the small text; other GREEN uses are not labels.
        chip(label, palette.good, palette.good_fill)
    } else {
        chip(label, color, palette.canvas)
    }
}

pub(super) fn phase_color(palette: Palette, phase: &str, fallback: u32) -> u32 {
    if palette == LIGHT {
        fallback
    } else {
        match phase {
            "Needs attention" => palette.error,
            "Starting" | "Stopping" => palette.accent,
            _ => palette.muted,
        }
    }
}

impl Paw {
    pub(super) fn session_header_status(&self) -> Div {
        let (phase, color, port) = self.state();
        let palette = self.chrome_palette();
        let color = phase_color(palette, phase, color);
        status_chip(
            palette,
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
