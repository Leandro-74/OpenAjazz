use thiserror::Error;

use crate::{CHECKSUM_OFFSET, PAYLOAD_LEN, PAYLOAD_OFFSET, REPORT_LEN};

/// Mode byte for a GET request.
pub const GET_MODE: u8 = 0x00;

/// Mode byte for a SET request.
pub const SET_MODE: u8 = 0x01;

/// Reply status: the command succeeded.
pub const STATUS_OK: u8 = 0x00;

/// Reply status: the receiver reached the mouse, but the mouse did not answer.
pub const STATUS_NO_MOUSE: u8 = 0x01;

/// Reply status: the mouse is asleep or not connected.
pub const STATUS_ASLEEP: u8 = 0x02;

/// Errors produced while building or parsing a report.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProtocolError {
    /// The report does not have the expected length.
    #[error("report must be {REPORT_LEN} bytes, got {0}")]
    InvalidLength(usize),

    /// The payload is larger than the payload region.
    #[error("payload must be at most {PAYLOAD_LEN} bytes, got {0}")]
    PayloadTooLarge(usize),

    /// A reply payload is shorter than the command needs.
    #[error("reply payload is too short: need {needed} bytes, got {actual}")]
    PayloadTooShort { needed: usize, actual: usize },

    /// The stored checksum does not match the payload.
    #[error("bad checksum: computed {computed:#04x}, stored {stored:#04x}")]
    Checksum { computed: u8, stored: u8 },

    /// The reply belongs to a different command family.
    #[error("command mismatch: expected {expected:#04x}, got {actual:#04x}")]
    CommandMismatch { expected: u8, actual: u8 },

    /// The device returned a status other than success.
    #[error("device reported status {0:#04x}")]
    DeviceStatus(u8),

    /// A field contains a value that the codec does not know.
    #[error("unknown {field} value {value:#04x}")]
    UnknownValue { field: &'static str, value: u8 },
}

/// One 32-byte configuration report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    bytes: [u8; REPORT_LEN],
}

impl Frame {
    /// Builds a GET request for a command family.
    #[must_use]
    pub fn get(family: u8) -> Self {
        let mut bytes = [0u8; REPORT_LEN];
        bytes[0] = family;

        Self { bytes }
    }

    /// Builds a SET request.
    pub fn set(family: u8, opcode: u8, payload: &[u8]) -> Result<Self, ProtocolError> {
        if payload.len() > PAYLOAD_LEN {
            return Err(ProtocolError::PayloadTooLarge(payload.len()));
        }

        let mut bytes = [0u8; REPORT_LEN];
        bytes[0] = family;
        bytes[2] = SET_MODE;
        bytes[3] = opcode;
        bytes[PAYLOAD_OFFSET..PAYLOAD_OFFSET + payload.len()].copy_from_slice(payload);
        bytes[CHECKSUM_OFFSET] = checksum(&bytes);

        Ok(Self { bytes })
    }

    /// Builds a reply frame. Used by tests and mock transports.
    pub fn reply(family: u8, status: u8, payload: &[u8]) -> Result<Self, ProtocolError> {
        if payload.len() > PAYLOAD_LEN {
            return Err(ProtocolError::PayloadTooLarge(payload.len()));
        }

        let mut bytes = [0u8; REPORT_LEN];
        bytes[0] = family;
        bytes[1] = status;
        bytes[2] = SET_MODE;
        bytes[3] = u8::try_from(payload.len()).unwrap_or(u8::MAX);
        bytes[PAYLOAD_OFFSET..PAYLOAD_OFFSET + payload.len()].copy_from_slice(payload);
        bytes[CHECKSUM_OFFSET] = checksum(&bytes);

        Ok(Self { bytes })
    }

    /// Parses a raw report and validates its checksum.
    pub fn from_bytes(bytes: [u8; REPORT_LEN]) -> Result<Self, ProtocolError> {
        let frame = Self { bytes };
        frame.verify_checksum()?;

        Ok(frame)
    }

    /// Returns the raw report bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8; REPORT_LEN] {
        &self.bytes
    }

    /// Returns the command family in byte 0.
    #[must_use]
    pub fn family(&self) -> u8 {
        self.bytes[0]
    }

    /// Returns the status in byte 1.
    #[must_use]
    pub fn status(&self) -> u8 {
        self.bytes[1]
    }

    /// Returns the mode in byte 2.
    #[must_use]
    pub fn mode(&self) -> u8 {
        self.bytes[2]
    }

    /// Returns the opcode or reply length in byte 3.
    #[must_use]
    pub fn opcode(&self) -> u8 {
        self.bytes[3]
    }

    /// Returns the full 27-byte payload region.
    #[must_use]
    pub fn payload(&self) -> &[u8] {
        &self.bytes[PAYLOAD_OFFSET..CHECKSUM_OFFSET]
    }

    /// Returns the number of meaningful payload bytes declared by a reply.
    ///
    /// Byte 3 carries an opcode in SET requests, so only use this on replies.
    #[must_use]
    pub fn reply_payload_len(&self) -> usize {
        usize::from(self.bytes[3]).min(PAYLOAD_LEN)
    }

    /// Returns the declared meaningful part of a reply payload.
    #[must_use]
    pub fn meaningful_payload(&self) -> &[u8] {
        &self.payload()[..self.reply_payload_len()]
    }

    /// Returns the stored checksum in the last byte.
    #[must_use]
    pub fn stored_checksum(&self) -> u8 {
        self.bytes[CHECKSUM_OFFSET]
    }

    /// Recomputes the checksum and compares it with the stored byte.
    pub fn verify_checksum(&self) -> Result<(), ProtocolError> {
        let computed = checksum(&self.bytes);
        let stored = self.bytes[CHECKSUM_OFFSET];

        if computed == stored {
            Ok(())
        } else {
            Err(ProtocolError::Checksum { computed, stored })
        }
    }

    /// Checks that the frame belongs to the expected command family.
    pub fn require_family(&self, expected: u8) -> Result<(), ProtocolError> {
        if self.family() == expected {
            Ok(())
        } else {
            Err(ProtocolError::CommandMismatch {
                expected,
                actual: self.family(),
            })
        }
    }

    /// Checks that the reply status is success.
    pub fn require_ok_status(&self) -> Result<(), ProtocolError> {
        match self.status() {
            STATUS_OK => Ok(()),
            status => Err(ProtocolError::DeviceStatus(status)),
        }
    }
}

/// Sums the payload region modulo 256.
#[must_use]
pub fn checksum(bytes: &[u8; REPORT_LEN]) -> u8 {
    bytes[PAYLOAD_OFFSET..CHECKSUM_OFFSET]
        .iter()
        .fold(0u8, |sum, &byte| sum.wrapping_add(byte))
}

#[cfg(test)]
mod tests {
    use super::{Frame, GET_MODE, ProtocolError, SET_MODE, STATUS_OK, checksum};
    use crate::{CHECKSUM_OFFSET, PAYLOAD_OFFSET};

    #[test]
    fn get_request_has_zero_header_and_checksum() {
        let frame = Frame::get(0x10);

        assert_eq!(frame.family(), 0x10);
        assert_eq!(frame.status(), 0);
        assert_eq!(frame.mode(), GET_MODE);
        assert_eq!(frame.opcode(), 0);
        assert_eq!(frame.as_bytes()[PAYLOAD_OFFSET], 0);
        assert_eq!(frame.stored_checksum(), 0);
        assert!(frame.verify_checksum().is_ok());
    }

    #[test]
    fn set_request_sets_mode_opcode_and_checksum() {
        let frame = Frame::set(0x02, 0x01, &[0x01]).expect("frame");

        assert_eq!(frame.family(), 0x02);
        assert_eq!(frame.status(), 0);
        assert_eq!(frame.mode(), SET_MODE);
        assert_eq!(frame.opcode(), 0x01);
        assert_eq!(frame.payload()[0], 0x01);
        assert_eq!(frame.stored_checksum(), 0x01);
        assert!(frame.verify_checksum().is_ok());
    }

    #[test]
    fn checksum_ignores_header_bytes() {
        let left = Frame::set(0x02, 0x01, &[0x01, 0x02, 0x03]).expect("frame");
        let right = Frame::set(0x03, 0x25, &[0x01, 0x02, 0x03]).expect("frame");

        assert_eq!(left.stored_checksum(), right.stored_checksum());
    }

    #[test]
    fn rejects_oversized_payload() {
        let error = Frame::set(0x08, 0x01, &[0u8; 28]).expect_err("payload must be rejected");

        assert_eq!(error, ProtocolError::PayloadTooLarge(28));
    }

    #[test]
    fn rejects_bad_checksum() {
        let mut bytes = *Frame::get(0x10).as_bytes();
        bytes[CHECKSUM_OFFSET] = 0xff;

        let error = Frame::from_bytes(bytes).expect_err("checksum must fail");

        assert!(matches!(error, ProtocolError::Checksum { .. }));
    }

    #[test]
    fn reply_exposes_declared_payload_length() {
        let frame = Frame::reply(0x10, STATUS_OK, &[0x01, 0x02, 0x03]).expect("frame");

        assert_eq!(frame.reply_payload_len(), 3);
        assert_eq!(frame.meaningful_payload(), &[0x01, 0x02, 0x03]);
    }

    #[test]
    fn family_mismatch_is_reported() {
        let frame = Frame::get(0x10);
        let error = frame
            .require_family(0x12)
            .expect_err("family must mismatch");

        assert_eq!(
            error,
            ProtocolError::CommandMismatch {
                expected: 0x12,
                actual: 0x10,
            }
        );
    }

    #[test]
    fn checksum_function_matches_frame() {
        let frame = Frame::set(0x03, 0x25, &[0x01, 0x02]).expect("frame");

        assert_eq!(checksum(frame.as_bytes()), frame.stored_checksum());
    }
}
