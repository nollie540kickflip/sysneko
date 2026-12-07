pub mod tray;
pub mod widget;

use windows::Win32::UI::WindowsAndMessaging::WM_APP;

pub const WM_APP_TRAY_EVENT: u32 = WM_APP + 1;
pub const WM_APP_METRICS_UPDATED: u32 = WM_APP + 2;

pub const TIMER_ANIMATION: usize = 1;

pub const CMD_TOGGLE_WIDGET: usize = 1001;
pub const CMD_TOGGLE_PIN: usize = 1002;
pub const CMD_EXIT: usize = 1003;
pub const CMD_TOGGLE_ICON_STYLE: usize = 1004;
