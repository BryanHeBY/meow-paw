//! Colors shared by the desktop shell and native controls.

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Palette {
    pub(super) canvas: u32,
    pub(super) chrome: u32,
    pub(super) surface: u32,
    pub(super) text: u32,
    pub(super) muted: u32,
    pub(super) line: u32,
    pub(super) divider: u32,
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
    pub(super) switch_off: u32,
    pub(super) switch_thumb: u32,
}

pub(super) const LIGHT: Palette = Palette {
    canvas: 0xf1f5f9,
    chrome: 0xffffff,
    surface: 0xffffff,
    text: 0x16293b,
    muted: 0x526577,
    line: 0xdce5ee,
    divider: 0xe9eff5,
    accent: 0x006bb8,
    accent_fill: 0xe8f4fd,
    on_accent: 0xffffff,
    focus: 0x006bb8,
    down: 0x006bb8,
    up: 0x945200,
    good: 0x13733a,
    good_fill: 0xe4f7ec,
    error: 0xc22731,
    hover: 0xf1f5f9,
    warn: 0x8c4200,
    warn_fill: 0xfff4d6,
    error_fill: 0xffedeb,
    switch_off: 0xcbd6e1,
    switch_thumb: 0xffffff,
};

pub(super) const DARK: Palette = Palette {
    canvas: 0x0e151e,
    chrome: 0x131c26,
    surface: 0x182330,
    text: 0xe8eff6,
    muted: 0x93a8bc,
    line: 0x263646,
    divider: 0x1e2c3a,
    accent: 0x42b4ff,
    accent_fill: 0x153044,
    on_accent: 0x071521,
    focus: 0x5cc2ff,
    down: 0x42b4ff,
    up: 0xf2b968,
    good: 0x4cd48c,
    good_fill: 0x133325,
    error: 0xff6e73,
    hover: 0x1f2e3e,
    warn: 0xffc770,
    warn_fill: 0x362714,
    error_fill: 0x3b181d,
    switch_off: 0x314354,
    switch_thumb: 0xe8eff6,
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
