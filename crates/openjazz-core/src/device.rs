use std::ffi::CString;
use std::time::{Duration, Instant};

use hidapi::{HidApi, HidDevice};
use openjazz_protocol::{
    DEVICE_INFO_FAMILY, DeviceInfo, Frame, REPORT_LEN, STATUS_ASLEEP, STATUS_NO_MOUSE, STATUS_OK,
};

use crate::{Error, ids};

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
        handle,
        candidate: candidate.clone(),
    })
}

/// An open configuration interface.
pub struct Device {
    handle: HidDevice,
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
    pub fn query_frame(&self, family: u8, timeout: Duration) -> Result<Frame, Error> {
        let request = Frame::get(family);
        self.write_frame(&request)?;
        self.read_frame(family, timeout)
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
            let read = self.handle.read_timeout(&mut buffer, timeout_ms)?;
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

    /// Writes one already-built report.
    ///
    /// The caller is responsible for the command semantics. Use this only for
    /// protocol research or after the command has been validated.
    pub fn write_frame(&self, frame: &Frame) -> Result<(), Error> {
        // HIDAPI always expects a report ID byte, even when the device uses a
        // single unnumbered report.
        let mut packet = [0u8; REPORT_LEN + 1];
        packet[1..].copy_from_slice(frame.as_bytes());

        let written = self.handle.write(&packet)?;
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
            let read = self.handle.read_timeout(&mut buffer, timeout_ms)?;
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
    use std::ffi::CString;

    use openjazz_protocol::{Frame, REPORT_LEN, STATUS_OK};

    use super::{HidCandidate, Link, ScanResult, scan_any_frame, scan_frame, sort_candidates};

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

    #[test]
    fn reports_invalid_checksum() {
        let mut bytes = *Frame::get(0x10).as_bytes();
        bytes[31] = 0xff;

        assert!(matches!(scan_frame(&bytes, 0x10), ScanResult::Invalid(_)));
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
