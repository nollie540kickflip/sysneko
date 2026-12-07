//! Platform-independent system metric snapshots and rolling-average buffers.

#[cfg(windows)]
pub mod windows;

use std::collections::VecDeque;

use crate::format::{format_bytes, format_speed, format_temperature};

/// Aggregated CPU usage percentages (`0.0..=100.0`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CpuInfo {
    pub total: f32,
    pub user: f32,
    pub kernel: f32,
    pub idle: f32,
}

/// Aggregated 3D GPU engine utilization percentages (`0.0..=100.0`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GpuInfo {
    pub average: f32,
    pub maximum: f32,
}

/// Physical memory usage statistics in bytes and percentage load.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MemoryInfo {
    pub load_percent: u32,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
}

/// Thermal zone temperature statistics in degrees Celsius.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TemperatureInfo {
    pub average_celsius: f32,
    pub maximum_celsius: f32,
}

/// Fixed-drive storage usage statistics.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StorageInfo {
    pub drive_letter: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub used_percent: f32,
}

/// Aggregate network throughput in bytes per second across active physical adapters.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct NetworkInfo {
    pub sent_bytes_per_sec: f64,
    pub received_bytes_per_sec: f64,
}

/// Point-in-time snapshot of all collected system metrics.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SystemSnapshot {
    pub cpu: CpuInfo,
    pub gpu: Option<GpuInfo>,
    pub memory: MemoryInfo,
    pub temperature: Option<TemperatureInfo>,
    pub storage: Vec<StorageInfo>,
    pub network: Option<NetworkInfo>,
}

impl SystemSnapshot {
    /// Returns a concise summary suitable for Windows `NOTIFYICONDATAW.szTip` (max 127 chars).
    pub fn tooltip_text(&self) -> String {
        let mut lines = Vec::with_capacity(4);
        lines.push(format!("CPU: {:.1}%", self.cpu.total));
        if let Some(gpu) = self.gpu {
            lines.push(format!("GPU: {:.1}%", gpu.maximum));
        }
        lines.push(format!(
            "RAM: {}% ({}/{})",
            self.memory.load_percent,
            format_bytes(self.memory.used_bytes),
            format_bytes(self.memory.total_bytes),
        ));
        if let Some(temp) = self.temperature {
            lines.push(format!("Temp: {}", format_temperature(temp.maximum_celsius)));
        } else if let Some(net) = self.network {
            lines.push(format!(
                "Net: ↑{} ↓{}",
                format_speed(net.sent_bytes_per_sec),
                format_speed(net.received_bytes_per_sec),
            ));
        }

        let joined = lines.join("\n");
        truncate_chars(&joined, 127)
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    match s.char_indices().nth(max_chars) {
        Some((byte_idx, _)) => s[..byte_idx].to_string(),
        None => s.to_string(),
    }
}

/// Fixed-capacity ring buffer computing the rolling arithmetic mean of [`CpuInfo`] samples.
#[derive(Debug, Clone)]
pub struct RollingCpuBuffer {
    samples: VecDeque<CpuInfo>,
    capacity: usize,
}

impl RollingCpuBuffer {
    pub fn new(capacity: usize) -> Self {
        Self {
            samples: VecDeque::with_capacity(capacity),
            capacity: capacity.max(1),
        }
    }

    pub fn push(&mut self, sample: CpuInfo) {
        if self.samples.len() >= self.capacity {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }

    pub fn average(&self) -> CpuInfo {
        if self.samples.is_empty() {
            return CpuInfo::default();
        }
        let n = self.samples.len() as f32;
        let (mut total, mut user, mut kernel, mut idle) = (0.0, 0.0, 0.0, 0.0);
        for s in &self.samples {
            total += s.total;
            user += s.user;
            kernel += s.kernel;
            idle += s.idle;
        }
        CpuInfo {
            total: total / n,
            user: user / n,
            kernel: kernel / n,
            idle: idle / n,
        }
    }
}

/// Fixed-capacity ring buffer aggregating [`GpuInfo`] samples (rolling mean of averages, peak of maximums).
#[derive(Debug, Clone)]
pub struct RollingGpuBuffer {
    samples: VecDeque<GpuInfo>,
    capacity: usize,
}

impl RollingGpuBuffer {
    pub fn new(capacity: usize) -> Self {
        Self {
            samples: VecDeque::with_capacity(capacity),
            capacity: capacity.max(1),
        }
    }

    pub fn push(&mut self, sample: GpuInfo) {
        if self.samples.len() >= self.capacity {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }

    pub fn summary(&self) -> Option<GpuInfo> {
        if self.samples.is_empty() {
            return None;
        }
        let n = self.samples.len() as f32;
        let avg = self.samples.iter().map(|s| s.average).sum::<f32>() / n;
        let max = self
            .samples
            .iter()
            .map(|s| s.maximum)
            .fold(0.0_f32, f32::max);
        Some(GpuInfo {
            average: avg,
            maximum: max,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    mod rolling_cpu_buffer {
        use super::*;

        #[test]
        fn returns_default_when_empty() {
            let buf = RollingCpuBuffer::new(3);
            assert_eq!(buf.average(), CpuInfo::default());
        }

        #[test]
        fn evicts_oldest_sample_when_capacity_exceeded() {
            let mut buf = RollingCpuBuffer::new(2);
            buf.push(CpuInfo { total: 10.0, user: 6.0, kernel: 4.0, idle: 90.0 });
            buf.push(CpuInfo { total: 30.0, user: 20.0, kernel: 10.0, idle: 70.0 });
            buf.push(CpuInfo { total: 50.0, user: 30.0, kernel: 20.0, idle: 50.0 });

            let avg = buf.average();
            assert!((avg.total - 40.0).abs() < 0.01);
        }
    }

    mod rolling_gpu_buffer {
        use super::*;

        #[test]
        fn returns_none_when_empty() {
            let buf = RollingGpuBuffer::new(2);
            assert_eq!(buf.summary(), None);
        }

        #[test]
        fn averages_mean_and_takes_peak_maximum() {
            let mut buf = RollingGpuBuffer::new(2);
            buf.push(GpuInfo { average: 10.0, maximum: 50.0 });
            buf.push(GpuInfo { average: 30.0, maximum: 80.0 });

            let summary = buf.summary().expect("buffer contains samples");
            assert!((summary.average - 20.0).abs() < 0.01);
            assert!((summary.maximum - 80.0).abs() < 0.01);
        }
    }

    mod tooltip_text {
        use super::*;

        #[test]
        fn includes_all_available_primary_metrics_within_127_chars() {
            let snapshot = SystemSnapshot {
                cpu: CpuInfo { total: 45.2, user: 30.0, kernel: 15.2, idle: 54.8 },
                gpu: Some(GpuInfo { average: 12.0, maximum: 35.5 }),
                memory: MemoryInfo {
                    load_percent: 62,
                    total_bytes: 16 * 1024 * 1024 * 1024,
                    used_bytes: 10 * 1024 * 1024 * 1024,
                    available_bytes: 6 * 1024 * 1024 * 1024,
                },
                temperature: Some(TemperatureInfo {
                    average_celsius: 48.0,
                    maximum_celsius: 55.5,
                }),
                storage: vec![],
                network: None,
            };

            let tip = snapshot.tooltip_text();
            assert!(tip.chars().count() <= 127);
            assert!(tip.contains("CPU: 45.2%"));
            assert!(tip.contains("GPU: 35.5%"));
            assert!(tip.contains("RAM: 62%"));
            assert!(tip.contains("55.5 °C"));
        }

        #[test]
        fn truncates_multibyte_text_safely_at_char_boundary() {
            let long = "あ".repeat(200);
            let truncated = truncate_chars(&long, 127);
            assert_eq!(truncated.chars().count(), 127);
        }
    }
}
