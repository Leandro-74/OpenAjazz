use std::time::Duration;

use clap::{Parser, Subcommand};
use openjazz_core::{Device, Error, find_supported, list_hid_devices, open_device};
use openjazz_protocol::{
    DEVICE_INFO_FAMILY, DeviceInfo, Frame, STATUS_ASLEEP, STATUS_NO_MOUSE, STATUS_OK,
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

    if family == DEVICE_INFO_FAMILY
        && let Ok(info) = DeviceInfo::parse(&reply)
    {
        print_device_info(&info);
    }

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

                if family == DEVICE_INFO_FAMILY
                    && let Ok(info) = DeviceInfo::parse(&reply)
                {
                    print_device_info(&info);

                    if !info.wireless_connected {
                        println!(
                            "note: the mouse reports that it is idle; move it for the remaining queries."
                        );
                    }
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
