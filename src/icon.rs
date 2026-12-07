use std::f32::consts::{FRAC_PI_2, TAU};

use crate::theme::{ColorPalette, Rgb, ThemeMode};

pub const ICON_SIZE: usize = 32;

/// Renders a 32x32 RGBA dynamic tray icon displaying a circular load gauge and center percentage.
pub fn render_tray_icon_rgba(load_percent: f32, taskbar_theme: ThemeMode) -> Vec<u8> {
    let clamped = load_percent.clamp(0.0, 100.0);
    let palette = ColorPalette::for_mode(taskbar_theme);
    let active_color = palette.load_color(clamped);

    let track_color = match taskbar_theme {
        ThemeMode::Dark => Rgb::new(90, 90, 100),
        ThemeMode::Light => Rgb::new(190, 190, 200),
    };
    let text_color = match taskbar_theme {
        ThemeMode::Dark => Rgb::new(245, 245, 250),
        ThemeMode::Light => Rgb::new(25, 25, 30),
    };

    let mut pixels = vec![0u8; ICON_SIZE * ICON_SIZE * 4];

    let center = (ICON_SIZE as f32 - 1.0) * 0.5;
    let outer_r = 15.0_f32;
    let inner_r = 11.2_f32;
    let sweep = (clamped / 100.0) * TAU;

    for y in 0..ICON_SIZE {
        for x in 0..ICON_SIZE {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt();

            // Soft anti-aliased ring edge
            let outer_alpha = (outer_r + 0.6 - dist).clamp(0.0, 1.0);
            let inner_alpha = (dist - (inner_r - 0.6)).clamp(0.0, 1.0);
            let ring_alpha = outer_alpha.min(inner_alpha);

            if ring_alpha > 0.0 {
                // Angle starting from 12 o'clock (top), going clockwise
                let mut angle = dy.atan2(dx) + FRAC_PI_2;
                if angle < 0.0 {
                    angle += TAU;
                }
                let is_active = clamped > 0.5 && angle <= sweep;
                let (rgb, base_a) = if is_active {
                    (active_color, 255.0)
                } else {
                    (track_color, 170.0)
                };
                set_pixel(
                    &mut pixels,
                    x,
                    y,
                    rgb,
                    (ring_alpha * base_a).round() as u8,
                );
            }
        }
    }

    // Draw crisp 2-digit integer percentage in the center (clamped to 99 for 2-digit readability)
    let display_val = (clamped.round() as u32).min(99);
    let tens = (display_val / 10) as u8;
    let ones = (display_val % 10) as u8;

    // Each glyph is 4x7 pixels (scaled 1x with 1px gap): two digits = 9px wide, centered in 32px
    if display_val >= 10 {
        draw_digit(&mut pixels, tens, 11, 12, text_color);
        draw_digit(&mut pixels, ones, 17, 12, text_color);
    } else {
        draw_digit(&mut pixels, ones, 14, 12, text_color);
    }

    pixels
}

fn set_pixel(buf: &mut [u8], x: usize, y: usize, rgb: Rgb, alpha: u8) {
    if x >= ICON_SIZE || y >= ICON_SIZE {
        return;
    }
    let idx = (y * ICON_SIZE + x) * 4;
    buf[idx] = rgb.r;
    buf[idx + 1] = rgb.g;
    buf[idx + 2] = rgb.b;
    buf[idx + 3] = alpha;
}

/// 4x7 pixel bitmap font for digits 0-9.
const DIGITS_4X7: [[u8; 7]; 10] = [
    [0b0110, 0b1001, 0b1001, 0b1001, 0b1001, 0b1001, 0b0110], // 0
    [0b0010, 0b0110, 0b0010, 0b0010, 0b0010, 0b0010, 0b0111], // 1
    [0b0110, 0b1001, 0b0001, 0b0010, 0b0100, 0b1000, 0b1111], // 2
    [0b1110, 0b0001, 0b0001, 0b0110, 0b0001, 0b0001, 0b1110], // 3
    [0b0010, 0b0110, 0b1010, 0b1010, 0b1111, 0b0010, 0b0010], // 4
    [0b1111, 0b1000, 0b1110, 0b0001, 0b0001, 0b1001, 0b0110], // 5
    [0b0110, 0b1000, 0b1110, 0b1001, 0b1001, 0b1001, 0b0110], // 6
    [0b1111, 0b0001, 0b0010, 0b0010, 0b0100, 0b0100, 0b0100], // 7
    [0b0110, 0b1001, 0b1001, 0b0110, 0b1001, 0b1001, 0b0110], // 8
    [0b0110, 0b1001, 0b1001, 0b0111, 0b0001, 0b0001, 0b0110], // 9
];

fn draw_digit(buf: &mut [u8], digit: u8, ox: usize, oy: usize, color: Rgb) {
    let glyph = DIGITS_4X7[(digit as usize).min(9)];
    for (row, &bits) in glyph.iter().enumerate() {
        for col in 0..4 {
            if (bits & (1 << (3 - col))) != 0 {
                set_pixel(buf, ox + col, oy + row, color, 255);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_render_tray_icon_dimensions_and_differences() {
        let icon_0_dark = render_tray_icon_rgba(0.0, ThemeMode::Dark);
        let icon_50_dark = render_tray_icon_rgba(50.0, ThemeMode::Dark);
        let icon_95_dark = render_tray_icon_rgba(95.0, ThemeMode::Dark);
        let icon_50_light = render_tray_icon_rgba(50.0, ThemeMode::Light);

        assert_eq!(icon_0_dark.len(), ICON_SIZE * ICON_SIZE * 4);
        assert_ne!(icon_0_dark, icon_50_dark);
        assert_ne!(icon_50_dark, icon_95_dark);
        assert_ne!(icon_50_dark, icon_50_light);

        // Must contain visible pixels (non-zero alpha)
        let opaque_count = icon_50_dark
            .chunks_exact(4)
            .filter(|px| px[3] > 0)
            .count();
        assert!(opaque_count > 100);
    }
}
