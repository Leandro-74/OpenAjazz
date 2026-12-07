//! HID transport and high-level device access for AJAZZ gaming mice.
//!
//! The crate talks to the vendor configuration interface over Linux `hidraw`.
//! The wire format itself lives in `openjazz-protocol` and is independent of
//! this crate.

#![forbid(unsafe_code)]

pub mod device;
pub mod error;
pub mod ids;

pub use device::{
    Device, HidCandidate, HidEntry, Link, discover_supported, find_supported, list_hid_devices,
    open_device,
};
pub use error::Error;
pub use ids::is_supported_ids;
