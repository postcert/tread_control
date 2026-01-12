//! BLE device scanning.

use std::time::Duration;

use async_trait::async_trait;
use btleplug::api::{Central, Peripheral as _, ScanFilter};
use btleplug::platform::Adapter;
use tokio::time;
use uuid::Uuid;

use tread_ble_trait::{BleError, DiscoveredDevice, TreadmillScanner};
use tread_protocol::uuids;

/// Native BLE scanner using btleplug.
pub struct NativeScanner {
    adapter: Adapter,
}

impl NativeScanner {
    /// Create a new scanner with the given adapter.
    pub fn new(adapter: Adapter) -> Self {
        Self { adapter }
    }

    /// Scan for all BLE devices (not filtered by service).
    pub async fn scan_all(&self, duration_secs: u32) -> Result<Vec<DiscoveredDevice>, BleError> {
        self.adapter
            .start_scan(ScanFilter::default())
            .await
            .map_err(|e| BleError::ScanFailed(e.to_string()))?;

        time::sleep(Duration::from_secs(duration_secs as u64)).await;

        self.collect_devices().await
    }

    async fn collect_devices(&self) -> Result<Vec<DiscoveredDevice>, BleError> {
        let peripherals = self
            .adapter
            .peripherals()
            .await
            .map_err(|e| BleError::ScanFailed(e.to_string()))?;

        let mut devices = Vec::new();
        for peripheral in peripherals {
            if let Ok(Some(props)) = peripheral.properties().await {
                devices.push(DiscoveredDevice {
                    id: peripheral.id().to_string(),
                    name: props.local_name,
                    rssi: props.rssi,
                });
            }
        }

        Ok(devices)
    }
}

#[async_trait]
impl TreadmillScanner for NativeScanner {
    async fn scan(&self, duration_secs: u32) -> Result<Vec<DiscoveredDevice>, BleError> {
        // Create filter for our service UUID
        let service_uuid = Uuid::parse_str(uuids::SERVICE)
            .map_err(|e| BleError::Platform(e.to_string()))?;

        let filter = ScanFilter {
            services: vec![service_uuid],
        };

        self.adapter
            .start_scan(filter)
            .await
            .map_err(|e| BleError::ScanFailed(e.to_string()))?;

        time::sleep(Duration::from_secs(duration_secs as u64)).await;

        let devices = self.collect_devices().await?;

        self.adapter
            .stop_scan()
            .await
            .map_err(|e| BleError::ScanFailed(e.to_string()))?;

        Ok(devices)
    }

    async fn stop_scan(&self) -> Result<(), BleError> {
        self.adapter
            .stop_scan()
            .await
            .map_err(|e| BleError::ScanFailed(e.to_string()))
    }
}
