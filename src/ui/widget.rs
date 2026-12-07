use std::ffi::c_void;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt, CLEARTYPE_QUALITY,
    CLIP_DEFAULT_PRECIS, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
    CreateSolidBrush, DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DeleteDC, DeleteObject,
    DrawTextW, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, EndPaint, FF_SWISS,
    FillRect, HDC, InvalidateRect, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, RoundRect, SRCCOPY,
    SelectObject, SetBkMode, SetDIBitsToDevice, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GWLP_USERDATA, GetClientRect, GetMessageW, GetWindowLongPtrW, IDC_ARROW, KillTimer,
    LoadCursorW, MSG, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SPI_GETWORKAREA,
    SW_HIDE, SW_SHOW, SWP_NOACTIVATE, SWP_NOZORDER, SetForegroundWindow, SetTimer,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, SystemParametersInfoW, TranslateMessage,
    WA_INACTIVE, WM_ACTIVATE, WM_COMMAND, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND, WM_LBUTTONUP,
    WM_PAINT, WM_RBUTTONUP, WM_SETTINGCHANGE, WM_TIMER, WNDCLASSEXW, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};

use sysneko::format::{format_bytes, format_speed, format_temperature};
use sysneko::icon::{
    CAT_FRAME_COUNT, CAT_GRID_SIZE, LoadTier, TrayIconStyle, calculate_animation_interval_ms,
    render_cat_frame_pixels,
};
use sysneko::metrics::{StorageInfo, SystemSnapshot};
use sysneko::metrics::windows::CollectorHandle;
use sysneko::theme::{ColorPalette, Rgb, ThemeMode, detect_app_theme, detect_system_tray_theme};
use crate::ui::tray::TrayIcon;
use crate::ui::{
    CMD_EXIT, CMD_TOGGLE_ICON_STYLE, CMD_TOGGLE_PIN, CMD_TOGGLE_WIDGET, TIMER_ANIMATION,
    WM_APP_METRICS_UPDATED, WM_APP_TRAY_EVENT,
};

const WINDOW_CLASS: &str = "SysnekoStatusWidgetClass\0";
const LOGICAL_WIDTH: i32 = 310;

struct AppState {
    hwnd: HWND,
    snapshot: Arc<Mutex<SystemSnapshot>>,
    tray: TrayIcon,
    app_theme: ThemeMode,
    taskbar_theme: ThemeMode,
    icon_style: TrayIconStyle,
    cat_frame: usize,
    animation_interval_ms: u32,
    visible: bool,
    pinned: bool,
    last_auto_hide: Option<Instant>,
    pin_button_rect: RECT,
    taskbar_created_msg: u32,
}

impl AppState {
    fn palette(&self) -> ColorPalette {
        ColorPalette::for_mode(self.app_theme)
    }

    fn current_snapshot(&self) -> SystemSnapshot {
        self.snapshot
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    fn dpi_scale(&self) -> f32 {
        let dpi = unsafe { GetDpiForWindow(self.hwnd) };
        if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 }
    }

    fn calculate_logical_height(&self, snap: &SystemSnapshot) -> i32 {
        let mut h = 44; // header + top padding
        h += 72; // CPU card
        if snap.gpu.is_some() {
            h += 72; // GPU card
        }
        h += 72; // Memory card
        if snap.temperature.is_some() {
            h += 54; // Temperature card
        }
        if !snap.storage.is_empty() {
            h += 14 + (snap.storage.len() as i32 * 56);
        }
        if snap.network.is_some() {
            h += 54; // Network card
        }
        h + 10 // bottom padding
    }

    fn reposition_window(&self, snap: &SystemSnapshot) {
        let scale = self.dpi_scale();
        let width = (LOGICAL_WIDTH as f32 * scale).round() as i32;
        let height = (self.calculate_logical_height(snap) as f32 * scale).round() as i32;
        let margin = (12.0 * scale).round() as i32;

        let mut work_area = RECT::default();
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some(&mut work_area as *mut RECT as *mut c_void),
                Default::default(),
            )
            .is_ok()
        };

        let (x, y) = if ok {
            (work_area.right - width - margin, work_area.bottom - height - margin)
        } else {
            (100, 100)
        };

        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                HWND::default(),
                x,
                y,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    fn show_widget(&mut self) {
        let snap = self.current_snapshot();
        self.reposition_window(&snap);
        self.visible = true;
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOW);
            let _ = SetForegroundWindow(self.hwnd);
            let _ = InvalidateRect(self.hwnd, None, BOOL(0));
        }
    }

    fn hide_widget(&mut self) {
        self.visible = false;
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    fn toggle_widget(&mut self) {
        if self.visible {
            self.hide_widget();
        } else {
            // Avoid immediate re-open when clicking tray icon caused WA_INACTIVE hide
            if let Some(t) = self.last_auto_hide
                && t.elapsed().as_millis() < 250
            {
                self.last_auto_hide = None;
                return;
            }
            self.show_widget();
        }
    }

    fn apply_dwm_attributes(&self) {
        let dark_val: BOOL = BOOL(if self.app_theme == ThemeMode::Dark { 1 } else { 0 });
        let corner_pref = DWMWCP_ROUND;
        unsafe {
            let _ = DwmSetWindowAttribute(
                self.hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark_val as *const BOOL as *const c_void,
                std::mem::size_of::<BOOL>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                self.hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner_pref as *const _ as *const c_void,
                std::mem::size_of_val(&corner_pref) as u32,
            );
        }
    }

    fn refresh_themes(&mut self) {
        self.app_theme = detect_app_theme();
        self.taskbar_theme = detect_system_tray_theme();
        self.apply_dwm_attributes();
        let snap = self.current_snapshot();
        self.tray.update(
            self.icon_style,
            self.cat_frame,
            snap.cpu.total,
            self.taskbar_theme,
            &snap.tooltip_text(),
        );
        if self.visible {
            unsafe {
                let _ = InvalidateRect(self.hwnd, None, BOOL(0));
            }
        }
    }

    fn on_metrics_updated(&mut self) {
        let snap = self.current_snapshot();
        let new_interval = calculate_animation_interval_ms(snap.cpu.total);
        if new_interval != self.animation_interval_ms {
            self.animation_interval_ms = new_interval;
            unsafe {
                let _ = SetTimer(self.hwnd, TIMER_ANIMATION, new_interval, None);
            }
        }
        self.tray.update(
            self.icon_style,
            self.cat_frame,
            snap.cpu.total,
            self.taskbar_theme,
            &snap.tooltip_text(),
        );
        if self.visible {
            self.reposition_window(&snap);
            unsafe {
                let _ = InvalidateRect(self.hwnd, None, BOOL(0));
            }
        }
    }

    fn on_animation_tick(&mut self) {
        self.cat_frame = (self.cat_frame + 1) % CAT_FRAME_COUNT;
        if self.icon_style == TrayIconStyle::Cat {
            self.tray.set_cat_frame(self.cat_frame);
        }
        if self.visible {
            let scale = self.dpi_scale();
            let header_rect = RECT {
                left: 0,
                top: 0,
                right: (LOGICAL_WIDTH as f32 * scale).round() as i32,
                bottom: (42.0 * scale).round() as i32,
            };
            unsafe {
                let _ = InvalidateRect(self.hwnd, Some(&header_rect), BOOL(0));
            }
        }
    }

    fn toggle_icon_style(&mut self) {
        self.icon_style = match self.icon_style {
            TrayIconStyle::Cat => TrayIconStyle::Gauge,
            TrayIconStyle::Gauge => TrayIconStyle::Cat,
        };
        let snap = self.current_snapshot();
        self.tray.update(
            self.icon_style,
            self.cat_frame,
            snap.cpu.total,
            self.taskbar_theme,
            &snap.tooltip_text(),
        );
    }

    fn paint(&mut self) {
        let snap = self.current_snapshot();
        let palette = self.palette();
        let scale = self.dpi_scale();

        unsafe {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(self.hwnd, &mut ps);

            let mut client = RECT::default();
            let _ = GetClientRect(self.hwnd, &mut client);
            let width = (client.right - client.left).max(1);
            let height = (client.bottom - client.top).max(1);

            // Double-buffer setup
            let mem_dc = CreateCompatibleDC(hdc);
            let mem_bmp = CreateCompatibleBitmap(hdc, width, height);
            let old_bmp = SelectObject(mem_dc, mem_bmp);

            // Background fill
            let bg_brush = CreateSolidBrush(COLORREF(palette.background.to_colorref()));
            FillRect(mem_dc, &client, bg_brush);
            let _ = DeleteObject(bg_brush);

            let _ = SetBkMode(mem_dc, TRANSPARENT);

            let font_title = create_ui_font((15.0 * scale).round() as i32, 700);
            let font_label = create_ui_font((13.0 * scale).round() as i32, 600);
            let font_sub = create_ui_font((11.5 * scale).round() as i32, 400);

            let ctx = CardDrawCtx {
                hdc: mem_dc,
                scale,
                palette: &palette,
                font_label,
                font_sub,
            };

            let pad = (12.0 * scale).round() as i32;
            let card_w = width - pad * 2;
            let mut y = (10.0 * scale).round() as i32;

            let (header_h, pin_rect) = draw_header(
                &ctx,
                font_title,
                pad,
                y,
                width,
                self.cat_frame,
                snap.cpu.total,
                self.pinned,
            );
            self.pin_button_rect = pin_rect;
            y += header_h + (8.0 * scale).round() as i32;

            let cpu_h = (64.0 * scale).round() as i32;
            draw_metric_bar_card(
                &ctx,
                RECT {
                    left: pad,
                    top: y,
                    right: pad + card_w,
                    bottom: y + cpu_h,
                },
                "CPU",
                &format!("{:.1}%", snap.cpu.total),
                snap.cpu.total,
                &format!(
                    "User {:.1}%  |  Kernel {:.1}%  |  Idle {:.1}%",
                    snap.cpu.user, snap.cpu.kernel, snap.cpu.idle
                ),
            );
            y += cpu_h + (8.0 * scale).round() as i32;

            if let Some(gpu) = snap.gpu {
                let gpu_h = (64.0 * scale).round() as i32;
                draw_metric_bar_card(
                    &ctx,
                    RECT {
                        left: pad,
                        top: y,
                        right: pad + card_w,
                        bottom: y + gpu_h,
                    },
                    "GPU (3D)",
                    &format!("{:.1}%", gpu.maximum),
                    gpu.maximum,
                    &format!("Average {:.1}%  |  Peak {:.1}%", gpu.average, gpu.maximum),
                );
                y += gpu_h + (8.0 * scale).round() as i32;
            }

            let mem_h = (64.0 * scale).round() as i32;
            draw_metric_bar_card(
                &ctx,
                RECT {
                    left: pad,
                    top: y,
                    right: pad + card_w,
                    bottom: y + mem_h,
                },
                "Memory",
                &format!("{}%", snap.memory.load_percent),
                snap.memory.load_percent as f32,
                &format!(
                    "{} / {}  (Free {})",
                    format_bytes(snap.memory.used_bytes),
                    format_bytes(snap.memory.total_bytes),
                    format_bytes(snap.memory.available_bytes),
                ),
            );
            y += mem_h + (8.0 * scale).round() as i32;

            if let Some(temp) = snap.temperature {
                let temp_h = (46.0 * scale).round() as i32;
                draw_simple_card(
                    &ctx,
                    RECT {
                        left: pad,
                        top: y,
                        right: pad + card_w,
                        bottom: y + temp_h,
                    },
                    "Temperature",
                    &format_temperature(temp.maximum_celsius),
                    &format!("Average {}", format_temperature(temp.average_celsius)),
                );
                y += temp_h + (8.0 * scale).round() as i32;
            }

            if !snap.storage.is_empty() {
                let storage_h = draw_storage_card(&ctx, pad, y, card_w, &snap.storage);
                y += storage_h + (8.0 * scale).round() as i32;
            }

            if let Some(net) = snap.network {
                let net_h = (46.0 * scale).round() as i32;
                draw_simple_card(
                    &ctx,
                    RECT {
                        left: pad,
                        top: y,
                        right: pad + card_w,
                        bottom: y + net_h,
                    },
                    "Network",
                    &format!("↓ {}", format_speed(net.received_bytes_per_sec)),
                    &format!("↑ Upload {}", format_speed(net.sent_bytes_per_sec)),
                );
            }

            // Blit to screen
            let _ = BitBlt(hdc, 0, 0, width, height, mem_dc, 0, 0, SRCCOPY);

            // Cleanup GDI objects
            let _ = DeleteObject(font_title);
            let _ = DeleteObject(font_label);
            let _ = DeleteObject(font_sub);
            let _ = SelectObject(mem_dc, old_bmp);
            let _ = DeleteObject(mem_bmp);
            let _ = DeleteDC(mem_dc);

            let _ = EndPaint(self.hwnd, &ps);
        }
    }
}

pub fn run_app() -> windows::core::Result<()> {
    unsafe {
        let hinstance = GetModuleHandleW(None)?;
        let class_wide: Vec<u16> = WINDOW_CLASS.encode_utf16().collect();

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: PCWSTR(class_wide.as_ptr()),
            ..Default::default()
        };

        RegisterClassExW(&wc);

        let title_wide: Vec<u16> = "sysneko\0".encode_utf16().collect();
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            PCWSTR(class_wide.as_ptr()),
            PCWSTR(title_wide.as_ptr()),
            WS_POPUP,
            0,
            0,
            LOGICAL_WIDTH,
            320,
            None,
            None,
            hinstance,
            None,
        )?;

        let taskbar_created_wide: Vec<u16> = "TaskbarCreated\0".encode_utf16().collect();
        let taskbar_created_msg = RegisterWindowMessageW(PCWSTR(taskbar_created_wide.as_ptr()));

        let snapshot = Arc::new(Mutex::new(SystemSnapshot::default()));
        let app_theme = detect_app_theme();
        let taskbar_theme = detect_system_tray_theme();
        let initial_style = TrayIconStyle::Cat;
        let initial_interval = calculate_animation_interval_ms(0.0);

        let tray = TrayIcon::new(
            hwnd,
            initial_style,
            0.0,
            taskbar_theme,
            "sysneko: Initializing...",
        );

        let state = Box::new(AppState {
            hwnd,
            snapshot: Arc::clone(&snapshot),
            tray,
            app_theme,
            taskbar_theme,
            icon_style: initial_style,
            cat_frame: 0,
            animation_interval_ms: initial_interval,
            visible: false,
            pinned: false,
            last_auto_hide: None,
            pin_button_rect: RECT::default(),
            taskbar_created_msg,
        });
        state.apply_dwm_attributes();

        // SAFETY: `state_ptr` is uniquely owned by this window for the lifetime of the message
        // loop and only accessed on this UI thread via `GWLP_USERDATA`. After `GetMessageW` exits
        // and the collector thread is joined, we clear `GWLP_USERDATA` and reclaim the `Box`.
        let state_ptr = Box::into_raw(state);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);

        let _ = SetTimer(hwnd, TIMER_ANIMATION, initial_interval, None);

        let mut collector =
            CollectorHandle::start(Arc::clone(&snapshot), hwnd, WM_APP_METRICS_UPDATED);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        collector.stop();

        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        let _ = Box::from_raw(state_ptr);
    }

    Ok(())
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState };

    if !state_ptr.is_null() {
        // SAFETY: Non-null `state_ptr` was set via `Box::into_raw` in `run_app` on this same UI
        // thread and remains valid until `GWLP_USERDATA` is zeroed after the message loop ends.
        let state = unsafe { &mut *state_ptr };

        if state.taskbar_created_msg != 0 && msg == state.taskbar_created_msg {
            let snap = state.current_snapshot();
            state.tray.readd(
                state.icon_style,
                state.cat_frame,
                snap.cpu.total,
                state.taskbar_theme,
                &snap.tooltip_text(),
            );
            return LRESULT(0);
        }

        match msg {
            WM_APP_TRAY_EVENT => {
                let mouse_msg = (lparam.0 & 0xFFFF) as u32;
                if mouse_msg == WM_LBUTTONUP {
                    state.toggle_widget();
                } else if mouse_msg == WM_RBUTTONUP {
                    TrayIcon::show_context_menu(
                        hwnd,
                        state.visible,
                        state.pinned,
                        state.icon_style,
                    );
                }
                return LRESULT(0);
            }
            WM_APP_METRICS_UPDATED => {
                state.on_metrics_updated();
                return LRESULT(0);
            }
            WM_TIMER => {
                if wparam.0 == TIMER_ANIMATION {
                    state.on_animation_tick();
                }
                return LRESULT(0);
            }
            WM_COMMAND => {
                let cmd = wparam.0 & 0xFFFF;
                match cmd {
                    CMD_TOGGLE_WIDGET => state.toggle_widget(),
                    CMD_TOGGLE_PIN => {
                        state.pinned = !state.pinned;
                        if state.visible {
                            unsafe {
                                let _ = InvalidateRect(hwnd, None, BOOL(0));
                            }
                        }
                    }
                    CMD_TOGGLE_ICON_STYLE => state.toggle_icon_style(),
                    CMD_EXIT => unsafe {
                        let _ = DestroyWindow(hwnd);
                    },
                    _ => {}
                }
                return LRESULT(0);
            }
            WM_LBUTTONUP => {
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                let r = state.pin_button_rect;
                if point_in_rect(POINT { x, y }, r) {
                    state.pinned = !state.pinned;
                    unsafe {
                        let _ = InvalidateRect(hwnd, None, BOOL(0));
                    }
                }
                return LRESULT(0);
            }
            WM_ACTIVATE => {
                let active_state = (wparam.0 & 0xFFFF) as u32;
                if active_state == WA_INACTIVE && state.visible && !state.pinned {
                    state.last_auto_hide = Some(Instant::now());
                    state.hide_widget();
                }
                return LRESULT(0);
            }
            WM_SETTINGCHANGE => {
                state.refresh_themes();
                return LRESULT(0);
            }
            WM_DPICHANGED => {
                if state.visible {
                    let snap = state.current_snapshot();
                    state.reposition_window(&snap);
                    unsafe {
                        let _ = InvalidateRect(hwnd, None, BOOL(0));
                    }
                }
                return LRESULT(0);
            }
            WM_ERASEBKGND => {
                return LRESULT(1);
            }
            WM_PAINT => {
                state.paint();
                return LRESULT(0);
            }
            WM_DESTROY => {
                unsafe {
                    let _ = KillTimer(hwnd, TIMER_ANIMATION);
                    PostQuitMessage(0);
                }
                return LRESULT(0);
            }
            _ => {}
        }
    } else if msg == WM_DESTROY {
        unsafe { PostQuitMessage(0) };
        return LRESULT(0);
    }

    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn point_in_rect(pt: POINT, r: RECT) -> bool {
    pt.x >= r.left && pt.x <= r.right && pt.y >= r.top && pt.y <= r.bottom
}

unsafe fn draw_cat_sprite(
    ctx: &CardDrawCtx<'_>,
    frame_index: usize,
    origin_x: i32,
    origin_y: i32,
    target_size: i32,
    cpu_load: f32,
) {
    let size = target_size.max(1) as usize;
    let tier = LoadTier::from_percent(cpu_load);
    let grid = render_cat_frame_pixels(frame_index, tier);
    let bg = ctx.palette.background;

    // Nearest-neighbor upscale of the 16x16 8-bit palette sprite onto the widget background
    let mut bgra = vec![0u8; size * size * 4];
    for py in 0..size {
        let gy = (py * CAT_GRID_SIZE) / size;
        for px in 0..size {
            let gx = (px * CAT_GRID_SIZE) / size;
            let color = grid[gy * CAT_GRID_SIZE + gx].unwrap_or(bg);
            let idx = (py * size + px) * 4;
            bgra[idx] = color.b;
            bgra[idx + 1] = color.g;
            bgra[idx + 2] = color.r;
            bgra[idx + 3] = 255;
        }
    }

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size as i32,
            biHeight: -(size as i32), // top-down DIB
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };

    // SAFETY: `bgra` holds exactly `size * size * 4` bytes matching the 32bpp top-down `bmi`.
    unsafe {
        SetDIBitsToDevice(
            ctx.hdc,
            origin_x,
            origin_y,
            size as u32,
            size as u32,
            0,
            0,
            0,
            size as u32,
            bgra.as_ptr() as *const c_void,
            &bmi,
            DIB_RGB_COLORS,
        );
    }
}

unsafe fn create_ui_font(height: i32, weight: i32) -> windows::Win32::Graphics::Gdi::HFONT {
    let face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
    unsafe {
        CreateFontW(
            -height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            CLEARTYPE_QUALITY.0 as u32,
            (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
            PCWSTR(face.as_ptr()),
        )
    }
}

unsafe fn draw_rounded_box(hdc: HDC, rect: RECT, radius: i32, fill: Rgb, border: Rgb) {
    unsafe {
        let brush = CreateSolidBrush(COLORREF(fill.to_colorref()));
        let pen = CreatePen(PS_SOLID, 1, COLORREF(border.to_colorref()));
        let old_brush = SelectObject(hdc, brush);
        let old_pen = SelectObject(hdc, pen);

        let _ = RoundRect(hdc, rect.left, rect.top, rect.right, rect.bottom, radius, radius);

        let _ = SelectObject(hdc, old_brush);
        let _ = SelectObject(hdc, old_pen);
        let _ = DeleteObject(brush);
        let _ = DeleteObject(pen);
    }
}

unsafe fn draw_progress_bar(hdc: HDC, rect: RECT, percent: f32, palette: &ColorPalette) {
    let clamped = percent.clamp(0.0, 100.0);
    let h = (rect.bottom - rect.top).max(2);
    unsafe {
        draw_rounded_box(hdc, rect, h, palette.bar_track, palette.bar_track);
        let total_w = (rect.right - rect.left).max(0);
        let fill_w = ((total_w as f32) * (clamped / 100.0)).round() as i32;
        if fill_w > 0 {
            let fill_rect = RECT {
                left: rect.left,
                top: rect.top,
                right: (rect.left + fill_w).min(rect.right),
                bottom: rect.bottom,
            };
            let accent = palette.load_color(clamped);
            draw_rounded_box(hdc, fill_rect, h, accent, accent);
        }
    }
}

unsafe fn draw_text(
    hdc: HDC,
    text: &str,
    mut rect: RECT,
    font: windows::Win32::Graphics::Gdi::HFONT,
    color: Rgb,
    flags: windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT,
) {
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        let old_font = SelectObject(hdc, font);
        let _ = SetTextColor(hdc, COLORREF(color.to_colorref()));
        let _ = DrawTextW(hdc, &mut wide, &mut rect, flags);
        let _ = SelectObject(hdc, old_font);
    }
}

struct CardDrawCtx<'a> {
    hdc: HDC,
    scale: f32,
    palette: &'a ColorPalette,
    font_label: windows::Win32::Graphics::Gdi::HFONT,
    font_sub: windows::Win32::Graphics::Gdi::HFONT,
}

#[expect(
    clippy::too_many_arguments,
    reason = "Header layout depends on distinct visual parameters that do not share a domain struct"
)]
unsafe fn draw_header(
    ctx: &CardDrawCtx<'_>,
    font_title: windows::Win32::Graphics::Gdi::HFONT,
    pad: i32,
    y: i32,
    width: i32,
    cat_frame: usize,
    cpu_load: f32,
    pinned: bool,
) -> (i32, RECT) {
    let header_h = (28.0 * ctx.scale).round() as i32;
    let cat_size = (28.0 * ctx.scale).round() as i32;

    unsafe {
        draw_cat_sprite(
            ctx,
            cat_frame,
            pad,
            y + (header_h - cat_size) / 2,
            cat_size,
            cpu_load,
        );

        draw_text(
            ctx.hdc,
            "sysneko",
            RECT {
                left: pad + cat_size + (8.0 * ctx.scale).round() as i32,
                top: y,
                right: width - pad - (70.0 * ctx.scale).round() as i32,
                bottom: y + header_h,
            },
            font_title,
            ctx.palette.text_primary,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );

        let pin_rect = RECT {
            left: width - pad - (66.0 * ctx.scale).round() as i32,
            top: y + (2.0 * ctx.scale).round() as i32,
            right: width - pad,
            bottom: y + header_h - (2.0 * ctx.scale).round() as i32,
        };
        let pin_fill = if pinned {
            ctx.palette.pin_active
        } else {
            ctx.palette.card_bg
        };
        let pin_text = if pinned {
            Rgb::new(255, 255, 255)
        } else {
            ctx.palette.text_secondary
        };
        draw_rounded_box(
            ctx.hdc,
            pin_rect,
            (6.0 * ctx.scale).round() as i32,
            pin_fill,
            ctx.palette.card_border,
        );
        draw_text(
            ctx.hdc,
            if pinned { "PIN ON" } else { "PIN" },
            pin_rect,
            ctx.font_sub,
            pin_text,
            DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | windows::Win32::Graphics::Gdi::DT_CENTER,
        );

        (header_h, pin_rect)
    }
}

unsafe fn draw_storage_card(
    ctx: &CardDrawCtx<'_>,
    pad: i32,
    y: i32,
    card_w: i32,
    drives: &[StorageInfo],
) -> i32 {
    let item_h = (56.0 * ctx.scale).round() as i32;
    let total_h = (10.0 * ctx.scale).round() as i32 + (drives.len() as i32 * item_h);
    let card_rect = RECT {
        left: pad,
        top: y,
        right: pad + card_w,
        bottom: y + total_h,
    };

    unsafe {
        draw_rounded_box(
            ctx.hdc,
            card_rect,
            (8.0 * ctx.scale).round() as i32,
            ctx.palette.card_bg,
            ctx.palette.card_border,
        );

        let inner_pad = (10.0 * ctx.scale).round() as i32;
        let mut dy = y + (6.0 * ctx.scale).round() as i32;
        for drive in drives {
            let row_left = pad + inner_pad;
            let row_right = pad + card_w - inner_pad;
            draw_text(
                ctx.hdc,
                &format!("Drive {}", drive.drive_letter),
                RECT {
                    left: row_left,
                    top: dy,
                    right: row_right - (60.0 * ctx.scale).round() as i32,
                    bottom: dy + (18.0 * ctx.scale).round() as i32,
                },
                ctx.font_label,
                ctx.palette.text_primary,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            draw_text(
                ctx.hdc,
                &format!("{:.1}%", drive.used_percent),
                RECT {
                    left: row_right - (65.0 * ctx.scale).round() as i32,
                    top: dy,
                    right: row_right,
                    bottom: dy + (18.0 * ctx.scale).round() as i32,
                },
                ctx.font_label,
                ctx.palette.load_color(drive.used_percent),
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );

            let bar_y = dy + (21.0 * ctx.scale).round() as i32;
            let bar_h = (6.0 * ctx.scale).round() as i32;
            draw_progress_bar(
                ctx.hdc,
                RECT {
                    left: row_left,
                    top: bar_y,
                    right: row_right,
                    bottom: bar_y + bar_h,
                },
                drive.used_percent,
                ctx.palette,
            );

            draw_text(
                ctx.hdc,
                &format!(
                    "{} / {}  (Free {})",
                    format_bytes(drive.used_bytes),
                    format_bytes(drive.total_bytes),
                    format_bytes(drive.available_bytes),
                ),
                RECT {
                    left: row_left,
                    top: bar_y + bar_h + (4.0 * ctx.scale).round() as i32,
                    right: row_right,
                    bottom: dy + item_h - (2.0 * ctx.scale).round() as i32,
                },
                ctx.font_sub,
                ctx.palette.text_secondary,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            dy += item_h;
        }
    }

    total_h
}

unsafe fn draw_metric_bar_card(
    ctx: &CardDrawCtx<'_>,
    rect: RECT,
    title: &str,
    value_text: &str,
    percent: f32,
    subtitle: &str,
) {
    unsafe {
        draw_rounded_box(
            ctx.hdc,
            rect,
            (8.0 * ctx.scale).round() as i32,
            ctx.palette.card_bg,
            ctx.palette.card_border,
        );
        let pad = (10.0 * ctx.scale).round() as i32;
        let left = rect.left + pad;
        let right = rect.right - pad;
        let top = rect.top + (7.0 * ctx.scale).round() as i32;
        let title_h = (18.0 * ctx.scale).round() as i32;

        draw_text(
            ctx.hdc,
            title,
            RECT {
                left,
                top,
                right: right - (60.0 * ctx.scale).round() as i32,
                bottom: top + title_h,
            },
            ctx.font_label,
            ctx.palette.text_primary,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        draw_text(
            ctx.hdc,
            value_text,
            RECT {
                left: right - (65.0 * ctx.scale).round() as i32,
                top,
                right,
                bottom: top + title_h,
            },
            ctx.font_label,
            ctx.palette.load_color(percent),
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );

        let bar_top = top + title_h + (5.0 * ctx.scale).round() as i32;
        let bar_h = (6.0 * ctx.scale).round() as i32;
        draw_progress_bar(
            ctx.hdc,
            RECT {
                left,
                top: bar_top,
                right,
                bottom: bar_top + bar_h,
            },
            percent,
            ctx.palette,
        );

        draw_text(
            ctx.hdc,
            subtitle,
            RECT {
                left,
                top: bar_top + bar_h + (5.0 * ctx.scale).round() as i32,
                right,
                bottom: rect.bottom - (5.0 * ctx.scale).round() as i32,
            },
            ctx.font_sub,
            ctx.palette.text_secondary,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
    }
}

unsafe fn draw_simple_card(
    ctx: &CardDrawCtx<'_>,
    rect: RECT,
    title: &str,
    value_text: &str,
    subtitle: &str,
) {
    unsafe {
        draw_rounded_box(
            ctx.hdc,
            rect,
            (8.0 * ctx.scale).round() as i32,
            ctx.palette.card_bg,
            ctx.palette.card_border,
        );
        let pad = (10.0 * ctx.scale).round() as i32;
        let left = rect.left + pad;
        let right = rect.right - pad;
        let top = rect.top + (6.0 * ctx.scale).round() as i32;
        let title_h = (18.0 * ctx.scale).round() as i32;

        draw_text(
            ctx.hdc,
            title,
            RECT {
                left,
                top,
                right: right - (90.0 * ctx.scale).round() as i32,
                bottom: top + title_h,
            },
            ctx.font_label,
            ctx.palette.text_primary,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        draw_text(
            ctx.hdc,
            value_text,
            RECT {
                left: right - (120.0 * ctx.scale).round() as i32,
                top,
                right,
                bottom: top + title_h,
            },
            ctx.font_label,
            ctx.palette.accent_normal,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        draw_text(
            ctx.hdc,
            subtitle,
            RECT {
                left,
                top: top + title_h + (2.0 * ctx.scale).round() as i32,
                right,
                bottom: rect.bottom - (4.0 * ctx.scale).round() as i32,
            },
            ctx.font_sub,
            ctx.palette.text_secondary,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
    }
}
