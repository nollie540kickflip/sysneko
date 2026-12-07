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

    fn read_summary(&self) -> Option<GpuInfo> {
        if !self.query.collect() {
            return None;
        }
        let mut count: usize = 0;
        let mut sum: f32 = 0.0;
        let mut maximum: f32 = 0.0;

        for raw in PdhQuery::read_double_array(self.counter) {
            let clamped = (raw as f32).clamp(0.0, 100.0);
            sum += clamped;
            maximum = maximum.max(clamped);
            count += 1;
        }

        if count == 0 {
            None
        } else {
            Some(GpuInfo {
                average: (sum / count as f32).clamp(0.0, 100.0),
                maximum,
            })
        }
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

        if let Some(info) = counters.read_summary() {
            self.buffer.push(info);
        }
    }

    pub fn get(&self) -> Option<GpuInfo> {
        self.buffer.summary()
    }
}
