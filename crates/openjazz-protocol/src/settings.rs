//! Codecs for the settings families.
//!
//! Reply layouts for the polling rate, DPI table, DPI colours, sensor and
//! power settings were captured over the USB cable on 2026-12-16, and the SET
//! builders below were validated on hardware by write/read-back (with the
//! original values restored after each test). They never scale or
//! reinterpret raw device units: DPI scaling for sensor `0x11` and the
//! sensor flag labels remain hypotheses.

use crate::{Frame, ProtocolError};

/// Command family for the polling-rate query.
pub const REPORT_RATE_FAMILY: u8 = 0x12;

/// Command family for the DPI table query.
pub const DPI_TABLE_FAMILY: u8 = 0x13;

/// Command family for the DPI stage colours query.
pub const DPI_COLORS_FAMILY: u8 = 0x14;

/// Command family for the power settings query.
pub const POWER_FAMILY: u8 = 0x17;

/// Command family for the lighting query.
///
/// The reply captured on 2026-12-16 declared a one-byte payload and carried
/// a checksum byte that does not match the payload sum, so no lighting codec
/// is implemented yet. See `docs/PITFALLS.md`.
pub const LIGHTING_FAMILY: u8 = 0x15;

/// Command family for the sensor settings query.
pub const SENSOR_FAMILY: u8 = 0x16;

/// Command family for a sensor settings SET request.
pub const SENSOR_SET_FAMILY: u8 = 0x06;

/// Byte 3 of a sensor settings SET request.
pub const SENSOR_SET_OPCODE: u8 = 0x05;

/// Command family and opcode for a polling-rate SET request.
pub const REPORT_RATE_SET_FAMILY: u8 = 0x02;
/// Opcode for a polling-rate SET request.
pub const REPORT_RATE_SET_OPCODE: u8 = 0x01;

/// Command family and opcode for a DPI table SET request.
pub const DPI_TABLE_SET_FAMILY: u8 = 0x03;
/// Opcode for a DPI table SET request.
pub const DPI_TABLE_SET_OPCODE: u8 = 0x25;

/// Command family and opcode for DPI colours SET request.
pub const DPI_COLORS_SET_FAMILY: u8 = 0x04;
/// Opcode for a DPI colours SET request.
pub const DPI_COLORS_SET_OPCODE: u8 = 0x12;

/// Command family and opcode for a power settings SET request.
pub const POWER_SET_FAMILY: u8 = 0x07;
/// Opcode for a power settings SET request.
pub const POWER_SET_OPCODE: u8 = 0x04;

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

        if frame.reply_payload_len() < 1 {
            return Err(ProtocolError::PayloadTooShort {
                needed: 1,
                actual: frame.reply_payload_len(),
            });
        }

        let value = frame.payload()[0];
        Self::from_interval(value).ok_or(ProtocolError::UnknownValue {
            field: "report rate",
            value,
        })
    }

    /// Builds the SET request for this rate.
    pub fn set_frame(self) -> Result<Frame, ProtocolError> {
        Frame::set(
            REPORT_RATE_SET_FAMILY,
            REPORT_RATE_SET_OPCODE,
            &[self.interval()],
        )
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

        if frame.reply_payload_len() < 25 {
            return Err(ProtocolError::PayloadTooShort {
                needed: 25,
                actual: frame.reply_payload_len(),
            });
        }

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

    /// Builds the SET request mirroring the reply layout.
    pub fn set_frame(self) -> Result<Frame, ProtocolError> {
        if usize::from(self.active_stage) >= Self::STAGE_COUNT {
            return Err(ProtocolError::UnknownValue {
                field: "active DPI stage",
                value: self.active_stage,
            });
        }

        if self.stage_count == 0 || usize::from(self.stage_count) > Self::STAGE_COUNT {
            return Err(ProtocolError::UnknownValue {
                field: "DPI stage count",
                value: self.stage_count,
            });
        }

        let mut payload = [0u8; 25];
        payload[0] = (self.active_stage << 4) | self.stage_count;
        for (index, stage) in self.stages.iter().enumerate() {
            let offset = 1 + index * 4;
            payload[offset..offset + 2].copy_from_slice(&stage.x.to_le_bytes());
            payload[offset + 2..offset + 4].copy_from_slice(&stage.y.to_le_bytes());
        }

        Frame::set(DPI_TABLE_SET_FAMILY, DPI_TABLE_SET_OPCODE, &payload)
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

        if frame.reply_payload_len() < 18 {
            return Err(ProtocolError::PayloadTooShort {
                needed: 18,
                actual: frame.reply_payload_len(),
            });
        }

        let payload = frame.payload();
        let mut colors = [Rgb::new(0, 0, 0); Self::COUNT];

        for (index, color) in colors.iter_mut().enumerate() {
            let offset = index * 3;
            *color = Rgb::new(payload[offset], payload[offset + 1], payload[offset + 2]);
        }

        Ok(Self(colors))
    }

    /// Builds the SET request mirroring the reply layout.
    pub fn set_frame(self) -> Result<Frame, ProtocolError> {
        let mut payload = [0u8; 18];
        for (index, color) in self.0.iter().enumerate() {
            let offset = index * 3;
            payload[offset] = color.r;
            payload[offset + 1] = color.g;
            payload[offset + 2] = color.b;
        }

        Frame::set(DPI_COLORS_SET_FAMILY, DPI_COLORS_SET_OPCODE, &payload)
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

        if frame.reply_payload_len() < 4 {
            return Err(ProtocolError::PayloadTooShort {
                needed: 4,
                actual: frame.reply_payload_len(),
            });
        }

        let payload = frame.payload();

        Ok(Self {
            sleep_units: payload[0],
            wake_on_move: payload[1] != 0,
            light_off_on_idle: payload[2] != 0,
            debounce_ms: payload[3],
        })
    }

    /// Builds the SET request mirroring the reply layout.
    pub fn set_frame(self) -> Result<Frame, ProtocolError> {
        Frame::set(
            POWER_SET_FAMILY,
            POWER_SET_OPCODE,
            &[
                self.sleep_units,
                u8::from(self.wake_on_move),
                u8::from(self.light_off_on_idle),
                self.debounce_ms,
            ],
        )
    }
}

/// Sensor settings as the five raw payload bytes of a `0x16` reply.
///
/// Only the first byte is treated as a named field here: public notes for a
/// sibling model identify it as the lift-off distance level (1 = low,
/// 2 = high). Bytes 1 and 2 are exposed as hypothesis-labelled motion-sync
/// and angle-snap flags, and bytes 3 and 4 are preserved untouched. The SET
/// builder mirrors the reply payload byte for byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SensorState {
    /// The five meaningful payload bytes, preserved exactly.
    pub payload: [u8; 5],
}

impl SensorState {
    /// Parses a `0x16` reply.
    pub fn parse(frame: &Frame) -> Result<Self, ProtocolError> {
        frame.require_family(SENSOR_FAMILY)?;
        frame.require_ok_status()?;

        if frame.reply_payload_len() < 5 {
            return Err(ProtocolError::PayloadTooShort {
                needed: 5,
                actual: frame.reply_payload_len(),
            });
        }

        let payload = frame.payload();
        Ok(Self {
            payload: [payload[0], payload[1], payload[2], payload[3], payload[4]],
        })
    }

    /// Lift-off distance level (raw byte 0; 1 = low, 2 = high, hypothesis).
    #[must_use]
    pub const fn lift_off(self) -> u8 {
        self.payload[0]
    }

    /// Motion-sync flag (raw byte 1, hypothesis from public notes).
    #[must_use]
    pub const fn motion_sync(self) -> bool {
        self.payload[1] != 0
    }

    /// Angle-snap flag (raw byte 2, hypothesis from public notes).
    #[must_use]
    pub const fn angle_snap(self) -> bool {
        self.payload[2] != 0
    }

    /// Builds the SET request mirroring the reply layout.
    pub fn set_frame(self) -> Result<Frame, ProtocolError> {
        Frame::set(SENSOR_SET_FAMILY, SENSOR_SET_OPCODE, &self.payload)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        DPI_COLORS_FAMILY, DPI_COLORS_SET_FAMILY, DPI_COLORS_SET_OPCODE, DPI_TABLE_FAMILY,
        DPI_TABLE_SET_FAMILY, DPI_TABLE_SET_OPCODE, DpiColors, DpiStage, DpiTable, POWER_FAMILY,
        POWER_SET_FAMILY, POWER_SET_OPCODE, PowerState, REPORT_RATE_FAMILY, REPORT_RATE_SET_FAMILY,
        REPORT_RATE_SET_OPCODE, ReportRate, Rgb, SENSOR_FAMILY, SENSOR_SET_FAMILY,
        SENSOR_SET_OPCODE, SensorState,
    };
    use crate::{Frame, ProtocolError, SET_MODE, STATUS_OK};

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
    fn rejects_zero_dpi_stage_count() {
        let mut payload = [0u8; 27];
        payload[0] = 0x00;

        let frame = Frame::reply(DPI_TABLE_FAMILY, STATUS_OK, &payload).expect("frame");

        assert!(matches!(
            DpiTable::parse(&frame),
            Err(ProtocolError::UnknownValue {
                field: "DPI stage count",
                value: 0,
            })
        ));
    }

    #[test]
    fn rejects_short_declared_payloads() {
        // Each reply declares fewer bytes than its codec reads. The rest of
        // the 27-byte payload region is zero, so only the declared length
        // protects the fixed-offset reads below it.
        let rate = Frame::reply(REPORT_RATE_FAMILY, STATUS_OK, &[]).expect("frame");
        assert_eq!(
            ReportRate::parse(&rate),
            Err(ProtocolError::PayloadTooShort {
                needed: 1,
                actual: 0,
            })
        );

        let dpi = Frame::reply(DPI_TABLE_FAMILY, STATUS_OK, &[0x03]).expect("frame");
        assert_eq!(
            DpiTable::parse(&dpi),
            Err(ProtocolError::PayloadTooShort {
                needed: 25,
                actual: 1,
            })
        );

        let colors = Frame::reply(DPI_COLORS_FAMILY, STATUS_OK, &[0u8; 17]).expect("frame");
        assert_eq!(
            DpiColors::parse(&colors),
            Err(ProtocolError::PayloadTooShort {
                needed: 18,
                actual: 17,
            })
        );

        let power = Frame::reply(POWER_FAMILY, STATUS_OK, &[30, 1, 0]).expect("frame");
        assert_eq!(
            PowerState::parse(&power),
            Err(ProtocolError::PayloadTooShort {
                needed: 4,
                actual: 3,
            })
        );

        let sensor = Frame::reply(SENSOR_FAMILY, STATUS_OK, &[0x02, 0x00]).expect("frame");
        assert_eq!(
            SensorState::parse(&sensor),
            Err(ProtocolError::PayloadTooShort {
                needed: 5,
                actual: 2,
            })
        );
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

    #[test]
    fn parses_hardware_settings_fixtures() {
        // Captured from an AJAZZ AJ179 V2 Max on 2026-12-16 over the USB cable
        // (248a:5d2e, interface 2), in one `info` session.

        let rate = Frame::from_bytes([
            0x12, 0x00, 0x01, 0x01, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x04,
        ])
        .expect("rate fixture");
        assert_eq!(ReportRate::parse(&rate).expect("rate"), ReportRate::Hz250);

        let dpi = Frame::from_bytes([
            0x13, 0x00, 0x01, 0x19, 0x03, 0x18, 0x00, 0x18, 0x00, 0x2c, 0x00, 0x2c, 0x00, 0x4c,
            0x00, 0x4c, 0x00, 0x52, 0x00, 0x52, 0x00, 0x51, 0x00, 0x51, 0x00, 0x56, 0x00, 0x56,
            0x00, 0x00, 0x00, 0x15,
        ])
        .expect("dpi fixture");
        let table = DpiTable::parse(&dpi).expect("dpi table");
        assert_eq!(table.active_stage, 0);
        assert_eq!(table.stage_count, 3);
        assert_eq!(table.stages.map(|stage| stage.x), [24, 44, 76, 82, 81, 86]);
        assert!(table.stages.iter().all(|stage| stage.x == stage.y));

        let colors = Frame::from_bytes([
            0x14, 0x00, 0x01, 0x12, 0xe6, 0x16, 0xe6, 0xe0, 0x1d, 0x00, 0xff, 0xff, 0x00, 0xf7,
            0xf7, 0xff, 0xff, 0xff, 0x00, 0xff, 0x00, 0xff, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0xc6,
        ])
        .expect("colors fixture");
        let colors = DpiColors::parse(&colors).expect("colors");
        assert_eq!(colors.0[0], Rgb::new(0xe6, 0x16, 0xe6));
        assert_eq!(colors.0[5], Rgb::new(0xff, 0x00, 0xff));

        let sensor = Frame::from_bytes([
            0x16, 0x00, 0x01, 0x05, 0x02, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x03,
        ])
        .expect("sensor fixture");
        let sensor = SensorState::parse(&sensor).expect("sensor");
        assert_eq!(sensor.payload, [0x02, 0x00, 0x00, 0x01, 0x00]);
        assert_eq!(sensor.lift_off(), 2);

        let power = Frame::from_bytes([
            0x17, 0x00, 0x01, 0x05, 0x1e, 0x01, 0x00, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x27,
        ])
        .expect("power fixture");
        let power = PowerState::parse(&power).expect("power");
        assert_eq!(
            power,
            PowerState {
                sleep_units: 30,
                wake_on_move: true,
                light_off_on_idle: false,
                debounce_ms: 8,
            }
        );
    }

    #[test]
    fn builds_sensor_set_frame() {
        let sensor = SensorState {
            payload: [0x02, 0x01, 0x00, 0x01, 0x00],
        };
        let frame = sensor.set_frame().expect("set frame");

        assert_eq!(frame.family(), SENSOR_SET_FAMILY);
        assert_eq!(frame.opcode(), SENSOR_SET_OPCODE);
        assert_eq!(&frame.payload()[..5], &[0x02, 0x01, 0x00, 0x01, 0x00]);
    }

    #[test]
    fn sensor_flag_accessors_follow_payload_bytes() {
        let sensor = SensorState {
            payload: [0x02, 0x01, 0x00, 0x01, 0x00],
        };
        assert!(sensor.motion_sync());
        assert!(!sensor.angle_snap());

        let sensor = SensorState {
            payload: [0x02, 0x00, 0x01, 0x01, 0x00],
        };
        assert!(!sensor.motion_sync());
        assert!(sensor.angle_snap());
    }

    #[test]
    fn builds_report_rate_set_frames() {
        for rate in ReportRate::ALL {
            let frame = rate.set_frame().expect("set frame");

            assert_eq!(frame.family(), REPORT_RATE_SET_FAMILY);
            assert_eq!(frame.mode(), SET_MODE);
            assert_eq!(frame.opcode(), REPORT_RATE_SET_OPCODE);
            assert_eq!(frame.payload()[0], rate.interval());
            assert!(frame.verify_checksum().is_ok());

            let reply = Frame::reply(REPORT_RATE_FAMILY, STATUS_OK, &frame.payload()[..1])
                .expect("reply frame");
            assert_eq!(ReportRate::parse(&reply).expect("rate"), rate);
        }
    }

    #[test]
    fn builds_dpi_table_set_frame() {
        let values = [4u16, 8, 12, 16, 24, 32];
        let stages = values.map(|value| DpiStage { x: value, y: value });
        let table = DpiTable {
            active_stage: 2,
            stage_count: 5,
            stages,
        };

        let frame = table.set_frame().expect("set frame");
        assert_eq!(frame.family(), DPI_TABLE_SET_FAMILY);
        assert_eq!(frame.mode(), SET_MODE);
        assert_eq!(frame.opcode(), DPI_TABLE_SET_OPCODE);
        assert_eq!(frame.payload()[0], 0x25);
        assert!(frame.verify_checksum().is_ok());

        let reply =
            Frame::reply(DPI_TABLE_FAMILY, STATUS_OK, &frame.payload()[..25]).expect("reply frame");
        assert_eq!(DpiTable::parse(&reply).expect("table"), table);
    }

    #[test]
    fn builds_hardware_dpi_active_stage_frames() {
        // Sent via `raw` on 2026-12-27 over the USB cable to switch the
        // active stage to stage 2 while preserving the baseline table; the
        // read-back showed active stage 2 with stages and count unchanged.
        // The baseline frame (flags 0x03) then restored stage 1.
        let values = [24u16, 44, 76, 82, 81, 86];
        let stages = values.map(|value| DpiStage { x: value, y: value });
        let table = DpiTable {
            active_stage: 1,
            stage_count: 3,
            stages,
        };

        let set_frame = table.set_frame().expect("set frame");
        assert_eq!(
            set_frame.as_bytes(),
            &[
                0x03, 0x00, 0x01, 0x25, 0x13, 0x18, 0x00, 0x18, 0x00, 0x2c, 0x00, 0x2c, 0x00, 0x4c,
                0x00, 0x4c, 0x00, 0x52, 0x00, 0x52, 0x00, 0x51, 0x00, 0x51, 0x00, 0x56, 0x00, 0x56,
                0x00, 0x00, 0x00, 0x25,
            ]
        );

        let reply = Frame::from_bytes([
            0x13, 0x00, 0x01, 0x19, 0x13, 0x18, 0x00, 0x18, 0x00, 0x2c, 0x00, 0x2c, 0x00, 0x4c,
            0x00, 0x4c, 0x00, 0x52, 0x00, 0x52, 0x00, 0x51, 0x00, 0x51, 0x00, 0x56, 0x00, 0x56,
            0x00, 0x00, 0x00, 0x25,
        ])
        .expect("reply fixture");
        assert_eq!(DpiTable::parse(&reply).expect("table"), table);
    }

    #[test]
    fn rejects_invalid_dpi_table_set_frame() {
        let base = DpiTable {
            active_stage: 6,
            stage_count: 6,
            stages: [DpiStage::default(); 6],
        };
        assert_eq!(
            base.set_frame(),
            Err(ProtocolError::UnknownValue {
                field: "active DPI stage",
                value: 6,
            })
        );

        let base = DpiTable {
            active_stage: 0,
            stage_count: 7,
            stages: [DpiStage::default(); 6],
        };
        assert_eq!(
            base.set_frame(),
            Err(ProtocolError::UnknownValue {
                field: "DPI stage count",
                value: 7,
            })
        );
    }

    #[test]
    fn builds_dpi_colors_set_frame() {
        let colors = DpiColors([
            Rgb::new(0xff, 0, 0),
            Rgb::new(0, 0xff, 0),
            Rgb::new(0, 0, 0xff),
            Rgb::new(0xff, 0xff, 0xff),
            Rgb::new(0xff, 0, 0xff),
            Rgb::new(0, 0xff, 0xff),
        ]);

        let frame = colors.set_frame().expect("set frame");
        assert_eq!(frame.family(), DPI_COLORS_SET_FAMILY);
        assert_eq!(frame.mode(), SET_MODE);
        assert_eq!(frame.opcode(), DPI_COLORS_SET_OPCODE);
        assert_eq!(&frame.payload()[..3], &[0xff, 0, 0]);
        assert!(frame.verify_checksum().is_ok());

        let reply = Frame::reply(DPI_COLORS_FAMILY, STATUS_OK, &frame.payload()[..18])
            .expect("reply frame");
        assert_eq!(DpiColors::parse(&reply).expect("colours"), colors);
    }

    #[test]
    fn builds_power_set_frame() {
        let power = PowerState {
            sleep_units: 30,
            wake_on_move: true,
            light_off_on_idle: false,
            debounce_ms: 8,
        };

        let frame = power.set_frame().expect("set frame");
        assert_eq!(frame.family(), POWER_SET_FAMILY);
        assert_eq!(frame.mode(), SET_MODE);
        assert_eq!(frame.opcode(), POWER_SET_OPCODE);
        assert_eq!(&frame.payload()[..4], &[30, 1, 0, 8]);
        assert!(frame.verify_checksum().is_ok());

        let reply =
            Frame::reply(POWER_FAMILY, STATUS_OK, &frame.payload()[..4]).expect("reply frame");
        assert_eq!(PowerState::parse(&reply).expect("power"), power);
    }
}
