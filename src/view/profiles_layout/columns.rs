const MIN_CARD: f32 = 280.;
const WIDE_CARD: f32 = 480.;
pub(super) const GAP: f32 = 8.;

pub(super) fn for_content_width(available: f32) -> usize {
    // Keep four columns through the middle widths, then add more rather
    // than letting the cards grow without bound.
    let track = ((available - 3. * GAP) / 4.).clamp(MIN_CARD, WIDE_CARD);
    ((available + GAP) / (track + GAP)).floor().max(1.) as usize
}

#[cfg(test)]
mod tests {
    use super::for_content_width;

    #[test]
    fn responsive_grid_keeps_enough_room_for_profile_details() {
        for (width, expected) in [
            (0., 1),
            (567., 1),
            (568., 2),
            (855., 2),
            (856., 3),
            (1143., 3),
            (1144., 4),
            (1944., 4),
            (2431., 4),
            (2432., 5),
        ] {
            assert_eq!(for_content_width(width), expected, "width={width}");
        }
    }
}
