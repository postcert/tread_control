//! Treadmill BLE protocol implementation.
//!
//! This crate provides the core protocol types and functions for communicating
//! with the treadmill over BLE. It is `no_std` compatible for WASM builds.

#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

pub mod checksum;
pub mod commands;
pub mod notifications;
pub mod types;

pub use commands::Command;
pub use notifications::Notification;
pub use types::{ProtocolError, Speed, TreadmillState};

/// BLE UUIDs for the treadmill service.
pub mod uuids {
    pub const SERVICE: &str = "0000fff0-0000-1000-8000-00805f9b34fb";
    pub const NOTIFY_CHAR: &str = "0000fff1-0000-1000-8000-00805f9b34fb";
    pub const WRITE_CHAR: &str = "0000fff2-0000-1000-8000-00805f9b34fb";
}
