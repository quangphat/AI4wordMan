//! Menu bar icon drawn at runtime: a ring with a dot (template image).

use crate::constants::tray::{TRAY_DOT_RADIUS, TRAY_ICON_SIZE, TRAY_RING_INNER, TRAY_RING_OUTER};

/// RGBA pixels (black + alpha), so macOS can tint it for light/dark menu bars.
pub fn tray_icon_rgba() -> Vec<u8> {
    let size = TRAY_ICON_SIZE as f32;
    let center = (size - 1.0) / 2.0;
    let mut pixels = Vec::with_capacity((TRAY_ICON_SIZE * TRAY_ICON_SIZE * 4) as usize);
    for y in 0..TRAY_ICON_SIZE {
        for x in 0..TRAY_ICON_SIZE {
            let distance = ((x as f32 - center).powi(2) + (y as f32 - center).powi(2)).sqrt();
            let on_ring = (TRAY_RING_INNER..=TRAY_RING_OUTER).contains(&distance);
            let on_dot = distance <= TRAY_DOT_RADIUS;
            let alpha = if on_ring || on_dot { 255 } else { 0 };
            pixels.extend_from_slice(&[0, 0, 0, alpha]);
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_has_expected_size_and_some_ink() {
        let pixels = tray_icon_rgba();
        assert_eq!(pixels.len(), (TRAY_ICON_SIZE * TRAY_ICON_SIZE * 4) as usize);
        assert!(pixels.chunks(4).any(|pixel| pixel[3] == 255));
        assert!(pixels.chunks(4).any(|pixel| pixel[3] == 0));
    }
}
