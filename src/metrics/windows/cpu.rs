use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Threading::GetSystemTimes;

use crate::metrics::windows::pdh::{PdhCounter, PdhQuery};
use crate::metrics::{CpuInfo, RollingCpuBuffer};

struct PdhCpuCounters {
    query: PdhQuery,
    total: PdhCounter,
    user: PdhCounter,
    kernel: PdhCounter,
}

impl PdhCpuCounters {
    fn try_new() -> Option<Self> {
        Self::try_category("Processor Information").or_else(|| Self::try_category("Processor"))
    }

    fn try_category(category: &str) -> Option<Self> {
        let query = PdhQuery::open()?;
        let total = query.add_english_counter(&format!("\\{category}(_Total)\\% Processor Time"))?;
        let user = query.add_english_counter(&format!("\\{category}(_Total)\\% User Time"))?;
        let kernel =
            query.add_english_counter(&format!("\\{category}(_Total)\\% Privileged Time"))?;
        // Prime first sample
        query.collect();
        Some(Self {
            query,
            total,
            user,
            kernel,
        })
    }

    fn sample(&self) -> Option<CpuInfo> {
        if !self.query.collect() {
            return None;
        }
        let total = (PdhQuery::read_double(self.total)? as f32).clamp(0.0, 100.0);
        let user = (PdhQuery::read_double(self.user).unwrap_or(0.0) as f32).clamp(0.0, 100.0);
        let kernel = (PdhQuery::read_double(self.kernel).unwrap_or(0.0) as f32).clamp(0.0, 100.0);
        let idle = (100.0 - user - kernel).max(0.0);
        Some(CpuInfo {
            total,
            user,
            kernel,
            idle,
        })
    }
}

struct SystemTimesFallback {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    initialized: bool,
}

impl SystemTimesFallback {
    fn new() -> Self {
        let mut s = Self {
            prev_idle: 0,
            prev_kernel: 0,
            prev_user: 0,
            initialized: false,
        };
        let _ = s.sample();
        s
    }

    fn filetime_to_u64(ft: FILETIME) -> u64 {
        ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
    }

    fn sample(&mut self) -> Option<CpuInfo> {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        unsafe {
            GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).ok()?;
        }

        let idle_u = Self::filetime_to_u64(idle);
        let kernel_u = Self::filetime_to_u64(kernel);
        let user_u = Self::filetime_to_u64(user);

        if !self.initialized {
            self.prev_idle = idle_u;
            self.prev_kernel = kernel_u;
            self.prev_user = user_u;
            self.initialized = true;
            return None;
        }

        let d_idle = idle_u.saturating_sub(self.prev_idle);
        let d_kernel_total = kernel_u.saturating_sub(self.prev_kernel);
        let d_user = user_u.saturating_sub(self.prev_user);

        self.prev_idle = idle_u;
        self.prev_kernel = kernel_u;
        self.prev_user = user_u;

        // Note: Win32 kernel time includes idle time
        let d_kernel = d_kernel_total.saturating_sub(d_idle);
        let d_total = d_kernel_total.saturating_add(d_user);
        if d_total == 0 {
            return None;
        }

        let total_f = d_total as f32;
        let user_pct = (d_user as f32 / total_f * 100.0).clamp(0.0, 100.0);
        let kernel_pct = (d_kernel as f32 / total_f * 100.0).clamp(0.0, 100.0);
        let idle_pct = (d_idle as f32 / total_f * 100.0).clamp(0.0, 100.0);
        let busy_pct = (user_pct + kernel_pct).clamp(0.0, 100.0);

        Some(CpuInfo {
            total: busy_pct,
            user: user_pct,
            kernel: kernel_pct,
            idle: idle_pct,
        })
    }
}

pub struct CpuCollector {
    pdh: Option<PdhCpuCounters>,
    fallback: SystemTimesFallback,
    buffer: RollingCpuBuffer,
}

impl CpuCollector {
    pub fn new() -> Self {
        Self {
            pdh: PdhCpuCounters::try_new(),
            fallback: SystemTimesFallback::new(),
            buffer: RollingCpuBuffer::new(5),
        }
    }

    pub fn update(&mut self) {
        let sample = self
            .pdh
            .as_ref()
            .and_then(PdhCpuCounters::sample)
            .or_else(|| self.fallback.sample());

        if let Some(info) = sample {
            self.buffer.push(info);
        }
    }

    pub fn get(&self) -> CpuInfo {
        self.buffer.average()
    }
}
