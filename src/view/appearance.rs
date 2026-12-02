//! Colors shared by the desktop shell and native controls.

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Palette {
    pub(super) canvas: u32,
    pub(super) chrome: u32,
    pub(super) surface: u32,
    pub(super) text: u32,
    pub(super) body: u32,
    pub(super) muted: u32,
    pub(super) line: u32,
    pub(super) divider: u32,
    pub(super) accent: u32,
    pub(super) accent_fill: u32,
    pub(super) selection: u32,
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
    pub(super) switch_off: u32,
    pub(super) switch_thumb: u32,
}

pub(super) const LIGHT: Palette = Palette {
    canvas: 0xeaf8ff,
    chrome: 0xffffff,
    surface: 0xffffff,
    text: 0x102a43,
    body: 0x354f64,
    muted: 0x526b7a,
    line: 0xdce5ee,
    divider: 0xe9eff5,
    accent: 0x006bb8,
    accent_fill: 0xdcedfa,
    selection: 0xc7e3f4,
    on_accent: 0xffffff,
    focus: 0x006bb8,
    down: 0x006bb8,
    up: 0x965500,
    good: 0x14743b,
    good_fill: 0xe4f7ec,
    error: 0xc22731,
    hover: 0xeaf8ff,
    warn: 0x8c4200,
    warn_fill: 0xfff4d6,
    error_fill: 0xffedeb,
    switch_off: 0xcbd6e1,
    switch_thumb: 0xffffff,
};

pub(super) const DARK: Palette = Palette {
    canvas: 0x0b1720,
    chrome: 0x142531,
    surface: 0x192b39,
    text: 0xe8f2fa,
    body: 0xc8d9e5,
    muted: 0x9db6c6,
    line: 0x263646,
    divider: 0x1e2c3a,
    accent: 0x2cb5ff,
    accent_fill: 0x18394c,
    selection: 0x1d5678,
    on_accent: 0x071521,
    focus: 0x56c3ff,
    down: 0x2cb5ff,
    up: 0xffb340,
    good: 0x33c377,
    good_fill: 0x133325,
    error: 0xff6e73,
    hover: 0x1f2e3e,
    warn: 0xffc770,
    warn_fill: 0x362714,
    error_fill: 0x3b181d,
    switch_off: 0x314354,
    switch_thumb: 0xe8f2fa,
};

impl Palette {
    /// The small status text on a tinted selection needs more contrast than on surface.
    pub(super) fn selected_text(self, tone: u32) -> u32 {
        let (accent, good, error, muted) = if self == DARK {
            (0x39d7ff, 0x56dd94, 0xffb4b9, 0xb9cede)
        } else {
            (0x005997, 0x106537, 0xaa1f2d, 0x435f70)
        };
        match tone {
            c if c == self.accent => accent,
            c if c == self.good => good,
            c if c == self.error => error,
            c if c == self.muted => muted,
            c => c,
        }
    }
}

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
                for fg in [p.text, p.body, p.muted, p.accent, p.error, p.down, p.up] {
                    assert!(contrast(fg, bg) >= 4.5, "{fg:#x} on {bg:#x}");
                }
                assert!(contrast(p.focus, bg) >= 3.);
            }
            assert!(contrast(p.body, p.surface) < contrast(p.text, p.surface));
            assert!(contrast(p.body, p.surface) > contrast(p.muted, p.surface));
            assert!(contrast(p.focus, p.accent_fill) >= 3.);
            assert!(contrast(p.accent, p.accent_fill) >= 4.5);
            assert!(contrast(p.on_accent, p.accent) >= 4.5);
            assert!(contrast(p.focus, p.selection) >= 3.);
            for fg in [p.text, p.accent, p.good, p.warn, p.error, p.muted] {
                assert!(
                    contrast(p.selected_text(fg), p.selection) >= 4.5,
                    "{fg:#x} on selection"
                );
            }
            assert!(contrast(p.good, p.good_fill) >= 4.5);
            assert!(contrast(p.warn, p.warn_fill) >= 4.5);
            assert!(contrast(p.error, p.error_fill) >= 4.5);
        }
    }
}
