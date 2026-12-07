//! Pure wire protocol for AJAZZ gaming mice.
//!
//! This crate has no I/O and no operating-system dependencies. It only builds
//! and parses the reports used by the vendor configuration interface.
//!
//! The first supported device is the AJAZZ AJ179 V2 Max. Its configuration
//! interface uses 32-byte reports without a report ID.

#![forbid(unsafe_code)]

/// Length of a configuration report, in bytes.
pub const REPORT_LEN: usize = 32;

/// Offset of the payload region inside a report.
pub const PAYLOAD_OFFSET: usize = 4;

/// Length of the payload region inside a report.
pub const PAYLOAD_LEN: usize = 27;

/// Offset of the checksum byte inside a report.
pub const CHECKSUM_OFFSET: usize = REPORT_LEN - 1;

#[cfg(test)]
mod tests {
    use super::{CHECKSUM_OFFSET, PAYLOAD_LEN, PAYLOAD_OFFSET, REPORT_LEN};

    #[test]
    fn report_layout_is_consistent() {
        assert_eq!(REPORT_LEN, 32);
        assert_eq!(PAYLOAD_OFFSET + PAYLOAD_LEN, CHECKSUM_OFFSET);
        assert_eq!(CHECKSUM_OFFSET, 31);
    }
}
