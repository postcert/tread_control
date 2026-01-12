//! BLE adapter management.

use btleplug::api::Manager as _;
use btleplug::platform::{Adapter, Manager};
use tread_ble_trait::BleError;

/// Get the default BLE adapter.
pub async fn get_adapter() -> Result<Adapter, BleError> {
    let manager = Manager::new()
        .await
        .map_err(|e| BleError::Platform(e.to_string()))?;

    let adapters = manager
        .adapters()
        .await
        .map_err(|e| BleError::Platform(e.to_string()))?;

    adapters
        .into_iter()
        .next()
        .ok_or_else(|| BleError::Platform("No Bluetooth adapter found".into()))
}
