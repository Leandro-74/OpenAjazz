//! Read-only codecs for the settings reply families.
//!
//! The layouts below are the working hypothesis until the first replies are
//! captured on hardware. They never scale or reinterpret raw device units.

use crate::{Frame, ProtocolError};

/// Command family for the polling-rate query.
pub const REPORT_RATE_FAMILY: u8 = 0x12;

/// Command family for the DPI table query.
pub const DPI_TABLE_FAMILY: u8 = 0x13;

/// Command family for the DPI stage colours query.
pub const DPI_COLORS_FAMILY: u8 = 0x14;

/// Command family for the power settings query.
pub const POWER_FAMILY: u8 = 0x17;

/// Polling rate supported by the AJ179 V2 Max.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportRate {
    /// 125 Hz.
    Hz125,
    /// 250 Hz.
    Hz250,
    /// 500 Hz.
    Hz500,
    /// 1000 Hz.
    Hz1000,
}

impl ReportRate {
    /// All rates supported by the first device.
    pub const ALL: [Self; 4] = [Self::Hz125, Self::Hz250, Self::Hz500, Self::Hz1000];

    /// Returns the rate in hertz.
    #[must_use]
    pub const fn hz(self) -> u16 {
        match self {
            Self::Hz125 => 125,
            Self::Hz250 => 250,
            Self::Hz500 => 500,
            Self::Hz1000 => 1000,
        }
    }

    /// Returns the raw interval in milliseconds used by the device.
    #[must_use]
    pub const fn interval(self) -> u8 {
        match self {
            Self::Hz125 => 8,
            Self::Hz250 => 4,
            Self::Hz500 => 2,
            Self::Hz1000 => 1,
        }
    }

    /// Parses the raw interval from a `0x12` reply.
    #[must_use]
    pub const fn from_interval(value: u8) -> Option<Self> {
        match value {
            8 => Some(Self::Hz125),
            4 => Some(Self::Hz250),
            2 => Some(Self::Hz500),
            1 => Some(Self::Hz1000),
            _ => None,
        }
    }

    /// Parses a `0x12` reply.
    pub fn parse(frame: &Frame) -> Result<Self, ProtocolError> {
        frame.require_family(REPORT_RATE_FAMILY)?;
        frame.require_ok_status()?;

        let value = frame.payload()[0];
        Self::from_interval(value).ok_or(ProtocolError::UnknownValue {
            field: "report rate",
            value,
        })
    }
}

/// One DPI stage. The values are raw device units.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DpiStage {
    /// Raw X value.
    pub x: u16,
    /// Raw Y value.
    pub y: u16,
}

/// Six-stage DPI table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DpiTable {
    /// Active stage, zero-based.
    pub active_stage: u8,
    /// Number of stages used by the DPI button.
    pub stage_count: u8,
    /// Six raw stages.
    pub stages: [DpiStage; Self::STAGE_COUNT],
}

impl DpiTable {
    /// Number of stages stored by the device.
    pub const STAGE_COUNT: usize = 6;

    /// Parses a `0x13` reply.
    pub fn parse(frame: &Frame) -> Result<Self, ProtocolError> {
        frame.require_family(DPI_TABLE_FAMILY)?;
        frame.require_ok_status()?;

        let payload = frame.payload();
        let flags = payload[0];
        let active_stage = flags >> 4;
        let stage_count = flags & 0x0f;

        if usize::from(active_stage) >= Self::STAGE_COUNT {
            return Err(ProtocolError::UnknownValue {
                field: "active DPI stage",
                value: active_stage,
            });
        }

        if stage_count == 0 || usize::from(stage_count) > Self::STAGE_COUNT {
            return Err(ProtocolError::UnknownValue {
                field: "DPI stage count",
                value: stage_count,
            });
        }

        let mut stages = [DpiStage::default(); Self::STAGE_COUNT];
        for (index, stage) in stages.iter_mut().enumerate() {
            let offset = 1 + index * 4;
            stage.x = u16::from_le_bytes([payload[offset], payload[offset + 1]]);
            stage.y = u16::from_le_bytes([payload[offset + 2], payload[offset + 3]]);
        }

        Ok(Self {
            active_stage,
            stage_count,
            stages,
        })
    }
}

/// One RGB colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    /// Red channel.
    pub r: u8,
    /// Green channel.
    pub g: u8,
    /// Blue channel.
    pub b: u8,
}

impl Rgb {
    /// Builds a colour.
    #[must_use]
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Formats the colour as `#rrggbb`.
    #[must_use]
    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

/// Six DPI stage indicator colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DpiColors(pub [Rgb; DpiColors::COUNT]);

impl DpiColors {
    /// Number of colours stored by the device.
    pub const COUNT: usize = 6;

    /// Parses a `0x14` reply.
    pub fn parse(frame: &Frame) -> Result<Self, ProtocolError> {
        frame.require_family(DPI_COLORS_FAMILY)?;
        frame.require_ok_status()?;

        let payload = frame.payload();
        let mut colors = [Rgb::new(0, 0, 0); Self::COUNT];

        for (index, color) in colors.iter_mut().enumerate() {
            let offset = index * 3;
            *color = Rgb::new(payload[offset], payload[offset + 1], payload[offset + 2]);
        }

        Ok(Self(colors))
    }
}

/// Power and debounce settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PowerState {
    /// Sleep timer in 10-second units.
    pub sleep_units: u8,
    /// Wake the mouse on movement.
    pub wake_on_move: bool,
    /// Turn the light off when the mouse is idle.
    pub light_off_on_idle: bool,
    /// Button debounce in milliseconds.
    pub debounce_ms: u8,
}

impl PowerState {
    /// Parses a `0x17` reply.
    pub fn parse(frame: &Frame) -> Result<Self, ProtocolError> {
        frame.require_family(POWER_FAMILY)?;
        frame.require_ok_status()?;

        let payload = frame.payload();

        Ok(Self {
            sleep_units: payload[0],
            wake_on_move: payload[1] != 0,
            light_off_on_idle: payload[2] != 0,
            debounce_ms: payload[3],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        DPI_COLORS_FAMILY, DPI_TABLE_FAMILY, DpiColors, DpiStage, DpiTable, POWER_FAMILY,
        PowerState, REPORT_RATE_FAMILY, ReportRate, Rgb,
    };
    use crate::{Frame, ProtocolError, STATUS_OK};

    #[test]
    fn parses_supported_report_rates() {
        for rate in ReportRate::ALL {
            let frame =
                Frame::reply(REPORT_RATE_FAMILY, STATUS_OK, &[rate.interval()]).expect("frame");
            assert_eq!(ReportRate::parse(&frame).expect("rate"), rate);
        }
    }

    #[test]
    fn rejects_unknown_report_rate() {
        let frame = Frame::reply(REPORT_RATE_FAMILY, STATUS_OK, &[0x03]).expect("frame");

        assert!(matches!(
            ReportRate::parse(&frame),
            Err(ProtocolError::UnknownValue {
                field: "report rate",
                value: 0x03
            })
        ));
    }

    #[test]
    fn parses_dpi_table() {
        let values = [4u16, 8, 12, 16, 24, 32];
        let mut payload = [0u8; 27];
        payload[0] = 0x25;

        for (index, value) in values.iter().enumerate() {
            let offset = 1 + index * 4;
            payload[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
            payload[offset + 2..offset + 4].copy_from_slice(&value.to_le_bytes());
        }

        let frame = Frame::reply(DPI_TABLE_FAMILY, STATUS_OK, &payload).expect("frame");
        let table = DpiTable::parse(&frame).expect("table");

        assert_eq!(table.active_stage, 2);
        assert_eq!(table.stage_count, 5);
        assert_eq!(table.stages[0], DpiStage { x: 4, y: 4 });
        assert_eq!(table.stages[5], DpiStage { x: 32, y: 32 });
    }

    #[test]
    fn rejects_invalid_dpi_flags() {
        let mut payload = [0u8; 27];
        payload[0] = 0x60;

        let frame = Frame::reply(DPI_TABLE_FAMILY, STATUS_OK, &payload).expect("frame");

        assert!(matches!(
            DpiTable::parse(&frame),
            Err(ProtocolError::UnknownValue {
                field: "active DPI stage",
                ..
            })
        ));
    }

    #[test]
    fn parses_dpi_colors() {
        let payload = [
            0xff, 0x00, 0x00, 0x00, 0xff, 0x00, 0x00, 0x00, 0xff, 0x00, 0xff, 0xff, 0xff, 0xff,
            0x00, 0xff, 0x00, 0xff,
        ];
        let frame = Frame::reply(DPI_COLORS_FAMILY, STATUS_OK, &payload).expect("frame");
        let colors = DpiColors::parse(&frame).expect("colours");

        assert_eq!(colors.0[0], Rgb::new(0xff, 0x00, 0x00));
        assert_eq!(colors.0[5], Rgb::new(0xff, 0x00, 0xff));
    }

    #[test]
    fn parses_power_state() {
        let frame = Frame::reply(POWER_FAMILY, STATUS_OK, &[30, 1, 0, 8]).expect("frame");
        let power = PowerState::parse(&frame).expect("power");

        assert_eq!(power.sleep_units, 30);
        assert!(power.wake_on_move);
        assert!(!power.light_off_on_idle);
        assert_eq!(power.debounce_ms, 8);
    }
}
