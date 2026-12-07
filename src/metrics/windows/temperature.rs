use crate::metrics::windows::pdh::{PdhCounter, PdhQuery};
use crate::metrics::TemperatureInfo;

const KELVIN_TO_CELSIUS_OFFSET: f32 = 273.15;
const MIN_VALID_CELSIUS: f32 = -50.0;
const MAX_VALID_CELSIUS: f32 = 150.0;
const REFRESH_TICKS: u32 = 30;

struct PdhTempCounters {
    query: PdhQuery,
    counter: PdhCounter,
}

impl PdhTempCounters {
    fn try_new() -> Option<Self> {
        let query = PdhQuery::open()?;
        let counter = query.add_english_counter("\\Thermal Zone Information(*)\\Temperature")?;
        query.collect();
        Some(Self { query, counter })
    }

    fn read_kelvin_values(&self) -> Vec<f32> {
        if !self.query.collect() {
            return Vec::new();
        }
        PdhQuery::read_double_array(self.counter)
            .into_iter()
            .map(|v| v as f32)
            .collect()
    }
}

pub struct TemperatureCollector {
    counters: Option<PdhTempCounters>,
    info: Option<TemperatureInfo>,
    ticks_since_refresh: u32,
}

impl TemperatureCollector {
    pub fn new() -> Self {
        let mut c = Self {
            counters: PdhTempCounters::try_new(),
            info: None,
            ticks_since_refresh: 0,
        };
        c.update();
        c
    }

    pub fn update(&mut self) {
        self.ticks_since_refresh += 1;
        if self.ticks_since_refresh >= REFRESH_TICKS {
            self.ticks_since_refresh = 0;
            self.counters = PdhTempCounters::try_new();
        }

        let Some(ref counters) = self.counters else {
            self.info = None;
            return;
        };

        let mut celsius_values = Vec::new();
        for kelvin in counters.read_kelvin_values() {
            if kelvin <= 0.0 {
                continue;
            }
            let c = kelvin - KELVIN_TO_CELSIUS_OFFSET;
            if (MIN_VALID_CELSIUS..=MAX_VALID_CELSIUS).contains(&c) {
                celsius_values.push(c);
            }
        }

        if celsius_values.is_empty() {
            self.info = None;
        } else {
            let sum: f32 = celsius_values.iter().copied().sum();
            let avg = sum / celsius_values.len() as f32;
            let max = celsius_values
                .into_iter()
                .fold(f32::NEG_INFINITY, f32::max);
            self.info = Some(TemperatureInfo {
                average_celsius: avg,
                maximum_celsius: max,
            });
        }
    }

    pub fn get(&self) -> Option<TemperatureInfo> {
        self.info
    }
}
