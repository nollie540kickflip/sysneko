//! Pure-Rust 32x32 RGBA tray icon renderers (running cat animation and circular CPU gauge).

use std::f32::consts::{FRAC_PI_2, TAU};

use crate::theme::{ColorPalette, Rgb, ThemeMode};

pub const ICON_SIZE: usize = 32;
pub const CAT_GRID_SIZE: usize = 16;
pub const CAT_FRAME_COUNT: usize = 5;

/// Active system tray icon visual mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayIconStyle {
    Cat,
    Gauge,
}

/// Calculates the animation frame interval in milliseconds from CPU load (`0..=100%`),
/// matching `RunCat365`'s speed curve (`500ms` at idle down to `25ms` at 100% load).
///
/// # Examples
///
/// ```
/// use pcinfo::icon::calculate_animation_interval_ms;
///
/// assert_eq!(calculate_animation_interval_ms(0.0), 500);
/// assert_eq!(calculate_animation_interval_ms(50.0), 50);
/// assert_eq!(calculate_animation_interval_ms(100.0), 25);
/// ```
pub fn calculate_animation_interval_ms(cpu_load_percent: f32) -> u32 {
    let clamped = if cpu_load_percent.is_finite() {
        cpu_load_percent.clamp(0.0, 100.0)
    } else {
        0.0
    };
    let speed = (clamped / 5.0).max(1.0);
    (500.0 / speed).round().clamp(25.0, 500.0) as u32
}

/// Original 5-frame 16x16 running cat silhouette (facing right).
/// Each `u16` row uses bit 15 as `x = 0` (left) and bit 0 as `x = 15` (right).
const CAT_FRAMES: [[u16; CAT_GRID_SIZE]; CAT_FRAME_COUNT] = [
    // Frame 0: Extended stride
    [
        0b0000_0000_0000_0000,
        0b0000_0000_0000_0000,
        0b0000_0000_0001_0010,
        0b0000_0000_0001_1110,
        0b0000_0000_0011_1111,
        0b0110_0000_0011_1110,
        0b0011_1000_0111_1100,
        0b0000_1111_1111_1000,
        0b0000_1111_1111_1000,
        0b0001_1111_1111_1100,
        0b0011_1000_0001_1110,
        0b0110_0000_0000_0111,
        0b1100_0000_0000_0010,
        0b0000_0000_0000_0000,
        0b0000_0000_0000_0000,
        0b0000_0000_0000_0000,
    ],
    // Frame 1: Gathering / landing
    [
        0b0000_0000_0000_0000,
        0b0000_0000_0000_0000,
        0b0000_0000_0000_0000,
        0b0000_0000_0001_0010,
        0b0010_0000_0001_1110,
        0b0011_0000_0011_1111,
        0b0001_1000_0111_1110,
        0b0000_1111_1111_1000,
        0b0000_1111_1111_1000,
        0b0000_1111_1111_1000,
        0b0000_1100_0011_1000,
        0b0001_1000_0001_1000,
        0b0011_0000_0001_1100,
        0b0000_0000_0000_0000,
        0b0000_0000_0000_0000,
        0b0000_0000_0000_0000,
    ],
    // Frame 2: Tucked / arched back
    [
        0b0000_0000_0000_0000,
        0b0000_0000_0000_0000,
        0b0000_0000_0001_0010,
        0b0001_0000_0001_1110,
        0b0001_1000_0011_1111,
        0b0000_1111_1111_1110,
        0b0000_1111_1111_1100,
        0b0000_1111_1111_1000,
        0b0000_0111_1111_0000,
        0b0000_0011_1110_0000,
        0b0000_0011_0110_0000,
        0b0000_0110_0011_0000,
        0b0000_0000_0000_0000,
        0b0000_0000_0000_0000,
        0b0000_0000_0000_0000,
        0b0000_0000_0000_0000,
    ],
    // Frame 3: Push-off / springing forward
    [
        0b0000_0000_0000_0000,
        0b0000_0000_0001_0010,
        0b0000_0000_0001_1110,
        0b0000_0000_0011_1111,
        0b0011_0000_0111_1110,
        0b0001_1000_1111_1100,
        0b0000_1111_1111_1000,
        0b0000_1111_1111_1100,
        0b0000_1111_1100_1110,
        0b0000_1110_0000_0110,
        0b0001_1000_0000_0000,
        0b0011_0000_0000_0000,
        0b0010_0000_0000_0000,
        0b0000_0000_0000_0000,
        0b0000_0000_0000_0000,
        0b0000_0000_0000_0000,
    ],
    // Frame 4: Airborne glide
    [
        0b0000_0000_0000_0000,
        0b0000_0000_0000_0000,
        0b0000_0000_0001_0010,
        0b0000_0000_0001_1110,
        0b0100_0000_0011_1111,
        0b0111_0000_0111_1110,
        0b0001_1111_1111_1000,
        0b0000_1111_1111_1000,
        0b0000_1111_1111_1100,
        0b0001_1100_0001_1110,
        0b0011_0000_0000_1110,
        0b0000_0000_0000_0100,
        0b0000_0000_0000_0000,
        0b0000_0000_0000_0000,
        0b0000_0000_0000_0000,
        0b0000_0000_0000_0000,
    ],
];

/// Returns the 16x16 bitmap grid for `frame_index` (wrapping modulo [`CAT_FRAME_COUNT`]).
pub fn cat_frame_grid(frame_index: usize) -> &'static [u16; CAT_GRID_SIZE] {
    &CAT_FRAMES[frame_index % CAT_FRAME_COUNT]
}

/// Renders one running cat frame as a 32x32 RGBA image (2x upscaled from 16x16 grid),
/// colored automatically for the Windows taskbar theme.
pub fn render_cat_frame_rgba(frame_index: usize, taskbar_theme: ThemeMode) -> Vec<u8> {
    let fg = match taskbar_theme {
        ThemeMode::Dark => Rgb::new(245, 245, 250),
        ThemeMode::Light => Rgb::new(28, 28, 32),
    };

    let mut pixels = vec![0u8; ICON_SIZE * ICON_SIZE * 4];
    let grid = cat_frame_grid(frame_index);

    for (gy, &row_bits) in grid.iter().enumerate() {
        for gx in 0..CAT_GRID_SIZE {
            if (row_bits & (1u16 << (15 - gx))) != 0 {
                let bx = gx * 2;
                let by = gy * 2;
                set_pixel(&mut pixels, bx, by, fg, 255);
                set_pixel(&mut pixels, bx + 1, by, fg, 255);
                set_pixel(&mut pixels, bx, by + 1, fg, 255);
                set_pixel(&mut pixels, bx + 1, by + 1, fg, 255);
            }
        }
    }

    pixels
}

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

            let outer_alpha = (outer_r + 0.6 - dist).clamp(0.0, 1.0);
            let inner_alpha = (dist - (inner_r - 0.6)).clamp(0.0, 1.0);
            let ring_alpha = outer_alpha.min(inner_alpha);

            if ring_alpha > 0.0 {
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

    let display_val = (clamped.round() as u32).min(99);
    let tens = (display_val / 10) as u8;
    let ones = (display_val % 10) as u8;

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

    mod gauge_icon {
        use super::*;

        #[test]
        fn produces_32x32_rgba_buffer_with_visible_pixels() {
            let buffer = render_tray_icon_rgba(50.0, ThemeMode::Dark);
            assert_eq!(buffer.len(), ICON_SIZE * ICON_SIZE * 4);
            let visible = buffer.as_chunks::<4>().0.iter().filter(|px| px[3] > 0).count();
            assert!(visible > 100);
        }

        #[test]
        fn changes_appearance_for_different_loads_and_themes() {
            let idle = render_tray_icon_rgba(0.0, ThemeMode::Dark);
            let medium_dark = render_tray_icon_rgba(50.0, ThemeMode::Dark);
            let critical_dark = render_tray_icon_rgba(95.0, ThemeMode::Dark);
            let medium_light = render_tray_icon_rgba(50.0, ThemeMode::Light);

            assert_ne!(idle, medium_dark);
            assert_ne!(medium_dark, critical_dark);
            assert_ne!(medium_dark, medium_light);
        }
    }

    mod cat_frames {
        use super::*;

        #[test]
        fn renders_distinct_non_empty_frames() {
            let frames: Vec<Vec<u8>> = (0..CAT_FRAME_COUNT)
                .map(|i| render_cat_frame_rgba(i, ThemeMode::Dark))
                .collect();

            for (i, frame) in frames.iter().enumerate() {
                assert_eq!(frame.len(), ICON_SIZE * ICON_SIZE * 4);
                let opaque = frame.as_chunks::<4>().0.iter().filter(|px| px[3] == 255).count();
                assert!(opaque >= 120, "frame {i} should have visible cat silhouette");
                assert_ne!(frame, &frames[(i + 1) % CAT_FRAME_COUNT]);
            }
        }

        #[test]
        fn recolors_for_light_and_dark_taskbar() {
            let dark = render_cat_frame_rgba(0, ThemeMode::Dark);
            let light = render_cat_frame_rgba(0, ThemeMode::Light);
            assert_ne!(dark, light);
        }
    }

    mod animation_interval {
        use super::*;

        #[test]
        fn returns_500ms_at_idle_and_low_load() {
            assert_eq!(calculate_animation_interval_ms(0.0), 500);
            assert_eq!(calculate_animation_interval_ms(5.0), 500);
        }

        #[test]
        fn scales_inversely_with_cpu_load() {
            assert_eq!(calculate_animation_interval_ms(25.0), 100);
            assert_eq!(calculate_animation_interval_ms(50.0), 50);
            assert_eq!(calculate_animation_interval_ms(100.0), 25);
        }

        #[test]
        fn clamps_out_of_range_and_nan_inputs() {
            assert_eq!(calculate_animation_interval_ms(-10.0), 500);
            assert_eq!(calculate_animation_interval_ms(150.0), 25);
            assert_eq!(calculate_animation_interval_ms(f32::NAN), 500);
        }
    }
}
