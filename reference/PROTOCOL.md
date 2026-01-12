# Treadmill BLE Protocol

Reverse-engineered protocol for Esang/EsangLinker walking pad treadmills.
See `protocol_capture.txt` for raw packet captures.

## Quick Example

```
Phone → Treadmill: a9 a3 01 01 0a     # Start belt
Phone ← Treadmill: a9 09 01 01 a0     # State: Starting
Phone ← Treadmill: a9 09 01 02 a3     # State: Running
Phone ← Treadmill: a9 e0 01 06 4e     # Speed: 0.6 mph

Phone → Treadmill: a9 01 01 14 bd     # Set speed 2.0 mph
Phone ← Treadmill: a9 e0 01 14 5c     # Speed: 2.0 mph

Phone → Treadmill: a9 a3 01 00 0b     # Stop belt
Phone ← Treadmill: a9 09 01 03 a2     # State: Stopping
Phone ← Treadmill: a9 09 01 00 a1     # State: Stopped
```

## Device Info
- **Device Name**: `EsangLinker` (filter by prefix "Esang")
- **Write Handle**: `0x0033` (commands to treadmill)
- **Notify Handle**: `0x0030` (status from treadmill)

## Service UUIDs
- Custom Service: `0xFFF0`
  - Notify Characteristic: `0xFFF1` (handle 0x0030)
  - Write Characteristic: `0xFFF2` (handle 0x0033)

## Packet Format
```
[0xA9] [CMD] [LEN?] [DATA...] [CHECKSUM]
```
- **Header**: Always `0xA9`
- **Checksum**: XOR of all bytes except checksum itself

## Commands (Phone → Treadmill)

### Set Speed (0x01)
```
A9 01 01 [SPEED] [CHECKSUM]
```
- SPEED: decimal value where `06` = 0.6 mph, `14` = 1.4 mph, etc.
- Example: `a9010110b9` = Set speed to 1.6 mph

### Start Belt (0xA3)
```
A9 A3 01 01 [CHECKSUM]
```
- Example: `a9a301010a`

### Stop Belt (0xA3)
```
A9 A3 01 00 [CHECKSUM]
```
- Example: `a9a301000b`

### Status Request (0xA0)
```
A9 A0 03 [??] [SPEED] 00 [CHECKSUM]
```
- Appears to be periodic sync/confirmation

### Init Commands (connection sequence)
```
a9f2012f75      - Init 1
a99e01fec8      - Init 2
a90801d575      - Query device info?
a91e01fe48      - Query?
a9ae01fef8      - Query?
```

## Notifications (Treadmill → Phone)

### Current Speed (0xE0)
```
A9 E0 01 [SPEED] [CHECKSUM]
```
- Example: `a9e001064e` = Current speed 0.6 mph

### State Change (0x09)
```
A9 09 01 [STATE] [CHECKSUM]
```
- STATE: `00`=Stopped, `01`=Starting, `02`=Running

### Status Data (0x02)
```
A9 02 0D [13 bytes of data] [CHECKSUM]
```
- Contains time/distance/calories (format TBD)
- Example: `a9020d00000006000100000300040000a6`

### Config Info (0x0A)
```
A9 0A 04 [MIN_SPEED] [MAX_SPEED?] [??] [??] [CHECKSUM]
```
- Example: `a90a04064b0000ea` - min speed 0.6 mph, max 7.5 mph?

## Checksum Calculation (Python)
```python
def calc_checksum(payload: bytes) -> int:
    result = 0
    for b in payload:
        result ^= b
    return result

def build_command(cmd: int, data: bytes) -> bytes:
    payload = bytes([0xA9, cmd]) + data
    return payload + bytes([calc_checksum(payload)])
```

## Speed Mapping
| Value | MPH |
|-------|-----|
| 0x06  | 0.6 |
| 0x0A  | 1.0 |
| 0x14  | 2.0 |
| 0x4B  | 7.5 |
