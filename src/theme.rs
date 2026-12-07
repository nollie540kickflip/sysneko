#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Win32 GDI `COLORREF` format (`0x00BBGGRR`).
    pub const fn to_colorref(self) -> u32 {
        (self.r as u32) | ((self.g as u32) << 8) | ((self.b as u32) << 16)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorPalette {
    pub background: Rgb,
    pub card_bg: Rgb,
    pub card_border: Rgb,
    pub text_primary: Rgb,
    pub text_secondary: Rgb,
    pub bar_track: Rgb,
    pub accent_normal: Rgb,
    pub accent_warn: Rgb,
    pub accent_critical: Rgb,
    pub pin_active: Rgb,
}

impl ColorPalette {
    pub const fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self {
                background: Rgb::new(28, 28, 30),
                card_bg: Rgb::new(40, 40, 44),
                card_border: Rgb::new(58, 58, 64),
                text_primary: Rgb::new(242, 242, 247),
                text_secondary: Rgb::new(160, 160, 170),
                bar_track: Rgb::new(62, 62, 70),
                accent_normal: Rgb::new(76, 175, 255),
                accent_warn: Rgb::new(255, 179, 64),
                accent_critical: Rgb::new(255, 86, 86),
                pin_active: Rgb::new(76, 175, 255),
            },
            ThemeMode::Light => Self {
                background: Rgb::new(243, 243, 245),
                card_bg: Rgb::new(255, 255, 255),
                card_border: Rgb::new(224, 224, 228),
                text_primary: Rgb::new(24, 24, 28),
                text_secondary: Rgb::new(104, 104, 114),
                bar_track: Rgb::new(226, 226, 232),
                accent_normal: Rgb::new(0, 120, 212),
                accent_warn: Rgb::new(216, 120, 0),
                accent_critical: Rgb::new(210, 42, 42),
                pin_active: Rgb::new(0, 120, 212),
            },
        }
    }

    pub const fn load_color(&self, percent: f32) -> Rgb {
        if percent >= 90.0 {
            self.accent_critical
        } else if percent >= 70.0 {
            self.accent_warn
        } else {
            self.accent_normal
        }
    }
}

#[cfg(windows)]
pub fn detect_system_tray_theme() -> ThemeMode {
    read_personalize_dword("SystemUsesLightTheme")
        .map(|v| if v == 0 { ThemeMode::Dark } else { ThemeMode::Light })
        .unwrap_or(ThemeMode::Dark)
}

#[cfg(windows)]
pub fn detect_app_theme() -> ThemeMode {
    read_personalize_dword("AppsUseLightTheme")
        .map(|v| if v == 0 { ThemeMode::Dark } else { ThemeMode::Light })
        .unwrap_or(ThemeMode::Dark)
}

#[cfg(windows)]
fn read_personalize_dword(value_name: &str) -> Option<u32> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW,
    };

    let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0"
        .encode_utf16()
        .collect();
    let name: Vec<u16> = value_name
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let mut data: u32 = 0;
    let mut data_size: u32 = std::mem::size_of::<u32>() as u32;

    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut data as *mut u32 as *mut std::ffi::c_void),
            Some(&mut data_size),
        )
    };

    if status.is_ok() { Some(data) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_colorref_layout() {
        let c = Rgb::new(0x12, 0x34, 0x56);
        assert_eq!(c.to_colorref(), 0x0056_3412);
    }

    #[test]
    fn test_load_color_thresholds() {
        let dark = ColorPalette::for_mode(ThemeMode::Dark);
        assert_eq!(dark.load_color(0.0), dark.accent_normal);
        assert_eq!(dark.load_color(69.9), dark.accent_normal);
        assert_eq!(dark.load_color(70.0), dark.accent_warn);
        assert_eq!(dark.load_color(89.9), dark.accent_warn);
        assert_eq!(dark.load_color(90.0), dark.accent_critical);
        assert_eq!(dark.load_color(100.0), dark.accent_critical);
    }
}
