use std::ffi::CString;
use std::time::{Duration, Instant};

use hidapi::{HidApi, HidDevice};
use openjazz_protocol::{
    BUTTON_TABLE_FAMILY, ButtonTable, DEVICE_INFO_FAMILY, DPI_COLORS_FAMILY, DPI_TABLE_FAMILY,
    DeviceInfo, DpiColors, DpiTable, FIRMWARE_FAMILY, FirmwareBytes, Frame, POWER_FAMILY,
    PowerState, ProtocolError, REPORT_LEN, REPORT_RATE_FAMILY, ReportRate, SENSOR_FAMILY,
    STATUS_ASLEEP, STATUS_NO_MOUSE, STATUS_OK, SensorState,
};

use crate::{Error, ids};

const RETRY_ATTEMPTS: usize = 3;
const RETRY_DELAY: Duration = Duration::from_millis(150);

/// Physical link used by the device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    /// 2.4 GHz receiver.
    Receiver,
    /// USB cable.
    Cable,
}

impl Link {
    /// Returns a human-readable label.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Receiver => "2.4 GHz receiver",
            Self::Cable => "USB cable",
        }
    }

    /// Detects the link from the USB identifiers.
    #[must_use]
    pub fn from_ids(vendor_id: u16, product_id: u16) -> Option<Self> {
        if vendor_id == ids::RECEIVER_VID && product_id == ids::RECEIVER_PID {
            Some(Self::Receiver)
        } else if vendor_id == ids::AJAZZ_VID && ids::WIRED_PIDS.contains(&product_id) {
            Some(Self::Cable)
        } else {
            None
        }
    }
}

/// One HID interface reported by the operating system.
#[derive(Clone, Debug)]
pub struct HidEntry {
    /// USB vendor ID.
    pub vendor_id: u16,
    /// USB product ID.
    pub product_id: u16,
    /// HID interface number.
    pub interface_number: i32,
    /// HID usage page.
    pub usage_page: u16,
    /// HID usage.
    pub usage: u16,
    /// Product string, when available.
    pub product: Option<String>,
    /// Kernel path, for example `/dev/hidraw4`.
    pub path: CString,
    /// Supported link, when the identifiers match.
    pub link: Option<Link>,
    /// Whether this is the supported configuration interface.
    pub is_configuration: bool,
}

/// A supported configuration interface.
#[derive(Clone, Debug)]
pub struct HidCandidate {
    /// USB vendor ID.
    pub vendor_id: u16,
    /// USB product ID.
    pub product_id: u16,
    /// HID interface number.
    pub interface_number: i32,
    /// Product string, when available.
    pub product: Option<String>,
    /// Kernel path, for example `/dev/hidraw4`.
    pub path: CString,
    /// Physical link.
    pub link: Link,
}

impl HidCandidate {
    /// Returns a short description for messages.
    #[must_use]
    pub fn label(&self) -> String {
        format!(
            "{:04x}:{:04x} interface {} ({})",
            self.vendor_id,
            self.product_id,
            self.interface_number,
            self.link.label()
        )
    }
}

/// Lists every HID interface visible to the process.
pub fn list_hid_devices() -> Result<Vec<HidEntry>, Error> {
    let api = HidApi::new()?;

    Ok(api
        .device_list()
        .map(|device| {
            let link = Link::from_ids(device.vendor_id(), device.product_id());

            HidEntry {
                vendor_id: device.vendor_id(),
                product_id: device.product_id(),
                interface_number: device.interface_number(),
                usage_page: device.usage_page(),
                usage: device.usage(),
                product: device.product_string().map(str::to_owned),
                path: device.path().to_owned(),
                link,
                is_configuration: link.is_some()
                    && device.interface_number() == ids::CONFIG_INTERFACE,
            }
        })
        .collect())
}

/// Returns the supported configuration interfaces, cable first.
pub fn discover_supported() -> Result<Vec<HidCandidate>, Error> {
    let api = HidApi::new()?;
    let mut candidates: Vec<_> = api
        .device_list()
        .filter_map(|device| {
            let link = Link::from_ids(device.vendor_id(), device.product_id())?;
            if device.interface_number() != ids::CONFIG_INTERFACE {
                return None;
            }

            Some(HidCandidate {
                vendor_id: device.vendor_id(),
                product_id: device.product_id(),
                interface_number: device.interface_number(),
                product: device.product_string().map(str::to_owned),
                path: device.path().to_owned(),
                link,
            })
        })
        .collect();

    sort_candidates(&mut candidates);

    Ok(candidates)
}

/// Returns the preferred supported configuration interface.
pub fn find_supported() -> Result<HidCandidate, Error> {
    discover_supported()?
        .into_iter()
        .next()
        .ok_or(Error::DeviceNotFound)
}

/// Opens a supported configuration interface.
pub fn open_device(candidate: &HidCandidate) -> Result<Device, Error> {
    let api = HidApi::new()?;
    let handle = api.open_path(&candidate.path)?;

    Ok(Device {
        transport: Box::new(HidTransport(handle)),
        candidate: candidate.clone(),
    })
}

trait Transport: Send {
    fn write(&self, packet: &[u8]) -> Result<usize, Error>;
    fn read_timeout(&self, buffer: &mut [u8], timeout: i32) -> Result<usize, Error>;
}

struct HidTransport(HidDevice);

impl Transport for HidTransport {
    fn write(&self, packet: &[u8]) -> Result<usize, Error> {
        Ok(self.0.write(packet)?)
    }

    fn read_timeout(&self, buffer: &mut [u8], timeout: i32) -> Result<usize, Error> {
        Ok(self.0.read_timeout(buffer, timeout)?)
    }
}

/// An open configuration interface.
pub struct Device {
    transport: Box<dyn Transport>,
    candidate: HidCandidate,
}

impl Device {
    /// Returns the interface that was opened.
    #[must_use]
    pub fn candidate(&self) -> &HidCandidate {
        &self.candidate
    }

    /// Sends a GET request and returns the matching reply only when it succeeds.
    pub fn query(&self, family: u8, timeout: Duration) -> Result<Frame, Error> {
        let frame = self.query_frame(family, timeout)?;

        match frame.status() {
            STATUS_OK => Ok(frame),
            STATUS_NO_MOUSE => Err(Error::MouseNotResponding),
            STATUS_ASLEEP => Err(Error::MouseAsleep),
            status => Err(Error::UnexpectedReply(format!(
                "device status {status:#04x}"
            ))),
        }
    }

    /// Sends a GET request and returns any matching reply, including error
    /// status frames. Useful for diagnostics.
    ///
    /// Retries empty replies and non-success status frames with a short
    /// backoff. The last status frame is returned when every attempt fails.
    pub fn query_frame(&self, family: u8, timeout: Duration) -> Result<Frame, Error> {
        let request = Frame::get(family);
        let mut last_frame = None;

        for attempt in 0..RETRY_ATTEMPTS {
            self.write_frame(&request)?;

            match self.read_frame(family, timeout) {
                Ok(frame) => {
                    if frame.status() == STATUS_OK || attempt + 1 == RETRY_ATTEMPTS {
                        return Ok(frame);
                    }

                    last_frame = Some(frame);
                    std::thread::sleep(RETRY_DELAY);
                }
                Err(Error::Timeout) if attempt + 1 < RETRY_ATTEMPTS => {
                    std::thread::sleep(RETRY_DELAY);
                }
                Err(error) => return Err(error),
            }
        }

        last_frame.ok_or(Error::Timeout)
    }

    /// Reads the next valid report on the configuration interface, regardless
    /// of its command family. Useful for observing unsolicited status frames.
    pub fn read_any(&self, timeout: Duration) -> Result<Frame, Error> {
        let deadline = Instant::now() + timeout;
        let mut buffer = [0u8; 64];

        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(Error::Timeout);
            }

            let timeout_ms = i32::try_from(remaining.as_millis())
                .unwrap_or(i32::MAX)
                .max(1);
            let read = self.transport.read_timeout(&mut buffer, timeout_ms)?;
            if read == 0 {
                continue;
            }

            if let Some(frame) = scan_any_frame(&buffer[..read]) {
                return Ok(frame);
            }
        }
    }

    /// Reads the `0x10` device information.
    pub fn probe(&self, timeout: Duration) -> Result<DeviceInfo, Error> {
        let frame = self.query(DEVICE_INFO_FAMILY, timeout)?;

        Ok(DeviceInfo::parse(&frame)?)
    }

    /// Reads the device information and checks that the device ID is the
    /// expected AJ179 V2 Max (`N625`). Every write path calls this first.
    pub fn verify_identity(&self, timeout: Duration) -> Result<DeviceInfo, Error> {
        let info = self.probe(timeout)?;

        if info.device_id != ids::EXPECTED_DEVICE_ID {
            let actual = info
                .device_id_ascii()
                .unwrap_or_else(|| format!("{:02x?}", info.device_id));
            return Err(Error::UnexpectedReply(format!(
                "expected device ID N625 before writing, got {actual}; refusing to write"
            )));
        }

        Ok(info)
    }

    /// Sends one SET frame (never retried) and verifies it by reading the
    /// setting back. A mismatch is reported instead of blindly retrying,
    /// because the device may have applied the SET even if the reply was lost.
    fn write_verified<T>(
        &self,
        label: &str,
        set_frame: Frame,
        family: u8,
        timeout: Duration,
        expected: &T,
        parse: impl Fn(&Frame) -> Result<T, ProtocolError>,
    ) -> Result<T, Error>
    where
        T: PartialEq + std::fmt::Debug,
    {
        self.verify_identity(timeout)?;
        self.write_frame(&set_frame)?;

        let reply = self.query(family, timeout)?;
        let actual = parse(&reply)?;

        if actual != *expected {
            return Err(Error::UnexpectedReply(format!(
                "{label} read-back mismatch: wrote {expected:?}, read {actual:?}; \
                 the setting may or may not have been applied, \
                 run the read command again before retrying"
            )));
        }

        Ok(actual)
    }

    /// Reads the polling rate (`0x12`).
    pub fn report_rate(&self, timeout: Duration) -> Result<ReportRate, Error> {
        Ok(ReportRate::parse(
            &self.query(REPORT_RATE_FAMILY, timeout)?,
        )?)
    }

    /// Writes the polling rate and verifies it by read-back.
    pub fn set_report_rate(
        &self,
        rate: ReportRate,
        timeout: Duration,
    ) -> Result<ReportRate, Error> {
        self.write_verified(
            "report rate",
            rate.set_frame()?,
            REPORT_RATE_FAMILY,
            timeout,
            &rate,
            ReportRate::parse,
        )
    }

    /// Reads the DPI table (`0x13`). Values are raw device units.
    pub fn dpi_table(&self, timeout: Duration) -> Result<DpiTable, Error> {
        Ok(DpiTable::parse(&self.query(DPI_TABLE_FAMILY, timeout)?)?)
    }

    /// Writes the full DPI table and verifies it by read-back. Callers doing
    /// a read-modify-write must pass back every stage they did not change.
    pub fn set_dpi_table(&self, table: DpiTable, timeout: Duration) -> Result<DpiTable, Error> {
        self.write_verified(
            "DPI table",
            table.set_frame()?,
            DPI_TABLE_FAMILY,
            timeout,
            &table,
            DpiTable::parse,
        )
    }

    /// Reads the DPI stage colours (`0x14`).
    pub fn dpi_colors(&self, timeout: Duration) -> Result<DpiColors, Error> {
        Ok(DpiColors::parse(&self.query(DPI_COLORS_FAMILY, timeout)?)?)
    }

    /// Writes all DPI stage colours and verifies them by read-back.
    pub fn set_dpi_colors(&self, colors: DpiColors, timeout: Duration) -> Result<DpiColors, Error> {
        self.write_verified(
            "DPI colours",
            colors.set_frame()?,
            DPI_COLORS_FAMILY,
            timeout,
            &colors,
            DpiColors::parse,
        )
    }

    /// Reads the power settings (`0x17`).
    pub fn power_state(&self, timeout: Duration) -> Result<PowerState, Error> {
        Ok(PowerState::parse(&self.query(POWER_FAMILY, timeout)?)?)
    }

    /// Writes the power settings and verifies them by read-back.
    pub fn set_power_state(
        &self,
        power: PowerState,
        timeout: Duration,
    ) -> Result<PowerState, Error> {
        self.write_verified(
            "power settings",
            power.set_frame()?,
            POWER_FAMILY,
            timeout,
            &power,
            PowerState::parse,
        )
    }

    /// Reads the sensor settings (`0x16`) as raw payload bytes.
    pub fn sensor_state(&self, timeout: Duration) -> Result<SensorState, Error> {
        Ok(SensorState::parse(&self.query(SENSOR_FAMILY, timeout)?)?)
    }

    /// Writes the sensor settings and verifies them by read-back.
    pub fn set_sensor_state(
        &self,
        sensor: SensorState,
        timeout: Duration,
    ) -> Result<SensorState, Error> {
        self.write_verified(
            "sensor settings",
            sensor.set_frame()?,
            SENSOR_FAMILY,
            timeout,
            &sensor,
            SensorState::parse,
        )
    }

    /// Reads the button table (`0x11`) as raw entries. No write path exists.
    pub fn button_table(&self, timeout: Duration) -> Result<ButtonTable, Error> {
        Ok(ButtonTable::parse(
            &self.query(BUTTON_TABLE_FAMILY, timeout)?,
        )?)
    }

    /// Reads the firmware bytes (`0x20`).
    pub fn firmware_bytes(&self, timeout: Duration) -> Result<FirmwareBytes, Error> {
        Ok(FirmwareBytes::parse(
            &self.query(FIRMWARE_FAMILY, timeout)?,
        )?)
    }

    /// Writes one already-built report.
    ///
    /// The caller is responsible for the command semantics. Use this only for
    /// protocol research or after the command has been validated.
    pub fn write_frame(&self, frame: &Frame) -> Result<(), Error> {
        // HIDAPI always expects a report ID byte, even when the device uses a
        // single unnumbered report.
        let mut packet = [0u8; REPORT_LEN + 1];
        packet[1..].copy_from_slice(frame.as_bytes());

        let written = self.transport.write(&packet)?;
        if written != packet.len() {
            return Err(Error::UnexpectedReply(format!(
                "short HID write: {written} of {} bytes",
                packet.len()
            )));
        }

        Ok(())
    }

    fn read_frame(&self, family: u8, timeout: Duration) -> Result<Frame, Error> {
        let deadline = Instant::now() + timeout;
        let mut buffer = [0u8; 64];
        let mut last_invalid = None;

        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return match last_invalid {
                    Some(bytes) => Err(Error::UnexpectedReply(format!(
                        "reply with invalid checksum: {bytes:02x?}"
                    ))),
                    None => Err(Error::Timeout),
                };
            }

            let timeout_ms = i32::try_from(remaining.as_millis())
                .unwrap_or(i32::MAX)
                .max(1);
            let read = self.transport.read_timeout(&mut buffer, timeout_ms)?;
            if read == 0 {
                continue;
            }

            match scan_frame(&buffer[..read], family) {
                ScanResult::None => {}
                ScanResult::Invalid(bytes) => last_invalid = Some(bytes),
                ScanResult::Frame(frame) => return Ok(frame),
            }
        }
    }
}

fn sort_candidates(candidates: &mut [HidCandidate]) {
    candidates.sort_by_key(|candidate| {
        (
            candidate.link != Link::Cable,
            candidate.interface_number != ids::CONFIG_INTERFACE,
        )
    });
}

enum ScanResult {
    Frame(Frame),
    Invalid([u8; REPORT_LEN]),
    None,
}

fn scan_any_frame(data: &[u8]) -> Option<Frame> {
    if data.len() < REPORT_LEN {
        return None;
    }

    for offset in 0..=data.len() - REPORT_LEN {
        let mut bytes = [0u8; REPORT_LEN];
        bytes.copy_from_slice(&data[offset..offset + REPORT_LEN]);

        // An all-zero report is not a valid command family. Skipping it avoids
        // treating padded or stale buffers as a frame.
        if bytes[0] == 0 {
            continue;
        }

        if let Ok(frame) = Frame::from_bytes(bytes) {
            return Some(frame);
        }
    }

    None
}

fn scan_frame(data: &[u8], family: u8) -> ScanResult {
    if data.len() < REPORT_LEN {
        return ScanResult::None;
    }

    let mut invalid = None;

    for offset in 0..=data.len() - REPORT_LEN {
        let mut bytes = [0u8; REPORT_LEN];
        bytes.copy_from_slice(&data[offset..offset + REPORT_LEN]);

        if bytes[0] != family {
            continue;
        }

        match Frame::from_bytes(bytes) {
            Ok(frame) => return ScanResult::Frame(frame),
            Err(_) => invalid = Some(bytes),
        }
    }

    match invalid {
        Some(bytes) => ScanResult::Invalid(bytes),
        None => ScanResult::None,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::ffi::CString;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use openjazz_protocol::{Frame, REPORT_LEN, STATUS_OK};

    use super::{
        Device, HidCandidate, Link, ScanResult, Transport, scan_any_frame, scan_frame,
        sort_candidates,
    };
    use crate::Error;

    enum MockRead {
        Data(Vec<u8>),
        Timeout,
    }

    struct MockState {
        reads: Mutex<VecDeque<MockRead>>,
        writes: Mutex<Vec<Vec<u8>>>,
    }

    #[derive(Clone)]
    struct MockTransport {
        state: Arc<MockState>,
    }

    impl MockTransport {
        fn new(reads: impl IntoIterator<Item = MockRead>) -> Self {
            Self {
                state: Arc::new(MockState {
                    reads: Mutex::new(reads.into_iter().collect()),
                    writes: Mutex::new(Vec::new()),
                }),
            }
        }

        fn write_count(&self) -> usize {
            self.state.writes.lock().expect("writes").len()
        }

        fn writes(&self) -> Vec<Vec<u8>> {
            self.state.writes.lock().expect("writes").clone()
        }
    }

    impl Transport for MockTransport {
        fn write(&self, packet: &[u8]) -> Result<usize, Error> {
            self.state
                .writes
                .lock()
                .expect("writes")
                .push(packet.to_vec());

            Ok(packet.len())
        }

        fn read_timeout(&self, buffer: &mut [u8], timeout: i32) -> Result<usize, Error> {
            match self.state.reads.lock().expect("reads").pop_front() {
                Some(MockRead::Data(data)) => {
                    buffer[..data.len()].copy_from_slice(&data);
                    Ok(data.len())
                }
                Some(MockRead::Timeout) => {
                    if timeout > 0 {
                        std::thread::sleep(Duration::from_millis(
                            u64::from(timeout.unsigned_abs()) + 5,
                        ));
                    }
                    Ok(0)
                }
                None => Ok(0),
            }
        }
    }

    fn candidate(vendor_id: u16, product_id: u16, interface_number: i32) -> HidCandidate {
        HidCandidate {
            vendor_id,
            product_id,
            interface_number,
            product: Some("test".to_owned()),
            path: CString::new(format!("/dev/hidraw{interface_number}")).expect("path"),
            link: Link::from_ids(vendor_id, product_id).expect("link"),
        }
    }

    fn device_with(mock: &MockTransport) -> Device {
        Device {
            transport: Box::new(mock.clone()),
            candidate: candidate(0x249a, 0x5c2f, 2),
        }
    }

    fn sleep_frame(family: u8) -> Frame {
        let mut bytes = [0u8; REPORT_LEN];
        bytes[0] = family;
        bytes[1] = 0x02;
        bytes[2] = 0xff;
        Frame::from_bytes(bytes).expect("frame")
    }

    #[test]
    fn detects_links_from_ids() {
        assert_eq!(Link::from_ids(0x249a, 0x5c2f), Some(Link::Receiver));
        assert_eq!(Link::from_ids(0x248a, 0x5c2e), Some(Link::Cable));
        assert_eq!(Link::from_ids(0x0000, 0x0000), None);
    }

    #[test]
    fn cable_is_preferred_over_receiver() {
        let mut candidates = vec![candidate(0x249a, 0x5c2f, 2), candidate(0x248a, 0x5c2e, 2)];

        sort_candidates(&mut candidates);

        assert_eq!(candidates[0].link, Link::Cable);
    }

    #[test]
    fn scans_report_with_leading_report_id() {
        let frame = Frame::reply(0x10, STATUS_OK, &[0x01, 0x02]).expect("frame");
        let mut data = vec![0u8; REPORT_LEN + 1];
        data[1..].copy_from_slice(frame.as_bytes());

        let ScanResult::Frame(parsed) = scan_frame(&data, 0x10) else {
            panic!("frame must be found");
        };
        assert_eq!(parsed, frame);
    }

    #[test]
    fn skips_unsolicited_frames() {
        let unsolicited = Frame::reply(0xc0, STATUS_OK, &[]).expect("frame");
        let wanted = Frame::reply(0x10, STATUS_OK, &[0x4e]).expect("frame");
        let mut data = Vec::new();
        data.extend_from_slice(unsolicited.as_bytes());
        data.extend_from_slice(wanted.as_bytes());

        let ScanResult::Frame(parsed) = scan_frame(&data, 0x10) else {
            panic!("frame must be found");
        };
        assert_eq!(parsed, wanted);
    }

    fn data(frame: Frame) -> MockRead {
        MockRead::Data(frame.as_bytes().to_vec())
    }

    fn info_frame(device_id: [u8; 4]) -> Frame {
        let mut payload = [0u8; 11];
        payload[..4].copy_from_slice(&device_id);
        payload[6] = 0x11;
        payload[7] = 0x01;
        Frame::reply(0x10, STATUS_OK, &payload).expect("info frame")
    }

    #[test]
    fn verified_write_reads_back() {
        use openjazz_protocol::ReportRate;

        let mock = MockTransport::new([
            MockRead::Data(info_frame(*b"N625").as_bytes().to_vec()),
            MockRead::Data(
                Frame::reply(0x12, STATUS_OK, &[2])
                    .expect("rate frame")
                    .as_bytes()
                    .to_vec(),
            ),
        ]);
        let device = device_with(&mock);

        let result = device
            .set_report_rate(ReportRate::Hz500, Duration::from_millis(100))
            .expect("verified write");

        assert_eq!(result, ReportRate::Hz500);
        // Identity GET, SET, read-back GET.
        assert_eq!(mock.write_count(), 3);
    }

    #[test]
    fn verified_write_mismatch_does_not_retry_set() {
        use openjazz_protocol::ReportRate;

        let mock = MockTransport::new([
            MockRead::Data(info_frame(*b"N625").as_bytes().to_vec()),
            MockRead::Data(
                Frame::reply(0x12, STATUS_OK, &[4])
                    .expect("rate frame")
                    .as_bytes()
                    .to_vec(),
            ),
        ]);
        let device = device_with(&mock);

        let error = device
            .set_report_rate(ReportRate::Hz500, Duration::from_millis(100))
            .expect_err("mismatch must be reported");

        assert!(
            error.to_string().contains("read-back mismatch"),
            "unexpected error: {error}"
        );
        // Exactly one SET was sent: identity GET + SET + read-back GET.
        assert_eq!(mock.write_count(), 3);
    }

    #[test]
    fn verified_write_refuses_unknown_device_id() {
        use openjazz_protocol::ReportRate;

        let mock = MockTransport::new([MockRead::Data(info_frame(*b"X179").as_bytes().to_vec())]);
        let device = device_with(&mock);

        let error = device
            .set_report_rate(ReportRate::Hz500, Duration::from_millis(100))
            .expect_err("unknown device must be refused");

        assert!(
            error.to_string().contains("refusing to write"),
            "unexpected error: {error}"
        );
        // Only the identity GET went out; no SET was sent.
        assert_eq!(mock.write_count(), 1);
    }

    #[test]
    fn verified_dpi_table_write_reads_back() {
        use openjazz_protocol::{DPI_TABLE_FAMILY, DpiStage, DpiTable};

        let values = [24u16, 44, 76, 82, 81, 86];
        let stages = values.map(|value| DpiStage { x: value, y: value });
        let table = DpiTable {
            active_stage: 0,
            stage_count: 3,
            stages,
        };
        let set_frame = table.set_frame().expect("set frame");
        let reply = Frame::reply(DPI_TABLE_FAMILY, STATUS_OK, &set_frame.payload()[..25])
            .expect("reply frame");
        let mock = MockTransport::new([data(info_frame(*b"N625")), data(reply)]);
        let device = device_with(&mock);

        let result = device
            .set_dpi_table(table, Duration::from_millis(100))
            .expect("verified write");

        assert_eq!(result, table);
        assert_eq!(mock.write_count(), 3);
    }

    #[test]
    fn verified_dpi_colors_write_reads_back() {
        use openjazz_protocol::{DPI_COLORS_FAMILY, DpiColors, Rgb};

        let colors = DpiColors([
            Rgb::new(0xe6, 0x16, 0xe6),
            Rgb::new(0xe0, 0x1d, 0x00),
            Rgb::new(0xff, 0xff, 0x00),
            Rgb::new(0xf7, 0xf7, 0xff),
            Rgb::new(0xff, 0xff, 0x00),
            Rgb::new(0xff, 0x00, 0xff),
        ]);
        let set_frame = colors.set_frame().expect("set frame");
        let reply = Frame::reply(DPI_COLORS_FAMILY, STATUS_OK, &set_frame.payload()[..18])
            .expect("reply frame");
        let mock = MockTransport::new([data(info_frame(*b"N625")), data(reply)]);
        let device = device_with(&mock);

        let result = device
            .set_dpi_colors(colors, Duration::from_millis(100))
            .expect("verified write");

        assert_eq!(result, colors);
        assert_eq!(mock.write_count(), 3);
    }

    #[test]
    fn verified_power_write_reads_back() {
        use openjazz_protocol::{POWER_FAMILY, PowerState};

        let power = PowerState {
            sleep_units: 30,
            wake_on_move: true,
            light_off_on_idle: false,
            debounce_ms: 9,
        };
        // Hardware replies carry a fifth trailing byte; parsing ignores it.
        let reply = Frame::reply(POWER_FAMILY, STATUS_OK, &[30, 1, 0, 9, 0]).expect("reply frame");
        let mock = MockTransport::new([data(info_frame(*b"N625")), data(reply)]);
        let device = device_with(&mock);

        let result = device
            .set_power_state(power, Duration::from_millis(100))
            .expect("verified write");

        assert_eq!(result, power);
        assert_eq!(mock.write_count(), 3);
    }

    #[test]
    fn verified_sensor_write_preserves_untouched_bytes() {
        use openjazz_protocol::{SENSOR_FAMILY, SensorState};

        // Bytes 3-4 have no confirmed meaning; distinctive values prove the
        // SET frame carries them through untouched.
        let sensor = SensorState {
            payload: [0x01, 0x00, 0x01, 0xa5, 0x5a],
        };
        let reply = Frame::reply(SENSOR_FAMILY, STATUS_OK, &sensor.payload).expect("reply frame");
        let mock = MockTransport::new([data(info_frame(*b"N625")), data(reply)]);
        let device = device_with(&mock);

        let result = device
            .set_sensor_state(sensor, Duration::from_millis(100))
            .expect("verified write");

        assert_eq!(result, sensor);
        assert_eq!(mock.write_count(), 3);
        // Packet layout: report ID, family, status, mode, opcode, payload.
        assert_eq!(&mock.writes()[1][5..10], &[0x01, 0x00, 0x01, 0xa5, 0x5a]);
    }

    #[test]
    fn scans_lighting_anomaly_as_invalid() {
        // Captured on 2026-12-16 over the USB cable: the `0x15` reply declared
        // a one-byte payload of zero and ended in `0x01`, which is not the
        // sum of bytes 4..=30 (zero). The scanner must surface it as invalid
        // rather than as a valid frame.
        let mut bytes = [0u8; REPORT_LEN];
        bytes[0] = 0x15;
        bytes[2] = 0x01;
        bytes[3] = 0x01;
        bytes[REPORT_LEN - 1] = 0x01;

        assert!(matches!(scan_frame(&bytes, 0x15), ScanResult::Invalid(_)));
    }

    #[test]
    fn reports_invalid_checksum() {
        let mut bytes = *Frame::get(0x10).as_bytes();
        bytes[31] = 0xff;

        assert!(matches!(scan_frame(&bytes, 0x10), ScanResult::Invalid(_)));
    }

    #[test]
    fn query_retries_sleep_status() {
        let success = Frame::reply(0x12, STATUS_OK, &[0x01]).expect("frame");
        let mock = MockTransport::new([
            MockRead::Data(sleep_frame(0x12).as_bytes().to_vec()),
            MockRead::Data(success.as_bytes().to_vec()),
        ]);
        let device = device_with(&mock);

        let reply = device
            .query(0x12, Duration::from_millis(100))
            .expect("reply");

        assert_eq!(reply, success);
        assert_eq!(mock.write_count(), 2);
    }

    #[test]
    fn query_frame_returns_last_sleep_status() {
        let mock = MockTransport::new([
            MockRead::Data(sleep_frame(0x13).as_bytes().to_vec()),
            MockRead::Data(sleep_frame(0x13).as_bytes().to_vec()),
            MockRead::Data(sleep_frame(0x13).as_bytes().to_vec()),
        ]);
        let device = device_with(&mock);

        let reply = device
            .query_frame(0x13, Duration::from_millis(100))
            .expect("frame");

        assert_eq!(reply.status(), 0x02);
        assert_eq!(mock.write_count(), 3);
    }

    #[test]
    fn query_retries_timeout() {
        let success = Frame::reply(0x12, STATUS_OK, &[0x02]).expect("frame");
        let mock = MockTransport::new([
            MockRead::Timeout,
            MockRead::Timeout,
            MockRead::Data(success.as_bytes().to_vec()),
        ]);
        let device = device_with(&mock);

        let reply = device
            .query(0x12, Duration::from_millis(25))
            .expect("reply");

        assert_eq!(reply, success);
        assert_eq!(mock.write_count(), 3);
    }

    #[test]
    fn read_any_returns_unsolicited_frame() {
        let unsolicited = Frame::reply(0xc0, STATUS_OK, &[]).expect("frame");
        let mock = MockTransport::new([MockRead::Data(unsolicited.as_bytes().to_vec())]);
        let device = device_with(&mock);

        let frame = device.read_any(Duration::from_millis(100)).expect("frame");

        assert_eq!(frame, unsolicited);
    }

    #[test]
    fn read_any_times_out() {
        let mock = MockTransport::new([MockRead::Timeout]);
        let device = device_with(&mock);

        assert!(matches!(
            device.read_any(Duration::from_millis(5)),
            Err(Error::Timeout)
        ));
    }

    #[test]
    fn scans_any_valid_frame() {
        let frame = Frame::reply(0xc0, STATUS_OK, &[]).expect("frame");

        let parsed = scan_any_frame(frame.as_bytes()).expect("frame must be found");
        assert_eq!(parsed, frame);
    }

    #[test]
    fn scan_any_skips_zero_and_invalid_frames() {
        assert!(scan_any_frame(&[0u8; REPORT_LEN]).is_none());

        let mut bytes = *Frame::reply(0x10, STATUS_OK, &[])
            .expect("frame")
            .as_bytes();
        bytes[31] = 0xff;
        assert!(scan_any_frame(&bytes).is_none());
    }

    #[test]
    fn scan_any_tolerates_leading_report_id() {
        let frame = Frame::reply(0x10, STATUS_OK, &[0x01]).expect("frame");
        let mut data = vec![0u8; REPORT_LEN + 1];
        data[1..].copy_from_slice(frame.as_bytes());

        let parsed = scan_any_frame(&data).expect("frame must be found");
        assert_eq!(parsed, frame);
    }

    #[test]
    fn scans_sleep_status_frame() {
        let mut bytes = [0u8; REPORT_LEN];
        bytes[0] = 0x12;
        bytes[1] = 0x02;
        bytes[2] = 0xff;

        let ScanResult::Frame(frame) = scan_frame(&bytes, 0x12) else {
            panic!("status frame must be found");
        };
        assert_eq!(frame.status(), 0x02);
        assert_eq!(frame.opcode(), 0x00);
        assert_eq!(frame.reply_payload_len(), 0);
    }

    #[test]
    fn ignores_short_or_unrelated_data() {
        assert!(matches!(scan_frame(&[0u8; 8], 0x10), ScanResult::None));

        let frame = Frame::reply(0x12, STATUS_OK, &[]).expect("frame");
        assert!(matches!(
            scan_frame(frame.as_bytes(), 0x10),
            ScanResult::None
        ));
    }
}
