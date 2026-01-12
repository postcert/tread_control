//! Notifications received from the treadmill.

use alloc::vec::Vec;

use crate::{
    checksum::{verify, HEADER},
    types::{ProtocolError, Speed, TreadmillState},
};

/// Notifications received from the treadmill.
#[derive(Debug, Clone, PartialEq)]
pub enum Notification {
    /// Current speed update (0xE0).
    SpeedUpdate(Speed),
    /// State change (0x09).
    StateChange(TreadmillState),
    /// Status data packet (0x02) - time/distance/calories.
    StatusData { raw: Vec<u8> },
    /// Config info (0x0A).
    ConfigInfo { min_speed: u8, max_speed: u8 },
    /// Heartbeat/keepalive (0x08) - sent frequently.
    Heartbeat,
    /// Belt status (0xE8) - 0=stopped, 1=running.
    BeltStatus { running: bool },
    /// Unknown notification type.
    Unknown { cmd: u8, data: Vec<u8> },
}

impl Notification {
    /// Parse notification from raw bytes.
    pub fn parse(data: &[u8]) -> Result<Self, ProtocolError> {
        if data.len() < 4 {
            return Err(ProtocolError::PacketTooShort(data.len()));
        }

        if data[0] != HEADER {
            return Err(ProtocolError::InvalidHeader(data[0]));
        }

        if !verify(data) {
            let expected = crate::checksum::calculate(&data[..data.len() - 1]);
            return Err(ProtocolError::InvalidChecksum {
                expected,
                actual: data[data.len() - 1],
            });
        }

        let cmd = data[1];

        match cmd {
            0xE0 => {
                // Current speed: A9 E0 01 [SPEED] [CHECKSUM]
                let speed = Speed::from_raw(data[3]);
                Ok(Notification::SpeedUpdate(speed))
            }
            0x09 => {
                // State change: A9 09 01 [STATE] [CHECKSUM]
                let state = TreadmillState::try_from(data[3])?;
                Ok(Notification::StateChange(state))
            }
            0x02 => {
                // Status data: A9 02 0D [13 bytes] [CHECKSUM]
                Ok(Notification::StatusData {
                    raw: data[3..data.len() - 1].to_vec(),
                })
            }
            0x0A => {
                // Config: A9 0A 04 [MIN] [MAX] [??] [??] [CHECKSUM]
                Ok(Notification::ConfigInfo {
                    min_speed: data[3],
                    max_speed: data[4],
                })
            }
            0x08 => {
                // Heartbeat/keepalive - sent frequently, ignore content
                Ok(Notification::Heartbeat)
            }
            0xE8 => {
                // Belt status: A9 E8 01 [STATUS] [CHECKSUM]
                Ok(Notification::BeltStatus {
                    running: data[3] != 0,
                })
            }
            _ => Ok(Notification::Unknown {
                cmd,
                data: data[3..data.len() - 1].to_vec(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_speed_update() {
        // a9e001064e = speed 0.6 mph
        let data = [0xa9, 0xe0, 0x01, 0x06, 0x4e];
        let notif = Notification::parse(&data).unwrap();
        assert!(
            matches!(&notif, Notification::SpeedUpdate(speed) if speed.to_mph() == 0.6),
            "Expected SpeedUpdate with 0.6 mph, got {:?}",
            notif
        );
    }

    #[test]
    fn test_parse_state_change() {
        // a9090102a3 = state Running
        let data = [0xa9, 0x09, 0x01, 0x02, 0xa3];
        let notif = Notification::parse(&data).unwrap();
        assert!(
            matches!(&notif, Notification::StateChange(TreadmillState::Running)),
            "Expected StateChange(Running), got {:?}",
            notif
        );
    }

    #[test]
    fn test_parse_invalid_header() {
        let data = [0x00, 0xe0, 0x01, 0x06, 0x4e];
        let result = Notification::parse(&data);
        assert!(matches!(result, Err(ProtocolError::InvalidHeader(0x00))));
    }

    #[test]
    fn test_parse_packet_too_short() {
        let data = [0xa9, 0xe0];
        let result = Notification::parse(&data);
        assert!(matches!(result, Err(ProtocolError::PacketTooShort(2))));
    }
}
