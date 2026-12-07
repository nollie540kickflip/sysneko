#![cfg_attr(windows, windows_subsystem = "windows")]

mod format;
mod icon;
mod metrics;
mod theme;
#[cfg(windows)]
mod ui;

#[cfg(windows)]
fn main() {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
    use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex};
    use windows::Win32::UI::HiDpi::{
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
    };

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let mutex_name: Vec<u16> = "_PCINFO_WIDGET_MUTEX\0".encode_utf16().collect();
    let mutex_handle = unsafe { CreateMutexW(None, true, PCWSTR(mutex_name.as_ptr())) };
    let Ok(handle) = mutex_handle else {
        return;
    };

    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe {
            let _ = CloseHandle(handle);
        }
        return;
    }

    let _ = ui::widget::run_app();

    unsafe {
        let _ = ReleaseMutex(handle);
        let _ = CloseHandle(handle);
    }
}

#[cfg(not(windows))]
fn main() {
    println!("pcinfo is a Windows system tray status widget.");
    println!("Build for Windows with: cargo build --release --target x86_64-pc-windows-gnu");
}
