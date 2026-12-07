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

    fn read_summary(&self) -> Option<TemperatureInfo> {
        if !self.query.collect() {
            return None;
        }
        let mut count: usize = 0;
        let mut sum: f32 = 0.0;
        let mut maximum: f32 = f32::NEG_INFINITY;

        for raw_kelvin in PdhQuery::read_double_array(self.counter) {
            let kelvin = raw_kelvin as f32;
            if kelvin <= 0.0 {
                continue;
            }
            let celsius = kelvin - KELVIN_TO_CELSIUS_OFFSET;
            if (MIN_VALID_CELSIUS..=MAX_VALID_CELSIUS).contains(&celsius) {
                sum += celsius;
                maximum = maximum.max(celsius);
                count += 1;
            }
        }

        if count == 0 {
            None
        } else {
            Some(TemperatureInfo {
                average_celsius: sum / count as f32,
                maximum_celsius: maximum,
            })
        }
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

        self.info = self
            .counters
            .as_ref()
            .and_then(PdhTempCounters::read_summary);
    }

    pub fn get(&self) -> Option<TemperatureInfo> {
        self.info
    }
}
