//! Pure-Rust 8-bit colorful pixel-art running cat and circular CPU gauge icon renderers.

use std::f32::consts::{FRAC_PI_2, TAU};

use crate::theme::{ColorPalette, Rgb, ThemeMode};

pub const ICON_SIZE: usize = 32;
pub const CAT_GRID_SIZE: usize = 16;
pub const CAT_FRAME_COUNT: usize = 6;

/// Active system tray icon visual mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayIconStyle {
    Cat,
    Gauge,
}

/// Visual intensity tier driven by CPU load percentage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadTier {
    /// Normal load (`< 70%`): cyan collar.
    Normal,
    /// Elevated load (`70%..90%`): orange collar + 8-bit speed dashes & star pixels.
    High,
    /// Critical load (`>= 90%`): red collar + extra colorful 8-bit star & speed pixels.
    Critical,
}

impl LoadTier {
    /// Maps a CPU load percentage (`0.0..=100.0`) to a [`LoadTier`].
    ///
    /// # Examples
    ///
    /// ```
    /// use sysneko::icon::LoadTier;
    ///
    /// assert_eq!(LoadTier::from_percent(30.0), LoadTier::Normal);
    /// assert_eq!(LoadTier::from_percent(75.0), LoadTier::High);
    /// assert_eq!(LoadTier::from_percent(95.0), LoadTier::Critical);
    /// ```
    pub fn from_percent(cpu_load_percent: f32) -> Self {
        if !cpu_load_percent.is_finite() || cpu_load_percent < 70.0 {
            Self::Normal
        } else if cpu_load_percent < 90.0 {
            Self::High
        } else {
            Self::Critical
        }
    }
}

/// Calculates the animation frame interval in milliseconds from CPU load (`0..=100%`)
/// for the 6-frame 8-bit running cat (`420ms` at idle down to `25ms` at 100% load).
///
/// # Examples
///
/// ```
/// use sysneko::icon::calculate_animation_interval_ms;
///
/// assert_eq!(calculate_animation_interval_ms(0.0), 420);
/// assert_eq!(calculate_animation_interval_ms(50.0), 42);
/// assert_eq!(calculate_animation_interval_ms(100.0), 25);
/// ```
pub fn calculate_animation_interval_ms(cpu_load_percent: f32) -> u32 {
    let clamped = if cpu_load_percent.is_finite() {
        cpu_load_percent.clamp(0.0, 100.0)
    } else {
        0.0
    };
    let speed = (clamped / 5.0).max(1.0);
    (420.0 / speed).round().clamp(25.0, 420.0) as u32
}

/// 6-frame 16x16 8-bit colorful orange tabby cat running cycle (facing right).
///
/// Palette legend:
/// - `.` transparent
/// - `O` dark outline (`#23192D`)
/// - `B` bright orange fur (`#FF9933`)
/// - `S` dark orange tabby stripe (`#D46218`)
/// - `W` creamy white belly / muzzle / paws (`#FFF5E4`)
/// - `P` pink inner ear / nose (`#FF7AA8`)
/// - `E` eye (`#181420`)
/// - `C` collar (colored dynamically by [`LoadTier`])
/// - `G` golden bell (`#FFD83D`)
const CAT_SPRITES: [[&str; CAT_GRID_SIZE]; CAT_FRAME_COUNT] = [
    // Frame 0: Full extended stride
    [
        "................",
        ".........OO..OO.",
        ".........OPOOPO.",
        "........OBBBBBBO",
        ".OO.....OBBSBEOO",
        "OSBO....OBBBWWPO",
        ".OBBOOOOOCBCCGGO",
        "..OOBSBBSBBBBBO.",
        "...OBBBBBBBBBBO.",
        "..OBSWWWWWWBBBO.",
        ".OBBOOOOOOOBBBO.",
        "OWWOO......OOBWO",
        "OOO.........OOWO",
        ".............OO.",
        "................",
        "................",
    ],
    // Frame 1: Front paws touching down
    [
        "................",
        "................",
        ".........OO..OO.",
        "..OO.....OPOOPO.",
        ".OBO....OBBBBBBO",
        ".OSBO...OBBSBEOO",
        "..OBBOOOOBBBWWPO",
        "...OBSBBSBCCGGO.",
        "...OBBBBBBBBBBO.",
        "...OBWWWWWWBBBO.",
        "...OBBOOOOBBBBO.",
        "..OBWO....OOBWO.",
        "..OWO......OWWO.",
        "..OO........OO..",
        "................",
        "................",
    ],
    // Frame 2: Gathering / arched back
    [
        "................",
        ".........OO..OO.",
        "...OO....OPOOPO.",
        "..OSBO..OBBBBBBO",
        "..OBBO..OBBSBEOO",
        "...OOBOOOBBBWWPO",
        "...OBSBBSBCCGGO.",
        "...OBBBBBBBBBBO.",
        "...OBBBBBBBBBBO.",
        "....OBWWWWWBBO..",
        ".....OBBOOBBO...",
        ".....OWO.OWO....",
        "....OWO...OWO...",
        "....OO.....OO...",
        "................",
        "................",
    ],
    // Frame 3: Push-off / springing upward
    [
        ".........OO..OO.",
        ".........OPOOPO.",
        "........OBBBBBBO",
        "..OO....OBBSBEOO",
        ".OSBO...OBBBWWPO",
        "..OBBOOOOCBCCGGO",
        "...OBSBBSBBBBBO.",
        "...OBBBBBBBBBO..",
        "...OBWWWWWWBBO..",
        "..OBBOOOOOOBBWO.",
        ".OBWO.......OOWO",
        ".OWO.........OO.",
        ".OO.............",
        "................",
        "................",
        "................",
    ],
    // Frame 4: Airborne leap
    [
        "................",
        ".........OO..OO.",
        ".........OPOOPO.",
        "........OBBBBBBO",
        "OO......OBBSBEOO",
        "OSBO....OBBBWWPO",
        ".OOBOOOOOCBCCGGO",
        "..OBSBBSBBBBBBO.",
        "...OBBBBBBBBBBO.",
        "..OBSWWWWWWBBBO.",
        ".OBBOOOOOOOOBBWO",
        "OWOO........OOWO",
        "OO...........OO.",
        "................",
        "................",
        "................",
    ],
    // Frame 5: Preparing to land
    [
        "................",
        "................",
        ".........OO..OO.",
        ".OO......OPOOPO.",
        "OSBO....OBBBBBBO",
        ".OBBO...OBBSBEOO",
        "..OOBOOOOBBBWWPO",
        "...OBSBBSBCCGGO.",
        "...OBBBBBBBBBBO.",
        "...OBWWWWWWBBBO.",
        "..OBBOOOOOBBBBO.",
        ".OWWO.....OOBWO.",
        ".OOO.......OOWO.",
        "............OO..",
        "................",
        "................",
    ],
];

const OUTLINE: Rgb = Rgb::new(35, 25, 45);
const FUR_MAIN: Rgb = Rgb::new(255, 153, 51);
const FUR_STRIPE: Rgb = Rgb::new(212, 98, 24);
const FUR_WHITE: Rgb = Rgb::new(255, 245, 228);
const PINK_ACCENT: Rgb = Rgb::new(255, 122, 168);
const EYE_DARK: Rgb = Rgb::new(24, 20, 32);
const BELL_GOLD: Rgb = Rgb::new(255, 216, 61);

const STAR_YELLOW: Rgb = Rgb::new(255, 232, 72);
const STAR_CYAN: Rgb = Rgb::new(72, 216, 255);
const STAR_PINK: Rgb = Rgb::new(255, 112, 184);
const STAR_RED: Rgb = Rgb::new(255, 82, 82);

/// Returns the 16x16 palette-resolved pixel grid for one 8-bit running cat frame.
pub fn render_cat_frame_pixels(
    frame_index: usize,
    tier: LoadTier,
) -> [Option<Rgb>; CAT_GRID_SIZE * CAT_GRID_SIZE] {
    let collar = match tier {
        LoadTier::Normal => Rgb::new(56, 189, 248),
        LoadTier::High => Rgb::new(255, 152, 0),
        LoadTier::Critical => Rgb::new(239, 68, 68),
    };

    let frame = frame_index % CAT_FRAME_COUNT;
    let sprite = &CAT_SPRITES[frame];
    let mut grid = [None; CAT_GRID_SIZE * CAT_GRID_SIZE];

    for (y, row) in sprite.iter().enumerate() {
        for (x, ch) in row.bytes().take(CAT_GRID_SIZE).enumerate() {
            grid[y * CAT_GRID_SIZE + x] = match ch {
                b'O' => Some(OUTLINE),
                b'B' => Some(FUR_MAIN),
                b'S' => Some(FUR_STRIPE),
                b'W' => Some(FUR_WHITE),
                b'P' => Some(PINK_ACCENT),
                b'E' => Some(EYE_DARK),
                b'C' => Some(collar),
                b'G' => Some(BELL_GOLD),
                _ => None,
            };
        }
    }

    // High / Critical load: overlay 8-bit pixel stars and speed dashes on transparent background
    if tier != LoadTier::Normal {
        let mut put_if_empty = |x: usize, y: usize, color: Rgb| {
            if x < CAT_GRID_SIZE && y < CAT_GRID_SIZE {
                let slot = &mut grid[y * CAT_GRID_SIZE + x];
                if slot.is_none() {
                    *slot = Some(color);
                }
            }
        };

        // Animated 8-bit speed dashes behind the cat
        let dash_x = 4usize.saturating_sub(frame % 4);
        let dash_color = if tier == LoadTier::Critical {
            STAR_RED
        } else {
            STAR_CYAN
        };
        put_if_empty(dash_x, 2, dash_color);
        put_if_empty(dash_x + 1, 2, dash_color);
        put_if_empty((dash_x + 2) % 6, 8, STAR_YELLOW);
        put_if_empty((dash_x + 3) % 6, 8, STAR_YELLOW);

        // Twinkling 8-bit pixel stars
        let star_y = if frame.is_multiple_of(2) { 1 } else { 0 };
        put_if_empty((6 - (frame % 5)).min(6), star_y, STAR_YELLOW);
        put_if_empty((frame * 2) % 7, 13, STAR_CYAN);

        if tier == LoadTier::Critical {
            // Extra colorful 8-bit sparkles & ground speed trail at 90%+ load
            put_if_empty((frame + 1) % 6, 10, STAR_PINK);
            put_if_empty((5 - (frame % 4)).min(6), 14, STAR_YELLOW);
            put_if_empty(14, if frame.is_multiple_of(2) { 0 } else { 1 }, STAR_RED);
            put_if_empty((frame * 3) % 5, 14, STAR_PINK);
        }
    }

    grid
}

/// Renders one 8-bit colorful tabby cat frame as a crisp 32x32 RGBA image (2x nearest-neighbor).
pub fn render_cat_frame_rgba(frame_index: usize, tier: LoadTier) -> Vec<u8> {
    let grid = render_cat_frame_pixels(frame_index, tier);
    let mut pixels = vec![0u8; ICON_SIZE * ICON_SIZE * 4];

    for gy in 0..CAT_GRID_SIZE {
        for gx in 0..CAT_GRID_SIZE {
            if let Some(color) = grid[gy * CAT_GRID_SIZE + gx] {
                let bx = gx * 2;
                let by = gy * 2;
                set_pixel(&mut pixels, bx, by, color, 255);
                set_pixel(&mut pixels, bx + 1, by, color, 255);
                set_pixel(&mut pixels, bx, by + 1, color, 255);
                set_pixel(&mut pixels, bx + 1, by + 1, color, 255);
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

    mod load_tier {
        use super::*;

        #[test]
        fn classifies_normal_high_and_critical_thresholds() {
            assert_eq!(LoadTier::from_percent(0.0), LoadTier::Normal);
            assert_eq!(LoadTier::from_percent(69.9), LoadTier::Normal);
            assert_eq!(LoadTier::from_percent(70.0), LoadTier::High);
            assert_eq!(LoadTier::from_percent(89.9), LoadTier::High);
            assert_eq!(LoadTier::from_percent(90.0), LoadTier::Critical);
            assert_eq!(LoadTier::from_percent(f32::NAN), LoadTier::Normal);
        }
    }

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
        fn every_sprite_row_is_exactly_16_pixels_wide() {
            for (frame_idx, sprite) in CAT_SPRITES.iter().enumerate() {
                for (row_idx, row) in sprite.iter().enumerate() {
                    assert_eq!(
                        row.len(),
                        CAT_GRID_SIZE,
                        "frame {frame_idx} row {row_idx} width mismatch"
                    );
                }
            }
        }

        #[test]
        fn renders_6_distinct_colorful_8bit_frames() {
            let frames: Vec<Vec<u8>> = (0..CAT_FRAME_COUNT)
                .map(|i| render_cat_frame_rgba(i, LoadTier::Normal))
                .collect();

            for (i, frame) in frames.iter().enumerate() {
                assert_eq!(frame.len(), ICON_SIZE * ICON_SIZE * 4);
                let mut distinct_colors = Vec::new();
                for px in frame.as_chunks::<4>().0 {
                    if px[3] == 255 {
                        let rgb = (px[0], px[1], px[2]);
                        if !distinct_colors.contains(&rgb) {
                            distinct_colors.push(rgb);
                        }
                    }
                }
                assert!(
                    distinct_colors.len() >= 6,
                    "frame {i} should use a colorful multi-color palette"
                );
                assert_ne!(frame, &frames[(i + 1) % CAT_FRAME_COUNT]);
            }
        }

        #[test]
        fn adds_8bit_stars_and_collar_changes_at_high_and_critical_loads() {
            let normal = render_cat_frame_rgba(0, LoadTier::Normal);
            let high = render_cat_frame_rgba(0, LoadTier::High);
            let critical = render_cat_frame_rgba(0, LoadTier::Critical);

            assert_ne!(normal, high);
            assert_ne!(high, critical);

            let count_opaque = |buf: &[u8]| buf.as_chunks::<4>().0.iter().filter(|px| px[3] == 255).count();
            assert!(count_opaque(&high) > count_opaque(&normal));
            assert!(count_opaque(&critical) > count_opaque(&high));
        }
    }

    mod animation_interval {
        use super::*;

        #[test]
        fn returns_420ms_at_idle_and_low_load() {
            assert_eq!(calculate_animation_interval_ms(0.0), 420);
            assert_eq!(calculate_animation_interval_ms(5.0), 420);
        }

        #[test]
        fn scales_inversely_with_cpu_load() {
            assert_eq!(calculate_animation_interval_ms(50.0), 42);
            assert_eq!(calculate_animation_interval_ms(100.0), 25);
        }

        #[test]
        fn clamps_out_of_range_and_nan_inputs() {
            assert_eq!(calculate_animation_interval_ms(-10.0), 420);
            assert_eq!(calculate_animation_interval_ms(150.0), 25);
            assert_eq!(calculate_animation_interval_ms(f32::NAN), 420);
        }
    }
}
