use std::time::Duration;

use clap::{Parser, Subcommand};
use openjazz_core::{Device, Error, find_supported, list_hid_devices, open_device};
use openjazz_protocol::{
    DEVICE_INFO_FAMILY, DPI_COLORS_FAMILY, DPI_TABLE_FAMILY, DeviceInfo, DpiColors, DpiTable,
    Frame, POWER_FAMILY, PowerState, REPORT_LEN, REPORT_RATE_FAMILY, ReportRate, STATUS_ASLEEP,
    STATUS_NO_MOUSE, STATUS_OK,
};

const INFO_FAMILIES: [u8; 8] = [0x10, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x20];

/// Diagnostic CLI for OpenAjazz.
#[derive(Debug, Parser)]
#[command(
    name = "openjazzctl",
    version,
    about = "Diagnostic CLI for OpenAjazz",
    long_about = "OpenAjazz is an open-source Linux configuration tool for AJAZZ mice. \
                  The backend and CLI are under active development.",
    arg_required_else_help = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// List supported HID interfaces.
    List {
        /// Show every HID interface, not only the supported ones.
        #[arg(long)]
        all: bool,
    },

    /// Read the device information without changing settings.
    Probe {
        /// Reply timeout in milliseconds.
        #[arg(long, default_value_t = 4000)]
        timeout: u64,
    },

    /// Send a GET request for one command family and print the raw reply.
    Read {
        /// Command family in hexadecimal, for example 12 or 0x12.
        #[arg(value_parser = parse_family, value_name = "FAMILY")]
        family: u8,

        /// Reply timeout in milliseconds.
        #[arg(long, default_value_t = 4000)]
        timeout: u64,
    },

    /// Read the known settings families without changing anything.
    Info {
        /// Reply timeout per query, in milliseconds.
        #[arg(long, default_value_t = 4000)]
        timeout: u64,
    },

    /// Print reports received on the configuration interface.
    Watch {
        /// Read timeout in milliseconds.
        #[arg(long, default_value_t = 4000)]
        timeout: u64,

        /// Stop after this many reports. Omit to wait until interrupted.
        #[arg(long)]
        count: Option<usize>,
    },

    /// Send one raw 32-byte report. Requires --confirm.
    Raw {
        /// Report as 64 hexadecimal digits; spaces are accepted.
        frame: String,

        /// Acknowledge that a raw report can change device state.
        #[arg(long)]
        confirm: bool,
    },
}

fn main() {
    env_logger::init();

    let cli = Cli::parse();
    if let Err(error) = run(cli) {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Result<(), Error> {
    match cli.command {
        Command::List { all } => list(all),
        Command::Probe { timeout } => probe(timeout),
        Command::Read { family, timeout } => read(family, timeout),
        Command::Info { timeout } => info(timeout),
        Command::Watch { timeout, count } => watch(timeout, count),
        Command::Raw { frame, confirm } => raw(&frame, confirm),
    }
}

fn connect() -> Result<Device, Error> {
    let candidate = find_supported()?;

    println!("Device: {}", candidate.label());
    println!("Path:   {}", candidate.path.to_string_lossy());

    open_device(&candidate)
}

fn list(all: bool) -> Result<(), Error> {
    let entries = list_hid_devices()?;

    if all {
        println!("HID interfaces (* marks a supported configuration interface):");
    } else {
        println!("Supported AJAZZ configuration interfaces:");
    }

    let mut shown = 0;

    for entry in &entries {
        if !all && !entry.is_configuration {
            continue;
        }

        shown += 1;

        let marker = if entry.is_configuration { "*" } else { " " };
        let link = entry
            .link
            .map(|link| format!(" [{}]", link.label()))
            .unwrap_or_default();
        let product = entry
            .product
            .as_deref()
            .filter(|product| !product.is_empty())
            .unwrap_or("(unknown)");

        println!(
            "{marker} {:04x}:{:04x} if{:<2} usage {:04x}:{:04x} {product:<22} {}{link}",
            entry.vendor_id,
            entry.product_id,
            entry.interface_number,
            entry.usage_page,
            entry.usage,
            entry.path.to_string_lossy(),
        );
    }

    if shown == 0 {
        if all {
            println!("No HID interfaces found.");
        } else {
            println!(
                "No supported AJAZZ interface found. Connect the mouse or receiver and check permissions."
            );
        }
    } else if !all {
        println!();
        println!("* supported configuration interface");
    }

    Ok(())
}

fn probe(timeout: u64) -> Result<(), Error> {
    let device = connect()?;
    let request = Frame::get(DEVICE_INFO_FAMILY);
    let reply = device.query(DEVICE_INFO_FAMILY, Duration::from_millis(timeout))?;

    println!("Request: {}", hex(request.as_bytes()));
    print_reply(&reply);

    let info = DeviceInfo::parse(&reply)?;
    print_device_info(&info);

    Ok(())
}

fn read(family: u8, timeout: u64) -> Result<(), Error> {
    let device = connect()?;
    let request = Frame::get(family);
    let reply = device.query_frame(family, Duration::from_millis(timeout))?;

    println!("Request: {}", hex(request.as_bytes()));
    print_reply(&reply);

    print_parsed(family, &reply);

    Ok(())
}

fn info(timeout: u64) -> Result<(), Error> {
    let device = connect()?;
    let mut failures = 0;

    for family in INFO_FAMILIES {
        println!();
        println!("== family {family:#04x} ==");

        match device.query_frame(family, Duration::from_millis(timeout)) {
            Ok(reply) => {
                print_reply(&reply);

                if reply.status() != STATUS_OK {
                    failures += 1;
                }

                print_parsed(family, &reply);

                if family == DEVICE_INFO_FAMILY
                    && let Ok(info) = DeviceInfo::parse(&reply)
                    && !info.wireless_connected
                {
                    println!(
                        "note: the mouse reports that it is idle; move it for the remaining queries."
                    );
                }
            }
            Err(error) => {
                failures += 1;
                println!("error: {error}");
            }
        }
    }

    if failures > 0 {
        println!();
        println!(
            "{failures} of {} queries failed. Move the mouse and run info again.",
            INFO_FAMILIES.len()
        );
    }

    Ok(())
}

fn watch(timeout: u64, count: Option<usize>) -> Result<(), Error> {
    let device = connect()?;
    println!("Watching for reports. Press Ctrl+C to stop.");

    let mut seen = 0usize;

    loop {
        match device.read_any(Duration::from_millis(timeout)) {
            Ok(frame) => {
                seen += 1;
                println!(
                    "[{seen}] family {:#04x} status {:#04x} len {} payload {} | {}",
                    frame.family(),
                    frame.status(),
                    frame.reply_payload_len(),
                    hex(frame.meaningful_payload()),
                    hex(frame.as_bytes()),
                );

                if count.is_some_and(|limit| seen >= limit) {
                    break;
                }
            }
            Err(Error::Timeout) => {}
            Err(error) => return Err(error),
        }
    }

    Ok(())
}

fn raw(value: &str, confirm: bool) -> Result<(), Error> {
    if !confirm {
        return Err(Error::InvalidInput(
            "refusing to send a raw report without --confirm".to_owned(),
        ));
    }

    let frame = parse_hex_frame(value).map_err(Error::InvalidInput)?;
    let device = connect()?;
    device.write_frame(&frame)?;

    println!("Sent: {}", hex(frame.as_bytes()));

    Ok(())
}

fn parse_hex_frame(value: &str) -> Result<Frame, String> {
    let cleaned: String = value
        .chars()
        .filter(|character| !character.is_whitespace() && *character != '_')
        .collect();
    let cleaned = cleaned
        .strip_prefix("0x")
        .or_else(|| cleaned.strip_prefix("0X"))
        .unwrap_or(&cleaned);

    if cleaned.len() != REPORT_LEN * 2 {
        return Err(format!(
            "expected {} hexadecimal digits, got {}",
            REPORT_LEN * 2,
            cleaned.len()
        ));
    }

    let mut bytes = [0u8; REPORT_LEN];
    for (index, chunk) in cleaned.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        let chunk = std::str::from_utf8(chunk).map_err(|_| "invalid UTF-8".to_owned())?;
        bytes[index] = u8::from_str_radix(chunk, 16)
            .map_err(|_| format!("invalid hexadecimal byte: {chunk}"))?;
    }

    Frame::from_bytes(bytes).map_err(|error| error.to_string())
}

fn print_reply(reply: &Frame) {
    println!("Reply:   {}", hex(reply.as_bytes()));
    println!(
        "Status:  {:#04x} ({})",
        reply.status(),
        status_label(reply.status())
    );
    println!("Declared payload length: {}", reply.reply_payload_len());
    println!("Payload: {}", hex(reply.meaningful_payload()));
}

fn print_parsed(family: u8, reply: &Frame) {
    match family {
        DEVICE_INFO_FAMILY => {
            if let Ok(info) = DeviceInfo::parse(reply) {
                print_device_info(&info);
            }
        }
        REPORT_RATE_FAMILY => {
            if let Ok(rate) = ReportRate::parse(reply) {
                println!("Parsed (experimental): {} Hz", rate.hz());
            }
        }
        DPI_TABLE_FAMILY => {
            if let Ok(table) = DpiTable::parse(reply) {
                print_dpi_table(&table);
            }
        }
        DPI_COLORS_FAMILY => {
            if let Ok(colors) = DpiColors::parse(reply) {
                print_dpi_colors(&colors);
            }
        }
        POWER_FAMILY => {
            if let Ok(power) = PowerState::parse(reply) {
                print_power(&power);
            }
        }
        _ => {}
    }
}

fn print_dpi_table(table: &DpiTable) {
    println!(
        "Parsed (experimental): active stage {} of {}, {} stages",
        table.active_stage + 1,
        DpiTable::STAGE_COUNT,
        table.stage_count
    );

    for (index, stage) in table.stages.iter().enumerate() {
        println!(
            "  stage {}: raw x={} y={} (DPI scaling unconfirmed)",
            index + 1,
            stage.x,
            stage.y
        );
    }
}

fn print_dpi_colors(colors: &DpiColors) {
    println!("Parsed (experimental):");

    for (index, color) in colors.0.iter().enumerate() {
        println!("  stage {}: {}", index + 1, color.hex());
    }
}

fn print_power(power: &PowerState) {
    println!(
        "Parsed (experimental): sleep raw {} (x10 s), wake on move {}, light off idle {}, debounce {} ms",
        power.sleep_units,
        yes_no(power.wake_on_move),
        yes_no(power.light_off_on_idle),
        power.debounce_ms
    );
}

fn print_device_info(info: &DeviceInfo) {
    let device_id = info
        .device_id_ascii()
        .unwrap_or_else(|| format!("{:02x?}", info.device_id));

    println!("Device ID: {device_id}");
    println!(
        "Firmware bytes: {:02x} {:02x}",
        info.firmware[0], info.firmware[1]
    );
    println!("Sensor ID: {:#04x}", info.sensor_id);
    println!("Capability byte: {:#04x}", info.capability);
    println!("Charging: {}", yes_no(info.charging));

    if info.battery_percent <= 100 {
        println!("Battery: {}%", info.battery_percent);
    } else {
        println!(
            "Battery byte: {} (outside the expected 0-100 range)",
            info.battery_percent
        );
    }

    println!("Wireless connected: {}", yes_no(info.wireless_connected));

    if info.device_id == [0; 4] {
        println!("warning: the reply is empty; move the mouse and run probe again.");
    }
}

fn status_label(status: u8) -> &'static str {
    match status {
        STATUS_OK => "OK",
        STATUS_NO_MOUSE => "mouse did not answer",
        STATUS_ASLEEP => "mouse asleep or not connected",
        _ => "unknown status",
    }
}

fn parse_family(value: &str) -> Result<u8, String> {
    let trimmed = value.trim();
    let digits = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);

    u8::from_str_radix(digits, 16).map_err(|_| format!("invalid hexadecimal family: {value}"))
}

fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::{hex, parse_hex_frame};
    use openjazz_protocol::{Frame, REPORT_LEN, STATUS_OK};

    #[test]
    fn parses_hex_frame_with_spaces() {
        let frame = Frame::get(0x10);

        assert_eq!(
            parse_hex_frame(&hex(frame.as_bytes())).expect("frame"),
            frame
        );
    }

    #[test]
    fn parses_hex_frame_with_prefix() {
        let frame = Frame::reply(0x10, STATUS_OK, &[0x01]).expect("frame");
        let text = format!("0x{}", hex(frame.as_bytes()).replace(' ', ""));

        assert_eq!(parse_hex_frame(&text).expect("frame"), frame);
    }

    #[test]
    fn rejects_wrong_length() {
        assert!(parse_hex_frame("10 00").is_err());
    }

    #[test]
    fn rejects_bad_checksum() {
        let mut bytes = [0u8; REPORT_LEN];
        bytes[0] = 0x10;
        bytes[31] = 0xff;

        assert!(parse_hex_frame(&hex(&bytes)).is_err());
    }
}
