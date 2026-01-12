//! BLE client for communicating with the treadmill.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use btleplug::api::{Central, Characteristic, Peripheral as _, ScanFilter, WriteType};
use btleplug::platform::{Adapter, Peripheral};
use futures::stream::StreamExt;
use log::{debug, info, trace, warn};
use tokio::sync::Mutex;
use uuid::Uuid;

use tread_ble_trait::{BleError, NotificationStream, TreadmillClient};
use tread_protocol::{Command, Notification, uuids};

/// Native BLE client using btleplug.
pub struct NativeClient {
    adapter: Adapter,
    peripheral: Arc<Mutex<Option<Peripheral>>>,
    write_char: Arc<Mutex<Option<Characteristic>>>,
    notify_char: Arc<Mutex<Option<Characteristic>>>,
}

impl NativeClient {
    /// Create a new client with the given adapter.
    pub fn new(adapter: Adapter) -> Self {
        Self {
            adapter,
            peripheral: Arc::new(Mutex::new(None)),
            write_char: Arc::new(Mutex::new(None)),
            notify_char: Arc::new(Mutex::new(None)),
        }
    }

    async fn find_peripheral(&self, device_id: &str) -> Result<Peripheral, BleError> {
        // First check if device is already known
        let peripherals = self
            .adapter
            .peripherals()
            .await
            .map_err(|e| BleError::Platform(e.to_string()))?;

        for peripheral in &peripherals {
            if peripheral.id().to_string() == device_id {
                return Ok(peripheral.clone());
            }
        }

        // Device not found, scan for it
        info!("Device not in cache, scanning for 5 seconds...");
        self.adapter
            .start_scan(ScanFilter::default())
            .await
            .map_err(|e| BleError::ScanFailed(e.to_string()))?;

        tokio::time::sleep(Duration::from_secs(5)).await;

        self.adapter
            .stop_scan()
            .await
            .map_err(|e| BleError::ScanFailed(e.to_string()))?;

        // Try again after scanning
        let peripherals = self
            .adapter
            .peripherals()
            .await
            .map_err(|e| BleError::Platform(e.to_string()))?;

        for peripheral in peripherals {
            if peripheral.id().to_string() == device_id {
                return Ok(peripheral);
            }
        }

        Err(BleError::DeviceNotFound)
    }
}

#[async_trait]
impl TreadmillClient for NativeClient {
    async fn connect(&mut self, device_id: &str) -> Result<(), BleError> {
        debug!("Connecting to device: {}", device_id);
        let peripheral = self.find_peripheral(device_id).await?;

        peripheral
            .connect()
            .await
            .map_err(|e| BleError::ConnectionFailed(e.to_string()))?;

        debug!("Connected, discovering services...");
        peripheral
            .discover_services()
            .await
            .map_err(|e| BleError::ConnectionFailed(e.to_string()))?;

        // Find characteristics
        let write_uuid =
            Uuid::parse_str(uuids::WRITE_CHAR).map_err(|e| BleError::Platform(e.to_string()))?;
        let notify_uuid =
            Uuid::parse_str(uuids::NOTIFY_CHAR).map_err(|e| BleError::Platform(e.to_string()))?;

        let mut write_char_found = None;
        let mut notify_char_found = None;

        for char in peripheral.characteristics() {
            if char.uuid == write_uuid {
                write_char_found = Some(char.clone());
            }
            if char.uuid == notify_uuid {
                notify_char_found = Some(char.clone());
            }
        }

        let write_char = write_char_found
            .ok_or_else(|| BleError::ConnectionFailed("Write characteristic not found".into()))?;
        let notify_char = notify_char_found
            .ok_or_else(|| BleError::ConnectionFailed("Notify characteristic not found".into()))?;

        *self.peripheral.lock().await = Some(peripheral);
        *self.write_char.lock().await = Some(write_char);
        *self.notify_char.lock().await = Some(notify_char);

        debug!("Connection established successfully");
        Ok(())
    }

    async fn disconnect(&mut self) -> Result<(), BleError> {
        debug!("Disconnecting from device");
        if let Some(peripheral) = self.peripheral.lock().await.take() {
            peripheral
                .disconnect()
                .await
                .map_err(|e| BleError::Platform(e.to_string()))?;
        }
        *self.write_char.lock().await = None;
        *self.notify_char.lock().await = None;
        debug!("Disconnected");
        Ok(())
    }

    fn is_connected(&self) -> bool {
        // Use try_lock to avoid blocking
        self.peripheral
            .try_lock()
            .map(|guard| guard.is_some())
            .unwrap_or(false)
    }

    async fn send_command(&self, cmd: Command) -> Result<(), BleError> {
        let peripheral = self.peripheral.lock().await;
        let peripheral = peripheral.as_ref().ok_or(BleError::NotConnected)?;

        let write_char = self.write_char.lock().await;
        let write_char = write_char.as_ref().ok_or(BleError::NotConnected)?;

        let data = cmd.encode();
        trace!("Sending command: {:?} (bytes: {:02x?})", cmd, data);
        peripheral
            .write(write_char, &data, WriteType::WithoutResponse)
            .await
            .map_err(|e| BleError::WriteFailed(e.to_string()))
    }

    async fn subscribe(&mut self) -> Result<NotificationStream, BleError> {
        let peripheral = self.peripheral.lock().await;
        let peripheral = peripheral.as_ref().ok_or(BleError::NotConnected)?;

        let notify_char = self.notify_char.lock().await;
        let notify_char = notify_char.as_ref().ok_or(BleError::NotConnected)?;

        peripheral
            .subscribe(notify_char)
            .await
            .map_err(|e| BleError::SubscribeFailed(e.to_string()))?;

        debug!("Subscribed to notifications");

        let stream = peripheral
            .notifications()
            .await
            .map_err(|e| BleError::SubscribeFailed(e.to_string()))?;

        // Transform btleplug notifications to our Notification type
        let mapped_stream = stream.filter_map(|value_notification| async move {
            trace!("Raw notification: {:02x?}", value_notification.value);
            match Notification::parse(&value_notification.value) {
                Ok(notif) => {
                    trace!("Parsed notification: {:?}", notif);
                    Some(notif)
                }
                Err(e) => {
                    warn!(
                        "Failed to parse notification (bytes: {:02x?}): {}",
                        value_notification.value, e
                    );
                    None
                }
            }
        });

        Ok(Box::pin(mapped_stream))
    }
}
