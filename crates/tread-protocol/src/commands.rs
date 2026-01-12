//! Commands that can be sent to the treadmill.

use alloc::vec::Vec;

use crate::{
    checksum::{calculate, HEADER},
    types::Speed,
};

/// Build a command packet with header and checksum.
fn build_command(cmd: u8, data: &[u8]) -> Vec<u8> {
    let mut packet = Vec::with_capacity(3 + data.len());
    packet.push(HEADER);
    packet.push(cmd);
    packet.extend_from_slice(data);
    packet.push(calculate(&packet));
    packet
}

/// Commands that can be sent to the treadmill.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Set belt speed.
    SetSpeed(Speed),
    /// Start the belt.
    Start,
    /// Stop the belt.
    Stop,
    /// Poll for status data (time/distance/calories).
    /// Args: (state, speed) - current state (0=stopped, 2=running) and speed.
    PollStatus { state: u8, speed: Speed },
    /// Init sequence command (0-4).
    Init(u8),
}

impl Command {
    /// Encode command to bytes for transmission.
    pub fn encode(&self) -> Vec<u8> {
        match self {
            Command::SetSpeed(speed) => build_command(0x01, &[0x01, speed.raw()]),
            Command::Start => build_command(0xA3, &[0x01, 0x01]),
            Command::Stop => build_command(0xA3, &[0x01, 0x00]),
            Command::PollStatus { state, speed } => {
                // A9 A0 03 [state] [speed] 00 [checksum]
                build_command(0xA0, &[0x03, *state, speed.raw(), 0x00])
            }
            Command::Init(step) => {
                if (*step as usize) < INIT_SEQUENCE.len() {
                    INIT_SEQUENCE[*step as usize].to_vec()
                } else {
                    Vec::new()
                }
            }
        }
    }
}

/// Pre-computed init sequence sent on connection.
const INIT_SEQUENCE: [[u8; 5]; 5] = [
    [0xA9, 0xF2, 0x01, 0x2F, 0x75],
    [0xA9, 0x9E, 0x01, 0xFE, 0xC8],
    [0xA9, 0x08, 0x01, 0xD5, 0x75],
    [0xA9, 0x1E, 0x01, 0xFE, 0x48],
    [0xA9, 0xAE, 0x01, 0xFE, 0xF8],
];

/// Get all init commands as an iterator.
pub fn init_sequence() -> impl Iterator<Item = Command> {
    (0..5).map(Command::Init)
}

/// Number of init commands.
pub const INIT_SEQUENCE_LEN: usize = 5;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_set_speed_encoding() {
        let cmd = Command::SetSpeed(Speed::from_mph(0.6).unwrap());
        assert_eq!(cmd.encode(), vec![0xa9, 0x01, 0x01, 0x06, 0xaf]);

        let cmd = Command::SetSpeed(Speed::from_mph(1.6).unwrap());
        assert_eq!(cmd.encode(), vec![0xa9, 0x01, 0x01, 0x10, 0xb9]);
    }

    #[test]
    fn test_start_encoding() {
        let cmd = Command::Start;
        assert_eq!(cmd.encode(), vec![0xa9, 0xa3, 0x01, 0x01, 0x0a]);
    }

    #[test]
    fn test_stop_encoding() {
        let cmd = Command::Stop;
        assert_eq!(cmd.encode(), vec![0xa9, 0xa3, 0x01, 0x00, 0x0b]);
    }

    #[test]
    fn test_init_sequence() {
        let commands: Vec<_> = init_sequence().collect();
        assert_eq!(commands.len(), 5);
        assert_eq!(commands[0].encode(), vec![0xA9, 0xF2, 0x01, 0x2F, 0x75]);
    }
}
