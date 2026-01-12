//! Checksum calculation for the treadmill protocol.

/// Protocol header byte.
pub const HEADER: u8 = 0xA9;

/// Calculate XOR checksum of all bytes.
pub fn calculate(data: &[u8]) -> u8 {
    data.iter().fold(0u8, |acc, &b| acc ^ b)
}

/// Verify checksum of a complete packet (last byte is checksum).
pub fn verify(packet: &[u8]) -> bool {
    if packet.len() < 2 {
        return false;
    }
    let (payload, checksum) = packet.split_at(packet.len() - 1);
    calculate(payload) == checksum[0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_checksum_calculation() {
        // From captured protocol: a9010106af (speed 0.6 mph)
        let payload = [0xa9, 0x01, 0x01, 0x06];
        assert_eq!(calculate(&payload), 0xaf);
    }

    #[test]
    fn test_checksum_verification() {
        // Complete packet with checksum
        let packet = [0xa9, 0x01, 0x01, 0x06, 0xaf];
        assert!(verify(&packet));

        // Bad checksum
        let bad_packet = [0xa9, 0x01, 0x01, 0x06, 0x00];
        assert!(!verify(&bad_packet));
    }

    #[test]
    fn test_start_command_checksum() {
        // a9a301010a (start command)
        let payload = [0xa9, 0xa3, 0x01, 0x01];
        assert_eq!(calculate(&payload), 0x0a);
    }

    #[test]
    fn test_stop_command_checksum() {
        // a9a301000b (stop command)
        let payload = [0xa9, 0xa3, 0x01, 0x00];
        assert_eq!(calculate(&payload), 0x0b);
    }
}
