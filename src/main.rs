#![cfg_attr(windows, windows_subsystem = "windows")]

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

    // SAFETY: Process-wide DPI awareness call with a valid Win32 pseudo-handle constant.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let mutex_name: Vec<u16> = "_SYSNEKO_WIDGET_MUTEX\0".encode_utf16().collect();
    // SAFETY: `mutex_name` is a valid NUL-terminated UTF-16 string living across the call.
    let mutex_handle = unsafe { CreateMutexW(None, true, PCWSTR(mutex_name.as_ptr())) };
    let Ok(handle) = mutex_handle else {
        return;
    };

    // SAFETY: `GetLastError` reads the calling thread's last error code immediately after `CreateMutexW`.
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        // SAFETY: `handle` is a valid mutex handle returned by `CreateMutexW`.
        unsafe {
            let _ = CloseHandle(handle);
        }
        return;
    }

    let _ = ui::widget::run_app();

    // SAFETY: We own the mutex (`bInitialOwner = true`) and release/close it once on exit.
    unsafe {
        let _ = ReleaseMutex(handle);
        let _ = CloseHandle(handle);
    }
}

#[cfg(not(windows))]
fn main() {
    println!("sysneko is a Windows system tray status widget.");
    println!("Build for Windows with: cargo build --release --target x86_64-pc-windows-gnu");
}
