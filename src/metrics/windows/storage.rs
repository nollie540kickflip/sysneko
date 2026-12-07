use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives,
};

use crate::metrics::StorageInfo;

const DRIVE_FIXED: u32 = 3;

pub struct StorageCollector {
    drives: Vec<StorageInfo>,
}

impl StorageCollector {
    pub fn new() -> Self {
        let mut c = Self { drives: Vec::new() };
        c.update();
        c
    }

    pub fn update(&mut self) {
        self.drives.clear();
        let mask = unsafe { GetLogicalDrives() };
        if mask == 0 {
            return;
        }

        for bit in 0..26u32 {
            if (mask & (1 << bit)) == 0 {
                continue;
            }
            let letter = (b'A' + bit as u8) as char;
            let root = format!("{letter}:\\");
            let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();

            let drive_type = unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) };
            if drive_type != DRIVE_FIXED {
                continue;
            }

            let mut free_to_caller: u64 = 0;
            let mut total_bytes: u64 = 0;
            let mut total_free: u64 = 0;

            let ok = unsafe {
                GetDiskFreeSpaceExW(
                    PCWSTR(wide.as_ptr()),
                    Some(&mut free_to_caller),
                    Some(&mut total_bytes),
                    Some(&mut total_free),
                )
                .is_ok()
            };

            if ok && total_bytes > 0 {
                let used_bytes = total_bytes.saturating_sub(free_to_caller);
                let used_percent = ((used_bytes as f64 / total_bytes as f64) * 100.0) as f32;
                self.drives.push(StorageInfo {
                    drive_letter: format!("{letter}:"),
                    total_bytes,
                    used_bytes,
                    available_bytes: free_to_caller,
                    used_percent: used_percent.clamp(0.0, 100.0),
                });
            }
        }
    }

    pub fn get(&self) -> Vec<StorageInfo> {
        self.drives.clone()
    }
}
