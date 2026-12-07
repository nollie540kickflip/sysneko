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

use crate::icon::{ICON_SIZE, render_tray_icon_rgba};
use crate::theme::ThemeMode;
use crate::ui::{CMD_EXIT, CMD_TOGGLE_PIN, CMD_TOGGLE_WIDGET, WM_APP_TRAY_EVENT};

const TRAY_ICON_ID: u32 = 1;

pub struct TrayIcon {
    hwnd: HWND,
    current_icon: HICON,
    added: bool,
}

impl TrayIcon {
    pub fn new(hwnd: HWND, load_percent: f32, taskbar_theme: ThemeMode, tooltip: &str) -> Self {
        let icon = create_load_hicon(load_percent, taskbar_theme).unwrap_or_default();
        let mut tray = Self {
            hwnd,
            current_icon: icon,
            added: false,
        };
        tray.add_to_shell(tooltip);
        tray
    }

    pub fn update(&mut self, load_percent: f32, taskbar_theme: ThemeMode, tooltip: &str) {
        let Some(new_icon) = create_load_hicon(load_percent, taskbar_theme) else {
            return;
        };

        let nid = build_notify_data(self.hwnd, new_icon, tooltip);
        let ok = unsafe { Shell_NotifyIconW(NIM_MODIFY, &nid).as_bool() };
        if ok {
            destroy_hicon(self.current_icon);
            self.current_icon = new_icon;
        } else {
            destroy_hicon(new_icon);
        }
    }

    pub fn readd(&mut self, load_percent: f32, taskbar_theme: ThemeMode, tooltip: &str) {
        if let Some(new_icon) = create_load_hicon(load_percent, taskbar_theme) {
            destroy_hicon(self.current_icon);
            self.current_icon = new_icon;
        }
        self.add_to_shell(tooltip);
    }

    fn add_to_shell(&mut self, tooltip: &str) {
        let nid = build_notify_data(self.hwnd, self.current_icon, tooltip);
        self.added = unsafe { Shell_NotifyIconW(NIM_ADD, &nid).as_bool() };
    }

    pub fn show_context_menu(hwnd: HWND, widget_visible: bool, pinned: bool) {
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
        destroy_hicon(self.current_icon);
    }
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

    unsafe {
        let mut bi = BITMAPV5HEADER::default();
        bi.bV5Size = std::mem::size_of::<BITMAPV5HEADER>() as u32;
        bi.bV5Width = width;
        bi.bV5Height = -height; // top-down DIB
        bi.bV5Planes = 1;
        bi.bV5BitCount = 32;
        bi.bV5Compression = BI_BITFIELDS;
        bi.bV5RedMask = 0x00FF_0000;
        bi.bV5GreenMask = 0x0000_FF00;
        bi.bV5BlueMask = 0x0000_00FF;
        bi.bV5AlphaMask = 0xFF00_0000;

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
        for (src_px, dst_px) in rgba.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
            dst_px[0] = src_px[2]; // B
            dst_px[1] = src_px[1]; // G
            dst_px[2] = src_px[0]; // R
            dst_px[3] = src_px[3]; // A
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
