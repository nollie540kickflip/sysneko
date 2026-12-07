//! Core platform-independent modules for the `pcinfo` Windows system status widget.
//!
//! Includes metric data models, rolling-average buffers, human-readable formatters,
//! Windows Light/Dark theme palettes, and pure-Rust RGBA tray icon renderers.

pub mod format;
pub mod icon;
pub mod metrics;
pub mod theme;
