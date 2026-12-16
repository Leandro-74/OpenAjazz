//! USB identifiers and interface numbers used by supported devices.

/// AJAZZ vendor ID used by the wired AJ179 V2 Max.
pub const AJAZZ_VID: u16 = 0x248a;

/// 2.4 GHz receiver vendor ID.
pub const RECEIVER_VID: u16 = 0x249a;

/// 2.4 GHz receiver product ID.
pub const RECEIVER_PID: u16 = 0x5c2f;

/// Wired product IDs used by the AJ179 V2 Max.
pub const WIRED_PIDS: [u16; 3] = [0x5c2e, 0x5d2e, 0x5e2e];

/// USB interface number of the configuration interface.
pub const CONFIG_INTERFACE: i32 = 2;

/// Device ID expected in the `0x10` device-information reply before writing.
pub const EXPECTED_DEVICE_ID: [u8; 4] = *b"N625";

/// Returns `true` when the USB identifiers belong to a supported link.
#[must_use]
pub fn is_supported_ids(vendor_id: u16, product_id: u16) -> bool {
    let receiver = vendor_id == RECEIVER_VID && product_id == RECEIVER_PID;
    let wired = vendor_id == AJAZZ_VID && WIRED_PIDS.contains(&product_id);

    receiver || wired
}

#[cfg(test)]
mod tests {
    use super::is_supported_ids;

    #[test]
    fn recognises_supported_links() {
        assert!(is_supported_ids(0x249a, 0x5c2f));
        assert!(is_supported_ids(0x248a, 0x5c2e));
        assert!(is_supported_ids(0x248a, 0x5d2e));
        assert!(is_supported_ids(0x248a, 0x5e2e));
    }

    #[test]
    fn rejects_unknown_links() {
        assert!(!is_supported_ids(0x248a, 0x5c2f));
        assert!(!is_supported_ids(0x249a, 0x5c2e));
        assert!(!is_supported_ids(0x0000, 0x0000));
    }
}
