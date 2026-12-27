use crate::{Frame, ProtocolError};

/// Command family for the device-information query.
pub const DEVICE_INFO_FAMILY: u8 = 0x10;

/// Command family for the button-table query.
pub const BUTTON_TABLE_FAMILY: u8 = 0x11;

/// Command family for the firmware-bytes query.
pub const FIRMWARE_FAMILY: u8 = 0x20;

/// Minimum number of payload bytes used by the button-table reply.
pub const BUTTON_TABLE_MIN_PAYLOAD: usize = 18;

/// Minimum number of payload bytes used by the device-information reply.
pub const DEVICE_INFO_MIN_PAYLOAD: usize = 11;

/// Device information returned by the `0x10` query.
///
/// The field offsets are confirmed by the 2026-12-07 receiver and
/// 2026-12-16 cable captures (see the tests below). The firmware field is
/// kept as raw bytes because its version format is not confirmed.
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
    /// Whether the mouse reports connected/awake. Over the receiver this
    /// means the wireless mouse is connected; over the cable it is a generic
    /// connected flag.
    pub wireless_connected: bool,
}

impl DeviceInfo {
    /// Parses a `0x10` reply.
    pub fn parse(frame: &Frame) -> Result<Self, ProtocolError> {
        frame.require_family(DEVICE_INFO_FAMILY)?;
        frame.require_ok_status()?;

        let payload = frame.payload();
        if frame.reply_payload_len() < DEVICE_INFO_MIN_PAYLOAD {
            return Err(ProtocolError::PayloadTooShort {
                needed: DEVICE_INFO_MIN_PAYLOAD,
                actual: frame.reply_payload_len(),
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

/// Button table returned by the `0x11` query: six entries of three bytes.
///
/// The entry semantics are not decoded here; the bytes are preserved exactly
/// as reported by the device. No write path for buttons is validated yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonTable {
    /// Six raw three-byte entries, in button order.
    pub entries: [[u8; 3]; 6],
}

impl ButtonTable {
    /// Parses a `0x11` reply.
    pub fn parse(frame: &Frame) -> Result<Self, ProtocolError> {
        frame.require_family(BUTTON_TABLE_FAMILY)?;
        frame.require_ok_status()?;

        let payload = frame.payload();
        if frame.reply_payload_len() < BUTTON_TABLE_MIN_PAYLOAD {
            return Err(ProtocolError::PayloadTooShort {
                needed: BUTTON_TABLE_MIN_PAYLOAD,
                actual: frame.reply_payload_len(),
            });
        }

        let mut entries = [[0u8; 3]; 6];
        for (index, entry) in entries.iter_mut().enumerate() {
            let offset = index * 3;
            entry.copy_from_slice(&payload[offset..offset + 3]);
        }

        Ok(Self { entries })
    }
}

/// Two raw firmware bytes returned by the `0x20` query.
///
/// Over the USB cable these bytes matched the firmware field of the `0x10`
/// reply in the 2026-12-16 capture. Their meaning over the 2.4 GHz receiver
/// is not confirmed yet, so they are kept raw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FirmwareBytes(pub [u8; 2]);

impl FirmwareBytes {
    /// Parses a `0x20` reply.
    pub fn parse(frame: &Frame) -> Result<Self, ProtocolError> {
        frame.require_family(FIRMWARE_FAMILY)?;
        frame.require_ok_status()?;

        let payload = frame.payload();
        if frame.reply_payload_len() < 2 {
            return Err(ProtocolError::PayloadTooShort {
                needed: 2,
                actual: frame.reply_payload_len(),
            });
        }

        Ok(Self([payload[0], payload[1]]))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ButtonTable, DEVICE_INFO_FAMILY, DEVICE_INFO_MIN_PAYLOAD, DeviceInfo, FirmwareBytes,
    };
    use crate::{Frame, ProtocolError, STATUS_OK};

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
    fn parses_hardware_device_info_cable_fixture() {
        // Captured from an AJAZZ AJ179 V2 Max on 2026-12-16 over the USB cable
        // (248a:5d2e, interface 2).
        let frame = Frame::from_bytes([
            0x10, 0x00, 0x01, 0x0b, 0x4e, 0x36, 0x32, 0x35, 0x21, 0x03, 0x11, 0x01, 0x01, 0x64,
            0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x87,
        ])
        .expect("valid hardware fixture");
        let info = DeviceInfo::parse(&frame).expect("device info");

        assert_eq!(info.device_id_ascii().as_deref(), Some("N625"));
        assert_eq!(info.firmware, [0x21, 0x03]);
        assert_eq!(info.sensor_id, 0x11);
        assert_eq!(info.capability, 0x01);
        assert!(info.charging);
        assert_eq!(info.battery_percent, 100);
        assert!(info.wireless_connected);
    }

    #[test]
    fn parses_hardware_button_table_fixture() {
        // Captured on 2026-12-16 over the USB cable. Six three-byte entries.
        let frame = Frame::from_bytes([
            0x11, 0x00, 0x01, 0x12, 0x10, 0x01, 0x00, 0x10, 0x02, 0x00, 0x10, 0x04, 0x00, 0x70,
            0x01, 0x06, 0x70, 0x01, 0x19, 0x40, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x79,
        ])
        .expect("valid hardware fixture");
        let table = ButtonTable::parse(&frame).expect("button table");

        assert_eq!(frame.reply_payload_len(), 18);
        assert_eq!(
            table.entries,
            [
                [0x10, 0x01, 0x00],
                [0x10, 0x02, 0x00],
                [0x10, 0x04, 0x00],
                [0x70, 0x01, 0x06],
                [0x70, 0x01, 0x19],
                [0x40, 0x01, 0x00],
            ]
        );
    }

    #[test]
    fn parses_hardware_firmware_fixture() {
        // Captured on 2026-12-16 over the USB cable; matches the firmware
        // field of the `0x10` reply captured in the same session.
        let frame = Frame::from_bytes([
            0x20, 0x00, 0x01, 0x02, 0x21, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x24,
        ])
        .expect("valid hardware fixture");

        assert_eq!(
            FirmwareBytes::parse(&frame).expect("firmware"),
            FirmwareBytes([0x21, 0x03])
        );
    }

    #[test]
    fn rejects_non_ascii_device_id() {
        let payload = [0xff, b'6', b'2', b'5', 0, 0, 0, 0, 0, 0, 0];
        let frame = Frame::reply(DEVICE_INFO_FAMILY, STATUS_OK, &payload).expect("frame");
        let info = DeviceInfo::parse(&frame).expect("device info");

        assert_eq!(info.device_id_ascii(), None);
    }

    #[test]
    fn rejects_short_declared_device_info_payload() {
        // The 27-byte payload region still holds zeros past the declared
        // length; the declared length is what the codec must trust.
        let payload = [b'N', b'6', b'2', b'5', 0x21, 0x03, 0x11, 0x01, 0x00, 67];
        let frame = Frame::reply(DEVICE_INFO_FAMILY, STATUS_OK, &payload).expect("frame");

        assert_eq!(
            DeviceInfo::parse(&frame),
            Err(ProtocolError::PayloadTooShort {
                needed: DEVICE_INFO_MIN_PAYLOAD,
                actual: 10,
            })
        );
    }
}
