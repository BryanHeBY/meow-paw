//! Semantic colors for the opt-in dark preview. Keep these roles independent of
//! platform chrome and never apply dark text inheritance to unmigrated panels.
use super::{BG, BLUE, CHROME, FAINT, INK, LINE, SOFT_BLUE, STREAM_DOWN, STREAM_UP, SURFACE};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Palette {
    pub(super) canvas: u32,
    pub(super) chrome: u32,
    pub(super) surface: u32,
    pub(super) text: u32,
    pub(super) muted: u32,
    pub(super) line: u32,
    pub(super) accent: u32,
    pub(super) accent_fill: u32,
    pub(super) on_accent: u32,
    pub(super) focus: u32,
    pub(super) down: u32,
    pub(super) up: u32,
    pub(super) good: u32,
    pub(super) good_fill: u32,
    pub(super) error: u32,
}

pub(super) const LIGHT: Palette = Palette {
    canvas: BG,
    chrome: CHROME,
    surface: SURFACE,
    text: INK,
    muted: FAINT,
    line: LINE,
    accent: BLUE,
    accent_fill: SOFT_BLUE,
    on_accent: SURFACE,
    focus: BLUE,
    down: STREAM_DOWN,
    up: STREAM_UP,
    good: 0x176a50,
    good_fill: 0xe2f6ec,
    error: 0xb42318,
};

pub(super) const DARK: Palette = Palette {
    canvas: 0x111827,
    chrome: 0x151f31,
    surface: 0x1b263b,
    text: 0xf0f5ff,
    muted: 0xafbed3,
    line: 0x465773,
    accent: 0x8cc5ff,
    accent_fill: 0x233e63,
    on_accent: 0x101e32,
    focus: 0xa0cbff,
    down: 0x8cc5ff,
    up: 0xffc05d,
    good: 0x8be9b7,
    good_fill: 0x1a4237,
    error: 0xffadac,
};

#[cfg(test)]
mod tests {
    use super::DARK;

    fn luminance(rgb: u32) -> f64 {
        let linear = |shift| {
            let channel = f64::from((rgb >> shift) & 255_u32) / 255.;
            if channel < 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(16) + 0.7152 * linear(8) + 0.0722 * linear(0)
    }

    fn contrast(fg: u32, bg: u32) -> f64 {
        let (a, b) = (luminance(fg), luminance(bg));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn dark_preview_text_and_focus_keep_their_contrast() {
        let p = DARK;
        for bg in [p.canvas, p.chrome, p.surface] {
            for fg in [p.text, p.muted, p.accent, p.error, p.down, p.up] {
                assert!(contrast(fg, bg) >= 4.5, "{fg:#x} on {bg:#x}");
            }
            assert!(contrast(p.focus, bg) >= 3.);
        }
        assert!(contrast(p.focus, p.accent_fill) >= 3.);
        assert!(contrast(p.accent, p.accent_fill) >= 4.5);
        assert!(contrast(p.on_accent, p.accent) >= 4.5);
        assert!(contrast(p.good, p.good_fill) >= 4.5);
    }
}
