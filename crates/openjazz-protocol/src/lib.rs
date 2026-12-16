//! Pure wire protocol for AJAZZ gaming mice.
//!
//! This crate has no I/O and no operating-system dependencies. It only builds
//! and parses the reports used by the vendor configuration interface.
//!
//! The first supported device is the AJAZZ AJ179 V2 Max. Its configuration
//! interface uses 32-byte reports without a report ID.

#![forbid(unsafe_code)]

mod commands;
mod frame;
mod settings;

pub use commands::{
    BUTTON_TABLE_FAMILY, ButtonTable, DEVICE_INFO_FAMILY, DeviceInfo, FIRMWARE_FAMILY,
    FirmwareBytes,
};
pub use frame::{
    Frame, GET_MODE, ProtocolError, SET_MODE, STATUS_ASLEEP, STATUS_NO_MOUSE, STATUS_OK, checksum,
};
pub use settings::{
    DPI_COLORS_FAMILY, DPI_COLORS_SET_FAMILY, DPI_COLORS_SET_OPCODE, DPI_TABLE_FAMILY,
    DPI_TABLE_SET_FAMILY, DPI_TABLE_SET_OPCODE, DpiColors, DpiStage, DpiTable, LIGHTING_FAMILY,
    POWER_FAMILY, POWER_SET_FAMILY, POWER_SET_OPCODE, PowerState, REPORT_RATE_FAMILY,
    REPORT_RATE_SET_FAMILY, REPORT_RATE_SET_OPCODE, ReportRate, Rgb, SENSOR_FAMILY,
    SENSOR_SET_FAMILY, SENSOR_SET_OPCODE, SensorState,
};

/// Length of a configuration report, in bytes.
pub const REPORT_LEN: usize = 32;

/// Offset of the payload region inside a report.
pub const PAYLOAD_OFFSET: usize = 4;

/// Length of the payload region inside a report.
pub const PAYLOAD_LEN: usize = 27;

/// Offset of the checksum byte inside a report.
pub const CHECKSUM_OFFSET: usize = REPORT_LEN - 1;
