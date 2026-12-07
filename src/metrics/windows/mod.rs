mod cpu;
mod gpu;
mod memory;
mod network;
mod pdh;
mod storage;
mod temperature;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::metrics::SystemSnapshot;

use self::cpu::CpuCollector;
use self::gpu::GpuCollector;
use self::memory::MemoryCollector;
use self::network::NetworkCollector;
use self::storage::StorageCollector;
use self::temperature::TemperatureCollector;

pub struct CollectorHandle {
    stop_flag: Arc<AtomicBool>,
    join_handle: Option<JoinHandle<()>>,
}

impl CollectorHandle {
    pub fn start(
        snapshot: Arc<Mutex<SystemSnapshot>>,
        notify_hwnd: HWND,
        notify_msg: u32,
    ) -> Self {
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_clone = Arc::clone(&stop_flag);
        // Send HWND as raw usize across thread boundary
        let hwnd_raw = notify_hwnd.0 as usize;

        let join_handle = thread::spawn(move || {
            let mut cpu = CpuCollector::new();
            let mut gpu = GpuCollector::new();
            let mut memory = MemoryCollector::new();
            let mut temperature = TemperatureCollector::new();
            let mut storage = StorageCollector::new();
            let mut network = NetworkCollector::new();

            let mut tick: u32 = 0;

            while !stop_clone.load(Ordering::Relaxed) {
                cpu.update();
                gpu.update();
                memory.update();
                network.update();

                if tick.is_multiple_of(2) {
                    temperature.update();
                }
                if tick.is_multiple_of(5) {
                    storage.update();
                }
                tick = tick.wrapping_add(1);

                let current = SystemSnapshot {
                    cpu: cpu.get(),
                    gpu: gpu.get(),
                    memory: memory.get(),
                    temperature: temperature.get(),
                    storage: storage.get().to_vec(),
                    network: network.get(),
                };

                if let Ok(mut guard) = snapshot.lock() {
                    *guard = current;
                }

                // SAFETY: `hwnd_raw` originates from a live Win32 window created on the UI thread.
                // `PostMessageW` is thread-safe and safely fails if the window is already destroyed.
                unsafe {
                    let target = HWND(hwnd_raw as *mut std::ffi::c_void);
                    let _ = PostMessageW(target, notify_msg, WPARAM(0), LPARAM(0));
                }

                // Sleep 1s in small chunks so shutdown is responsive
                for _ in 0..10 {
                    if stop_clone.load(Ordering::Relaxed) {
                        break;
                    }
                    thread::sleep(Duration::from_millis(100));
                }
            }
        });

        Self {
            stop_flag,
            join_handle: Some(join_handle),
        }
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(handle) = self.join_handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for CollectorHandle {
    fn drop(&mut self) {
        self.stop();
    }
}
