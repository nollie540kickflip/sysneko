use std::time::Instant;

use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;

use crate::metrics::NetworkInfo;

const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;
const IF_TYPE_TUNNEL: u32 = 131;

pub struct NetworkCollector {
    last_sent: u64,
    last_received: u64,
    last_update: Option<Instant>,
    info: Option<NetworkInfo>,
}

impl NetworkCollector {
    pub fn new() -> Self {
        let mut c = Self {
            last_sent: 0,
            last_received: 0,
            last_update: None,
            info: None,
        };
        c.update();
        c
    }

    fn read_totals() -> Option<(u64, u64)> {
        let mut table_ptr: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        let err = unsafe { GetIfTable2(&mut table_ptr) };
        if err.is_err() || table_ptr.is_null() {
            return None;
        }

        let mut total_sent: u64 = 0;
        let mut total_received: u64 = 0;
        let mut found_any = false;

        // SAFETY: `GetIfTable2` succeeded and returned a non-null `MIB_IF_TABLE2` whose `Table`
        // flexible array contains `NumEntries` initialized `MIB_IF_ROW2` elements. We free the
        // table with `FreeMibTable` before returning.
        unsafe {
            let count = (*table_ptr).NumEntries as usize;
            let rows_ptr = (*table_ptr).Table.as_ptr();
            let rows = std::slice::from_raw_parts(rows_ptr, count);

            for row in rows {
                if row.OperStatus != IfOperStatusUp {
                    continue;
                }
                if row.Type == IF_TYPE_SOFTWARE_LOOPBACK || row.Type == IF_TYPE_TUNNEL {
                    continue;
                }

                let desc_len = row
                    .Description
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(row.Description.len());
                let desc = String::from_utf16_lossy(&row.Description[..desc_len]).to_lowercase();
                if desc.contains("vpn")
                    || desc.contains("tap")
                    || desc.contains("virtual")
                    || desc.contains("tun")
                    || desc.contains("loopback")
                {
                    continue;
                }

                found_any = true;
                total_sent = total_sent.saturating_add(row.OutOctets);
                total_received = total_received.saturating_add(row.InOctets);
            }

            FreeMibTable(table_ptr as *const std::ffi::c_void);
        }

        if found_any {
            Some((total_sent, total_received))
        } else {
            None
        }
    }

    pub fn update(&mut self) {
        let Some((sent, received)) = Self::read_totals() else {
            self.info = None;
            return;
        };

        let now = Instant::now();
        if let Some(prev_time) = self.last_update {
            let elapsed = now.duration_since(prev_time).as_secs_f64();
            if elapsed > 0.0 {
                let sent_speed = sent.saturating_sub(self.last_sent) as f64 / elapsed;
                let recv_speed = received.saturating_sub(self.last_received) as f64 / elapsed;
                self.info = Some(NetworkInfo {
                    sent_bytes_per_sec: sent_speed,
                    received_bytes_per_sec: recv_speed,
                });
            }
        }

        self.last_sent = sent;
        self.last_received = received;
        self.last_update = Some(now);
    }

    pub fn get(&self) -> Option<NetworkInfo> {
        self.info
    }
}
