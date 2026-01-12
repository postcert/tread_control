//! Core types for the treadmill protocol.

use core::fmt;

/// Treadmill state machine states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum TreadmillState {
    Stopped = 0,
    Starting = 1,
    Running = 2,
    Stopping = 3,
    Standby = 5,   // Observed when stopping - possibly standby/sleep mode
    Idle = 6,      // Observed when stopping - possibly idle before full stop
}

impl TryFrom<u8> for TreadmillState {
    type Error = ProtocolError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(TreadmillState::Stopped),
            1 => Ok(TreadmillState::Starting),
            2 => Ok(TreadmillState::Running),
            3 => Ok(TreadmillState::Stopping),
            5 => Ok(TreadmillState::Standby),
            6 => Ok(TreadmillState::Idle),
            _ => Err(ProtocolError::InvalidState(value)),
        }
    }
}

impl fmt::Display for TreadmillState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TreadmillState::Stopped => write!(f, "Stopped"),
            TreadmillState::Starting => write!(f, "Starting"),
            TreadmillState::Running => write!(f, "Running"),
            TreadmillState::Stopping => write!(f, "Stopping"),
            TreadmillState::Standby => write!(f, "Standby"),
            TreadmillState::Idle => write!(f, "Idle"),
        }
    }
}

/// Speed value (0.6 - 7.5 mph, stored as 6-75).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Speed(u8);

impl Speed {
    /// Minimum speed in mph.
    pub const MIN_MPH: f32 = 0.6;
    /// Maximum speed in mph.
    pub const MAX_MPH: f32 = 7.5;

    /// Create a speed from mph value.
    pub fn from_mph(mph: f32) -> Result<Self, ProtocolError> {
        if mph < Self::MIN_MPH || mph > Self::MAX_MPH {
            return Err(ProtocolError::SpeedOutOfRange(mph));
        }
        // Simple rounding: add 0.5 and truncate
        Ok(Speed((mph * 10.0 + 0.5) as u8))
    }

    /// Create a speed from raw protocol value.
    pub fn from_raw(value: u8) -> Self {
        Speed(value)
    }

    /// Get speed in mph.
    pub fn to_mph(self) -> f32 {
        self.0 as f32 / 10.0
    }

    /// Get raw protocol value.
    pub fn raw(self) -> u8 {
        self.0
    }
}

impl fmt::Display for Speed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.1} mph", self.to_mph())
    }
}

/// Protocol errors.
#[derive(Debug, Clone, PartialEq)]
pub enum ProtocolError {
    /// Speed value out of valid range.
    SpeedOutOfRange(f32),
    /// Invalid state value received.
    InvalidState(u8),
    /// Checksum mismatch.
    InvalidChecksum { expected: u8, actual: u8 },
    /// Packet too short to parse.
    PacketTooShort(usize),
    /// Invalid header byte.
    InvalidHeader(u8),
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProtocolError::SpeedOutOfRange(mph) => {
                write!(f, "Speed {mph} out of range (0.6-7.5 mph)")
            }
            ProtocolError::InvalidState(v) => write!(f, "Invalid state value: {v}"),
            ProtocolError::InvalidChecksum { expected, actual } => {
                write!(f, "Invalid checksum: expected {expected:#04x}, got {actual:#04x}")
            }
            ProtocolError::PacketTooShort(len) => write!(f, "Packet too short: {len} bytes"),
            ProtocolError::InvalidHeader(h) => write!(f, "Invalid header: expected 0xA9, got {h:#04x}"),
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for ProtocolError {}
