use crate::metrics::windows::pdh::{PdhCounter, PdhQuery};
use crate::metrics::{GpuInfo, RollingGpuBuffer};

const REFRESH_TICKS: u32 = 30;

struct PdhGpuCounters {
    query: PdhQuery,
    counter: PdhCounter,
}

impl PdhGpuCounters {
    fn try_new() -> Option<Self> {
        let query = PdhQuery::open()?;
        let counter =
            query.add_english_counter("\\GPU Engine(*engtype_3D*)\\Utilization Percentage")?;
        query.collect();
        Some(Self { query, counter })
    }

    fn read_values(&self) -> Vec<f32> {
        if !self.query.collect() {
            return Vec::new();
        }
        PdhQuery::read_double_array(self.counter)
            .into_iter()
            .map(|v| (v as f32).clamp(0.0, 100.0))
            .collect()
    }
}

pub struct GpuCollector {
    counters: Option<PdhGpuCounters>,
    buffer: RollingGpuBuffer,
    ticks_since_refresh: u32,
}

impl GpuCollector {
    pub fn new() -> Self {
        Self {
            counters: PdhGpuCounters::try_new(),
            buffer: RollingGpuBuffer::new(5),
            ticks_since_refresh: 0,
        }
    }

    pub fn update(&mut self) {
        self.ticks_since_refresh += 1;
        if self.ticks_since_refresh >= REFRESH_TICKS {
            self.ticks_since_refresh = 0;
            self.counters = PdhGpuCounters::try_new();
            return;
        }

        let Some(ref counters) = self.counters else {
            return;
        };

        let values = counters.read_values();
        if values.is_empty() {
            return;
        }

        let sum: f32 = values.iter().copied().sum();
        let average = (sum / values.len() as f32).clamp(0.0, 100.0);
        let maximum = values.into_iter().fold(0.0_f32, f32::max).clamp(0.0, 100.0);

        self.buffer.push(GpuInfo { average, maximum });
    }

    pub fn get(&self) -> Option<GpuInfo> {
        self.buffer.summary()
    }
}
