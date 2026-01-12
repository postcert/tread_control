//! Native BLE implementation using btleplug.

mod adapter;
mod client;
mod scanner;

pub use client::NativeClient;
pub use scanner::NativeScanner;

use tread_ble_trait::{BleError, TreadmillController};

/// Create a native treadmill controller.
pub async fn create_controller() -> Result<TreadmillController<NativeClient>, BleError> {
    let adapter = adapter::get_adapter().await?;
    let client = NativeClient::new(adapter);
    Ok(TreadmillController::new(client))
}

/// Create a native scanner.
pub async fn create_scanner() -> Result<NativeScanner, BleError> {
    let adapter = adapter::get_adapter().await?;
    Ok(NativeScanner::new(adapter))
}
