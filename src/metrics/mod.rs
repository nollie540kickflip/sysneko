#[cfg(windows)]
pub mod windows;

use std::collections::VecDeque;

use crate::format::{format_bytes, format_speed, format_temperature};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CpuInfo {
    pub total: f32,
    pub user: f32,
    pub kernel: f32,
    pub idle: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GpuInfo {
    pub average: f32,
    pub maximum: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MemoryInfo {
    pub load_percent: u32,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TemperatureInfo {
    pub average_celsius: f32,
    pub maximum_celsius: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StorageInfo {
    pub drive_letter: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub used_percent: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct NetworkInfo {
    pub sent_bytes_per_sec: f64,
    pub received_bytes_per_sec: f64,
}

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
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        s.chars().take(max_chars).collect()
    }
}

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

    #[test]
    fn test_rolling_cpu_buffer() {
        let mut buf = RollingCpuBuffer::new(3);
        assert_eq!(buf.average(), CpuInfo::default());

        buf.push(CpuInfo { total: 10.0, user: 6.0, kernel: 4.0, idle: 90.0 });
        buf.push(CpuInfo { total: 20.0, user: 12.0, kernel: 8.0, idle: 80.0 });
        buf.push(CpuInfo { total: 30.0, user: 18.0, kernel: 12.0, idle: 70.0 });
        let avg = buf.average();
        assert!((avg.total - 20.0).abs() < 0.01);
        assert!((avg.idle - 80.0).abs() < 0.01);

        // Pushing a 4th drops the first (10.0)
        buf.push(CpuInfo { total: 40.0, user: 24.0, kernel: 16.0, idle: 60.0 });
        let avg2 = buf.average();
        assert!((avg2.total - 30.0).abs() < 0.01);
    }

    #[test]
    fn test_rolling_gpu_buffer() {
        let mut buf = RollingGpuBuffer::new(2);
        assert_eq!(buf.summary(), None);

        buf.push(GpuInfo { average: 10.0, maximum: 50.0 });
        buf.push(GpuInfo { average: 30.0, maximum: 80.0 });
        let s = buf.summary().unwrap();
        assert!((s.average - 20.0).abs() < 0.01);
        assert!((s.maximum - 80.0).abs() < 0.01);
    }

    #[test]
    fn test_tooltip_text_length_and_content() {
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
}
