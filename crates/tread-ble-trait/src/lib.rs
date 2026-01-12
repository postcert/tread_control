//! BLE abstraction traits for the treadmill controller.
//!
//! This crate defines platform-agnostic traits for BLE operations,
//! allowing different implementations for native and WASM targets.

use std::pin::Pin;

use async_trait::async_trait;
use futures::Stream;
use thiserror::Error;

use tread_protocol::{Command, Notification, ProtocolError, Speed, TreadmillState};

/// Default safety speed limit in MPH.
pub const SAFETY_SPEED_LIMIT: f32 = 2.5;

/// Error type for BLE operations.
#[derive(Debug, Error)]
pub enum BleError {
    #[error("Device not found")]
    DeviceNotFound,

    #[error("Connection failed: {0}")]
    ConnectionFailed(String),

    #[error("Not connected")]
    NotConnected,

    #[error("Write failed: {0}")]
    WriteFailed(String),

    #[error("Subscribe failed: {0}")]
    SubscribeFailed(String),

    #[error("Scan failed: {0}")]
    ScanFailed(String),

    #[error("Protocol error: {0}")]
    Protocol(#[from] ProtocolError),

    #[error("Platform error: {0}")]
    Platform(String),

    #[error("Speed {0:.1} mph exceeds safety limit ({1:.1} mph). Unlock speed limit to allow higher speeds.")]
    SpeedLimitExceeded(f32, f32),
}

/// Discovered BLE device information.
#[derive(Debug, Clone)]
pub struct DiscoveredDevice {
    /// Platform-specific device ID (address or browser device ID).
    pub id: String,
    /// Device name if available.
    pub name: Option<String>,
    /// Signal strength if available.
    pub rssi: Option<i16>,
}

/// Notification stream type alias.
pub type NotificationStream = Pin<Box<dyn Stream<Item = Notification> + Send>>;

/// Scanner for discovering treadmill devices.
#[async_trait]
pub trait TreadmillScanner: Send + Sync {
    /// Scan for devices with the treadmill service UUID.
    async fn scan(&self, duration_secs: u32) -> Result<Vec<DiscoveredDevice>, BleError>;

    /// Stop an ongoing scan.
    async fn stop_scan(&self) -> Result<(), BleError>;
}

/// BLE client for communicating with a treadmill.
#[async_trait]
pub trait TreadmillClient: Send + Sync {
    /// Connect to a device by ID.
    async fn connect(&mut self, device_id: &str) -> Result<(), BleError>;

    /// Disconnect from the device.
    async fn disconnect(&mut self) -> Result<(), BleError>;

    /// Check if connected.
    fn is_connected(&self) -> bool;

    /// Send a command to the treadmill.
    async fn send_command(&self, cmd: Command) -> Result<(), BleError>;

    /// Subscribe to notifications, returns a stream.
    async fn subscribe(&mut self) -> Result<NotificationStream, BleError>;
}

/// High-level treadmill controller combining scanning and client.
pub struct TreadmillController<C> {
    client: C,
    current_speed: Option<Speed>,
    state: TreadmillState,
    speed_limit_enabled: bool,
}

impl<C: TreadmillClient> TreadmillController<C> {
    /// Create a new controller with the given client.
    /// Speed limit is enabled by default (max 2.5 mph).
    pub fn new(client: C) -> Self {
        Self {
            client,
            current_speed: None,
            state: TreadmillState::Stopped,
            speed_limit_enabled: true,
        }
    }

    /// Unlock speed limit to allow speeds up to 7.5 mph.
    pub fn unlock_speed(&mut self) {
        self.speed_limit_enabled = false;
    }

    /// Enable speed limit (max 2.5 mph).
    pub fn lock_speed(&mut self) {
        self.speed_limit_enabled = true;
    }

    /// Check if speed limit is enabled.
    pub fn is_speed_limited(&self) -> bool {
        self.speed_limit_enabled
    }

    /// Get the current maximum allowed speed.
    pub fn max_speed(&self) -> f32 {
        if self.speed_limit_enabled {
            SAFETY_SPEED_LIMIT
        } else {
            7.5
        }
    }

    /// Get a reference to the underlying client.
    pub fn client(&self) -> &C {
        &self.client
    }

    /// Get a mutable reference to the underlying client.
    pub fn client_mut(&mut self) -> &mut C {
        &mut self.client
    }

    /// Connect to a device and run the initialization sequence.
    pub async fn connect(&mut self, device_id: &str) -> Result<(), BleError> {
        self.client.connect(device_id).await?;
        self.initialize().await?;
        Ok(())
    }

    /// Run the initialization sequence.
    async fn initialize(&self) -> Result<(), BleError> {
        for cmd in tread_protocol::commands::init_sequence() {
            self.client.send_command(cmd).await?;
            // Small delay between init commands
            #[cfg(not(target_arch = "wasm32"))]
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        Ok(())
    }

    /// Disconnect from the treadmill.
    pub async fn disconnect(&mut self) -> Result<(), BleError> {
        self.client.disconnect().await
    }

    /// Start the belt.
    pub async fn start(&self) -> Result<(), BleError> {
        self.client.send_command(Command::Start).await
    }

    /// Stop the belt.
    pub async fn stop(&self) -> Result<(), BleError> {
        self.client.send_command(Command::Stop).await
    }

    /// Set belt speed in mph.
    ///
    /// Speed is limited to 2.5 mph by default. Call `unlock_speed()` to allow
    /// speeds up to 7.5 mph.
    pub async fn set_speed(&mut self, mph: f32) -> Result<(), BleError> {
        if self.speed_limit_enabled && mph > SAFETY_SPEED_LIMIT {
            return Err(BleError::SpeedLimitExceeded(mph, SAFETY_SPEED_LIMIT));
        }
        let speed = Speed::from_mph(mph)?;
        self.client.send_command(Command::SetSpeed(speed)).await?;
        self.current_speed = Some(speed);
        Ok(())
    }

    /// Get current state.
    pub fn current_state(&self) -> TreadmillState {
        self.state
    }

    /// Get current speed in mph.
    pub fn current_speed(&self) -> Option<f32> {
        self.current_speed.map(|s| s.to_mph())
    }

    /// Update state from notification.
    pub fn handle_notification(&mut self, notification: &Notification) {
        match notification {
            Notification::SpeedUpdate(speed) => {
                self.current_speed = Some(*speed);
            }
            Notification::StateChange(state) => {
                self.state = *state;
            }
            _ => {}
        }
    }

    /// Subscribe to notifications.
    pub async fn subscribe(&mut self) -> Result<NotificationStream, BleError> {
        self.client.subscribe().await
    }

    /// Poll for status data (time/distance/calories).
    /// The treadmill will respond with a StatusData notification.
    /// Takes explicit state and speed_mph since controller state may not be up-to-date.
    pub async fn poll_status_with(&self, state: u8, speed_mph: f32) -> Result<(), BleError> {
        let speed = Speed::from_mph(speed_mph.max(0.6).min(7.5))
            .unwrap_or_else(|_| Speed::from_raw(6));
        self.client
            .send_command(Command::PollStatus { state, speed })
            .await
    }

    /// Poll for status data using controller's tracked state.
    pub async fn poll_status(&self) -> Result<(), BleError> {
        let state = match self.state {
            TreadmillState::Stopped => 0,
            TreadmillState::Starting => 1,
            TreadmillState::Running => 2,
            TreadmillState::Stopping => 3,
            TreadmillState::Standby => 5,
            TreadmillState::Idle => 6,
        };
        let speed = self.current_speed.unwrap_or_else(|| Speed::from_raw(6));
        self.client
            .send_command(Command::PollStatus { state, speed })
            .await
    }
}

#[cfg(not(target_arch = "wasm32"))]
use tokio;
