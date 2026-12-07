use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

use crate::metrics::MemoryInfo;

pub struct MemoryCollector {
    info: MemoryInfo,
}

impl MemoryCollector {
    pub fn new() -> Self {
        let mut c = Self {
            info: MemoryInfo::default(),
        };
        c.update();
        c
    }

    pub fn update(&mut self) {
        let mut status = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };

        let ok = unsafe { GlobalMemoryStatusEx(&mut status).is_ok() };
        if ok {
            let total = status.ullTotalPhys;
            let available = status.ullAvailPhys;
            let used = total.saturating_sub(available);
            self.info = MemoryInfo {
                load_percent: status.dwMemoryLoad,
                total_bytes: total,
                used_bytes: used,
                available_bytes: available,
            };
        }
    }

    pub fn get(&self) -> MemoryInfo {
        self.info
    }
}
