use std::ffi::c_void;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_BITFIELDS, BITMAPINFO, BITMAPV5HEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
    DeleteObject, GetDC, ReleaseDC,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos,
    HICON, ICONINFO, MF_CHECKED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, PostMessageW,
    SetForegroundWindow, TPM_BOTTOMALIGN, TPM_RIGHTALIGN, TrackPopupMenu, WM_NULL,
};

use sysneko::icon::{
    CAT_FRAME_COUNT, ICON_SIZE, LoadTier, TrayIconStyle, render_cat_frame_rgba,
    render_tray_icon_rgba,
};
use sysneko::theme::ThemeMode;
use crate::ui::{
    CMD_EXIT, CMD_TOGGLE_ICON_STYLE, CMD_TOGGLE_PIN, CMD_TOGGLE_WIDGET, WM_APP_TRAY_EVENT,
};

const TRAY_ICON_ID: u32 = 1;

pub struct TrayIcon {
    hwnd: HWND,
    cat_icons: [HICON; CAT_FRAME_COUNT],
    gauge_icon: HICON,
    cached_tier: LoadTier,
    added: bool,
}

impl TrayIcon {
    pub fn new(
        hwnd: HWND,
        style: TrayIconStyle,
        load_percent: f32,
        taskbar_theme: ThemeMode,
        tooltip: &str,
    ) -> Self {
        let tier = LoadTier::from_percent(load_percent);
        let cat_icons = build_cat_icon_cache(tier);
        let gauge_icon = create_load_hicon(load_percent, taskbar_theme).unwrap_or_default();
        let mut tray = Self {
            hwnd,
            cat_icons,
            gauge_icon,
            cached_tier: tier,
            added: false,
        };
        let initial_icon = match style {
            TrayIconStyle::Cat => tray.cat_icons[0],
            TrayIconStyle::Gauge => tray.gauge_icon,
        };
        tray.add_to_shell(initial_icon, tooltip);
        tray
    }

    /// Lightweight frame swap for cat animation: reuses pre-cached HICON with zero allocations.
    pub fn set_cat_frame(&self, frame_index: usize) {
        if !self.added {
            return;
        }
        let icon = self.cat_icons[frame_index % CAT_FRAME_COUNT];
        if icon.0.is_null() {
            return;
        }
        let nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: TRAY_ICON_ID,
            uFlags: NIF_ICON,
            hIcon: icon,
            ..Default::default()
        };
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    pub fn update(
        &mut self,
        style: TrayIconStyle,
        cat_frame: usize,
        load_percent: f32,
        taskbar_theme: ThemeMode,
        tooltip: &str,
    ) {
        let tier = LoadTier::from_percent(load_percent);
        if self.cached_tier != tier {
            self.rebuild_cat_cache(tier);
        }

        let icon = match style {
            TrayIconStyle::Cat => self.cat_icons[cat_frame % CAT_FRAME_COUNT],
            TrayIconStyle::Gauge => {
                if let Some(new_icon) = create_load_hicon(load_percent, taskbar_theme) {
                    destroy_hicon(self.gauge_icon);
                    self.gauge_icon = new_icon;
                }
                self.gauge_icon
            }
        };

        let nid = build_notify_data(self.hwnd, icon, tooltip);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    pub fn readd(
        &mut self,
        style: TrayIconStyle,
        cat_frame: usize,
        load_percent: f32,
        taskbar_theme: ThemeMode,
        tooltip: &str,
    ) {
        let tier = LoadTier::from_percent(load_percent);
        if self.cached_tier != tier {
            self.rebuild_cat_cache(tier);
        }
        let icon = match style {
            TrayIconStyle::Cat => self.cat_icons[cat_frame % CAT_FRAME_COUNT],
            TrayIconStyle::Gauge => {
                if let Some(new_icon) = create_load_hicon(load_percent, taskbar_theme) {
                    destroy_hicon(self.gauge_icon);
                    self.gauge_icon = new_icon;
                }
                self.gauge_icon
            }
        };
        self.add_to_shell(icon, tooltip);
    }

    fn rebuild_cat_cache(&mut self, tier: LoadTier) {
        for icon in &mut self.cat_icons {
            destroy_hicon(*icon);
            *icon = HICON::default();
        }
        self.cat_icons = build_cat_icon_cache(tier);
        self.cached_tier = tier;
    }

    fn add_to_shell(&mut self, icon: HICON, tooltip: &str) {
        let nid = build_notify_data(self.hwnd, icon, tooltip);
        self.added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid).as_bool() };
    }

    pub fn show_context_menu(
        hwnd: HWND,
        widget_visible: bool,
        pinned: bool,
        icon_style: TrayIconStyle,
    ) {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };

            let toggle_label = if widget_visible {
                "ウィジェットを隠す\0"
            } else {
                "ウィジェットを表示\0"
            };
            let toggle_wide: Vec<u16> = toggle_label.encode_utf16().collect();
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_TOGGLE_WIDGET,
                PCWSTR(toggle_wide.as_ptr()),
            );

            let pin_wide: Vec<u16> = "ピン留め（常時表示）\0".encode_utf16().collect();
            let pin_flags = MF_STRING | if pinned { MF_CHECKED } else { MF_UNCHECKED };
            let _ = AppendMenuW(menu, pin_flags, CMD_TOGGLE_PIN, PCWSTR(pin_wide.as_ptr()));

            let cat_wide: Vec<u16> = "猫アニメーション\0".encode_utf16().collect();
            let cat_flags = MF_STRING
                | if icon_style == TrayIconStyle::Cat {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                };
            let _ = AppendMenuW(
                menu,
                cat_flags,
                CMD_TOGGLE_ICON_STYLE,
                PCWSTR(cat_wide.as_ptr()),
            );

            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

            let exit_wide: Vec<u16> = "終了\0".encode_utf16().collect();
            let _ = AppendMenuW(menu, MF_STRING, CMD_EXIT, PCWSTR(exit_wide.as_ptr()));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(hwnd);
            let _ = TrackPopupMenu(
                menu,
                TPM_RIGHTALIGN | TPM_BOTTOMALIGN,
                pt.x,
                pt.y,
                0,
                hwnd,
                None,
            );
            let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(menu);
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        if self.added {
            let nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: TRAY_ICON_ID,
                ..Default::default()
            };
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
        }
        for icon in self.cat_icons {
            destroy_hicon(icon);
        }
        destroy_hicon(self.gauge_icon);
    }
}

fn build_cat_icon_cache(tier: LoadTier) -> [HICON; CAT_FRAME_COUNT] {
    let mut cache = [HICON::default(); CAT_FRAME_COUNT];
    for (i, slot) in cache.iter_mut().enumerate() {
        let rgba = render_cat_frame_rgba(i, tier);
        *slot = create_hicon_from_rgba(&rgba, ICON_SIZE as i32, ICON_SIZE as i32)
            .unwrap_or_default();
    }
    cache
}

fn build_notify_data(hwnd: HWND, icon: HICON, tooltip: &str) -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_APP_TRAY_EVENT,
        hIcon: icon,
        ..Default::default()
    };

    let wide: Vec<u16> = tooltip.encode_utf16().collect();
    let max_len = nid.szTip.len().saturating_sub(1);
    let copy_len = wide.len().min(max_len);
    nid.szTip[..copy_len].copy_from_slice(&wide[..copy_len]);
    nid.szTip[copy_len] = 0;

    nid
}

fn create_load_hicon(load_percent: f32, taskbar_theme: ThemeMode) -> Option<HICON> {
    let rgba = render_tray_icon_rgba(load_percent, taskbar_theme);
    create_hicon_from_rgba(&rgba, ICON_SIZE as i32, ICON_SIZE as i32)
}

fn create_hicon_from_rgba(rgba: &[u8], width: i32, height: i32) -> Option<HICON> {
    let expected = (width * height * 4) as usize;
    if rgba.len() != expected {
        return None;
    }

    // SAFETY: `bi` describes a top-down 32bpp BGRA DIB of size `width * height * 4` bytes.
    // `CreateDIBSection` allocates a backing buffer of exactly `expected` bytes and writes its
    // pointer into `bits_ptr`. Both temporary bitmaps are deleted after `CreateIconIndirect`
    // copies them into the returned `HICON`.
    unsafe {
        let bi = BITMAPV5HEADER {
            bV5Size: std::mem::size_of::<BITMAPV5HEADER>() as u32,
            bV5Width: width,
            bV5Height: -height,
            bV5Planes: 1,
            bV5BitCount: 32,
            bV5Compression: BI_BITFIELDS,
            bV5RedMask: 0x00FF_0000,
            bV5GreenMask: 0x0000_FF00,
            bV5BlueMask: 0x0000_00FF,
            bV5AlphaMask: 0xFF00_0000,
            ..Default::default()
        };

        let hdc = GetDC(HWND::default());
        let mut bits_ptr: *mut c_void = std::ptr::null_mut();
        let hbm_color = CreateDIBSection(
            hdc,
            &bi as *const BITMAPV5HEADER as *const BITMAPINFO,
            DIB_RGB_COLORS,
            &mut bits_ptr,
            None,
            0,
        )
        .ok()?;
        let _ = ReleaseDC(HWND::default(), hdc);

        if bits_ptr.is_null() {
            let _ = DeleteObject(hbm_color);
            return None;
        }

        // Convert RGBA -> BGRA
        let dst = std::slice::from_raw_parts_mut(bits_ptr as *mut u8, expected);
        for (src_px, dst_px) in rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip(dst.as_chunks_mut::<4>().0.iter_mut())
        {
            dst_px[0] = src_px[2];
            dst_px[1] = src_px[1];
            dst_px[2] = src_px[0];
            dst_px[3] = src_px[3];
        }

        let hbm_mask = CreateBitmap(width, height, 1, 1, None);
        let icon_info = ICONINFO {
            fIcon: BOOL(1),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };

        let icon = CreateIconIndirect(&icon_info).ok();

        let _ = DeleteObject(hbm_color);
        let _ = DeleteObject(hbm_mask);

        icon
    }
}

fn destroy_hicon(icon: HICON) {
    if !icon.0.is_null() {
        unsafe {
            let _ = DestroyIcon(icon);
        }
    }
}
