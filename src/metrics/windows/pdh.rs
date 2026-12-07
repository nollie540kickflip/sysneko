use windows::core::PCWSTR;
use windows::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE,
    PDH_MORE_DATA, PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData,
    PdhGetFormattedCounterArrayW, PdhGetFormattedCounterValue, PdhOpenQueryW,
};

const PDH_OK: u32 = 0;

pub type PdhCounter = isize;

pub struct PdhQuery {
    handle: isize,
}

impl PdhQuery {
    pub fn open() -> Option<Self> {
        let mut handle: isize = 0;
        let status = unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut handle) };
        if status == PDH_OK {
            Some(Self { handle })
        } else {
            None
        }
    }

    pub fn add_english_counter(&self, path: &str) -> Option<PdhCounter> {
        let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        let mut counter: isize = 0;
        let status = unsafe {
            PdhAddEnglishCounterW(self.handle, PCWSTR(wide.as_ptr()), 0, &mut counter)
        };
        if status == PDH_OK {
            Some(counter)
        } else {
            None
        }
    }

    pub fn collect(&self) -> bool {
        unsafe { PdhCollectQueryData(self.handle) == PDH_OK }
    }

    pub fn read_double(counter: PdhCounter) -> Option<f64> {
        let mut value = PDH_FMT_COUNTERVALUE::default();
        let status = unsafe {
            PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE, None, &mut value)
        };
        if status == PDH_OK {
            let v = unsafe { value.Anonymous.doubleValue };
            if v.is_finite() { Some(v) } else { None }
        } else {
            None
        }
    }

    pub fn read_double_array(counter: PdhCounter) -> Vec<f64> {
        let mut buffer_size: u32 = 0;
        let mut item_count: u32 = 0;

        let status = unsafe {
            PdhGetFormattedCounterArrayW(
                counter,
                PDH_FMT_DOUBLE,
                &mut buffer_size,
                &mut item_count,
                None,
            )
        };

        if status != PDH_MORE_DATA || buffer_size == 0 || item_count == 0 {
            return Vec::new();
        }

        // Allocate byte buffer aligned to PDH_FMT_COUNTERVALUE_ITEM_W
        let elem_size = std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        let alloc_len = (buffer_size as usize).div_ceil(elem_size);
        let mut items: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> = vec![Default::default(); alloc_len];

        let status = unsafe {
            PdhGetFormattedCounterArrayW(
                counter,
                PDH_FMT_DOUBLE,
                &mut buffer_size,
                &mut item_count,
                Some(items.as_mut_ptr()),
            )
        };

        if status != PDH_OK {
            return Vec::new();
        }

        let count = (item_count as usize).min(items.len());
        let mut result = Vec::with_capacity(count);
        for item in &items[..count] {
            if item.FmtValue.CStatus == PDH_OK {
                let v = unsafe { item.FmtValue.Anonymous.doubleValue };
                if v.is_finite() {
                    result.push(v);
                }
            }
        }
        result
    }
}

impl Drop for PdhQuery {
    fn drop(&mut self) {
        if self.handle != 0 {
            unsafe {
                let _ = PdhCloseQuery(self.handle);
            }
        }
    }
}
