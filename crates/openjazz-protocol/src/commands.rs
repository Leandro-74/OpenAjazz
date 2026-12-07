use crate::{Frame, ProtocolError};

/// Command family for the device-information query.
pub const DEVICE_INFO_FAMILY: u8 = 0x10;

/// Minimum number of payload bytes used by the device-information reply.
pub const DEVICE_INFO_MIN_PAYLOAD: usize = 11;

/// Device information returned by the `0x10` query.
///
/// The field offsets are the working hypothesis until the first hardware
/// capture confirms them. The firmware field is kept as raw bytes because its
/// version format is not confirmed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceInfo {
    /// Four ASCII bytes with the device ID, for example `N625`.
    pub device_id: [u8; 4],
    /// Two raw firmware bytes.
    pub firmware: [u8; 2],
    /// Sensor identifier reported by the firmware.
    pub sensor_id: u8,
    /// Capability byte. Its meaning is not confirmed.
    ///
    /// Public notes call it a polling-rate capability byte, but the observed
    /// value (`0x01`) does not match the four rates supported by this model.
    pub capability: u8,
    /// Whether the mouse reports that it is charging.
    pub charging: bool,
    /// Battery percentage, expected to be 0-100.
    pub battery_percent: u8,
    /// Whether the wireless mouse is connected to the receiver.
    pub wireless_connected: bool,
}

impl DeviceInfo {
    /// Parses a `0x10` reply.
    pub fn parse(frame: &Frame) -> Result<Self, ProtocolError> {
        frame.require_family(DEVICE_INFO_FAMILY)?;
        frame.require_ok_status()?;

        let payload = frame.payload();
        if payload.len() < DEVICE_INFO_MIN_PAYLOAD {
            return Err(ProtocolError::PayloadTooShort {
                needed: DEVICE_INFO_MIN_PAYLOAD,
                actual: payload.len(),
            });
        }

        Ok(Self {
            device_id: [payload[0], payload[1], payload[2], payload[3]],
            firmware: [payload[4], payload[5]],
            sensor_id: payload[6],
            capability: payload[7],
            charging: payload[8] != 0,
            battery_percent: payload[9],
            wireless_connected: payload[10] != 0,
        })
    }

    /// Returns the device ID when all four bytes are printable ASCII.
    #[must_use]
    pub fn device_id_ascii(&self) -> Option<String> {
        if self.device_id.iter().all(u8::is_ascii_graphic) {
            Some(
                self.device_id
                    .iter()
                    .map(|&byte| char::from(byte))
                    .collect(),
            )
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DEVICE_INFO_FAMILY, DeviceInfo};
    use crate::{Frame, STATUS_OK};

    #[test]
    fn parses_documented_device_info_layout() {
        let payload = [
            b'N', b'6', b'2', b'5', 0x41, 0x01, 0x95, 0x10, 0x00, 87, 0x01,
        ];
        let frame = Frame::reply(DEVICE_INFO_FAMILY, STATUS_OK, &payload).expect("frame");
        let info = DeviceInfo::parse(&frame).expect("device info");

        assert_eq!(info.device_id_ascii().as_deref(), Some("N625"));
        assert_eq!(info.firmware, [0x41, 0x01]);
        assert_eq!(info.sensor_id, 0x95);
        assert_eq!(info.capability, 0x10);
        assert!(!info.charging);
        assert_eq!(info.battery_percent, 87);
        assert!(info.wireless_connected);
    }

    #[test]
    fn parses_hardware_device_info_fixture() {
        // Captured from an AJAZZ AJ179 V2 Max on 2026-12-07 over the 2.4 GHz
        // receiver (249a:5c2f, interface 2).
        let frame = Frame::from_bytes([
            0x10, 0x00, 0x01, 0x0b, 0x4e, 0x36, 0x32, 0x35, 0x84, 0x01, 0x11, 0x01, 0x00, 0x43,
            0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0xc6,
        ])
        .expect("valid hardware fixture");
        let info = DeviceInfo::parse(&frame).expect("device info");

        assert_eq!(frame.reply_payload_len(), 11);
        assert_eq!(info.device_id_ascii().as_deref(), Some("N625"));
        assert_eq!(info.firmware, [0x84, 0x01]);
        assert_eq!(info.sensor_id, 0x11);
        assert_eq!(info.capability, 0x01);
        assert!(!info.charging);
        assert_eq!(info.battery_percent, 67);
        assert!(info.wireless_connected);
    }

    #[test]
    fn rejects_non_ascii_device_id() {
        let payload = [0xff, b'6', b'2', b'5', 0, 0, 0, 0, 0, 0, 0];
        let frame = Frame::reply(DEVICE_INFO_FAMILY, STATUS_OK, &payload).expect("frame");
        let info = DeviceInfo::parse(&frame).expect("device info");

        assert_eq!(info.device_id_ascii(), None);
    }
}
