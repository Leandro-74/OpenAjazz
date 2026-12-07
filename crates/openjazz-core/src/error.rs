use thiserror::Error;

/// Errors returned by the HID transport and the high-level device API.
#[derive(Debug, Error)]
pub enum Error {
    /// No supported device or configuration interface was found.
    #[error(
        "no supported AJAZZ device found; connect the AJ179 V2 Max over USB or the 2.4 GHz receiver"
    )]
    DeviceNotFound,

    /// The device exists, but opening it was denied.
    #[error(
        "permission denied opening the HID device; install packaging/99-openjazz.rules and reconnect the device"
    )]
    PermissionDenied,

    /// The receiver reports that the mouse is asleep or not connected.
    #[error("the mouse is asleep; move it and try again")]
    MouseAsleep,

    /// The receiver reached the mouse, but the mouse did not answer.
    #[error("the receiver reached the mouse but it did not answer; move the mouse and try again")]
    MouseNotResponding,

    /// No reply arrived before the deadline.
    #[error("timed out waiting for a reply; move the mouse and try again")]
    Timeout,

    /// A reply was received, but it does not match the expected shape.
    #[error("unexpected reply: {0}")]
    UnexpectedReply(String),

    /// Invalid command-line input.
    #[error("{0}")]
    InvalidInput(String),

    /// The reply violates the wire protocol.
    #[error(transparent)]
    Protocol(#[from] openjazz_protocol::ProtocolError),

    /// The HID layer failed.
    #[error("HID error: {0}")]
    Hid(hidapi::HidError),
}

impl From<hidapi::HidError> for Error {
    fn from(error: hidapi::HidError) -> Self {
        if let hidapi::HidError::IoError { error } = &error
            && error.kind() == std::io::ErrorKind::PermissionDenied
        {
            return Self::PermissionDenied;
        }

        if let hidapi::HidError::HidApiError { message } = &error
            && message.to_ascii_lowercase().contains("permission denied")
        {
            return Self::PermissionDenied;
        }

        Self::Hid(error)
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use hidapi::HidError;

    use super::Error;

    #[test]
    fn maps_permission_denied() {
        let hid = HidError::IoError {
            error: io::Error::from(io::ErrorKind::PermissionDenied),
        };

        assert!(matches!(Error::from(hid), Error::PermissionDenied));
    }

    #[test]
    fn maps_hidapi_permission_message() {
        let hid = HidError::HidApiError {
            message: "Failed to open a device with path '/dev/hidraw4': Permission denied"
                .to_owned(),
        };

        assert!(matches!(Error::from(hid), Error::PermissionDenied));
    }

    #[test]
    fn keeps_other_hid_errors() {
        let hid = HidError::IoError {
            error: io::Error::from(io::ErrorKind::BrokenPipe),
        };

        assert!(matches!(Error::from(hid), Error::Hid(_)));
    }
}
