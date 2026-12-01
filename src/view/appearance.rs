//! Colors shared by the desktop shell and native controls.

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
    pub(super) hover: u32,
    pub(super) warn: u32,
    pub(super) warn_fill: u32,
    pub(super) error_fill: u32,
    pub(super) down: u32,
    pub(super) up: u32,
    pub(super) good: u32,
    pub(super) good_fill: u32,
    pub(super) error: u32,
}

pub(super) const LIGHT: Palette = Palette {
    canvas: 0xeef4f8,
    chrome: 0xf7fafc,
    surface: 0xffffff,
    text: 0x182e42,
    muted: 0x516475,
    line: 0xccdfe9,
    accent: 0x155e91,
    accent_fill: 0xe0f0fc,
    on_accent: 0xffffff,
    focus: 0x155e91,
    down: 0x155e91,
    up: 0x89551d,
    good: 0x14743b,
    good_fill: 0xe2f6ec,
    error: 0xbd2630,
    hover: 0xe6f2fa,
    warn: 0x8a3b06,
    warn_fill: 0xfff4d5,
    error_fill: 0xffece9,
};

pub(super) const DARK: Palette = Palette {
    canvas: 0x101b27,
    chrome: 0x101e29,
    surface: 0x1a2a39,
    text: 0xe7eef6,
    muted: 0xa9bbcb,
    line: 0x344b5d,
    accent: 0x85cbf7,
    accent_fill: 0x15354c,
    on_accent: 0x091620,
    focus: 0x70caff,
    down: 0x85cbf7,
    up: 0xf0ba76,
    good: 0x87d7ac,
    good_fill: 0x143528,
    error: 0xff6b70,
    hover: 0x1d3140,
    warn: 0xffc774,
    warn_fill: 0x362814,
    error_fill: 0x3b181d,
};

#[cfg(test)]
mod tests {
    use super::{DARK, LIGHT};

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
    fn both_palettes_keep_text_and_focus_distinct() {
        for p in [LIGHT, DARK] {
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
            assert!(contrast(p.warn, p.warn_fill) >= 4.5);
            assert!(contrast(p.error, p.error_fill) >= 4.5);
        }
    }
}
