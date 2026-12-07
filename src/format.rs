//! Human-readable formatting helpers for byte sizes, network speeds, and temperatures.

/// Formats a byte count using binary (1024-based) units (`B`, `KB`, `MB`, `GB`, `TB`).
///
/// # Examples
///
/// ```
/// use sysneko::format::format_bytes;
///
/// assert_eq!(format_bytes(512), "512 B");
/// assert_eq!(format_bytes(1536), "1.5 KB");
/// ```
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }

    let mut value = bytes as f64;
    let mut unit_index = 0;
    while value >= 1024.0 && unit_index < UNITS.len() - 1 {
        value /= 1024.0;
        unit_index += 1;
    }

    format!("{value:.1} {}", UNITS[unit_index])
}

/// Formats a transfer rate in bytes per second, clamping non-finite or negative values to `0 B/s`.
///
/// # Examples
///
/// ```
/// use sysneko::format::format_speed;
///
/// assert_eq!(format_speed(2048.0), "2.0 KB/s");
/// assert_eq!(format_speed(-5.0), "0 B/s");
/// ```
pub fn format_speed(bytes_per_sec: f64) -> String {
    let clamped = if bytes_per_sec.is_finite() && bytes_per_sec > 0.0 {
        bytes_per_sec
    } else {
        0.0
    };
    format!("{}/s", format_bytes(clamped.round() as u64))
}

/// Formats a Celsius temperature to one decimal place.
///
/// # Examples
///
/// ```
/// use sysneko::format::format_temperature;
///
/// assert_eq!(format_temperature(42.56), "42.6 °C");
/// ```
pub fn format_temperature(celsius: f32) -> String {
    format!("{celsius:.1} °C")
}

#[cfg(test)]
mod tests {
    use super::*;

    mod format_bytes {
        use super::*;

        #[test]
        fn returns_bytes_without_decimal_below_one_kilobyte() {
            assert_eq!(format_bytes(512), "512 B");
        }

        #[test]
        fn formats_kilobytes_with_one_decimal() {
            assert_eq!(format_bytes(1536), "1.5 KB");
        }

        #[test]
        fn scales_up_to_terabytes() {
            assert_eq!(format_bytes(2 * 1024 * 1024 * 1024 * 1024), "2.0 TB");
        }
    }

    mod format_speed {
        use super::*;

        #[test]
        fn clamps_negative_speed_to_zero() {
            assert_eq!(format_speed(-10.0), "0 B/s");
        }

        #[test]
        fn clamps_nan_speed_to_zero() {
            assert_eq!(format_speed(f64::NAN), "0 B/s");
        }

        #[test]
        fn formats_megabytes_per_second() {
            assert_eq!(format_speed(1.5 * 1024.0 * 1024.0), "1.5 MB/s");
        }
    }

    mod format_temperature {
        use super::*;

        #[test]
        fn rounds_to_one_decimal_place() {
            assert_eq!(format_temperature(42.56), "42.6 °C");
        }
    }
}
