use std::time::Duration;

use clap::{Parser, Subcommand};
use openjazz_core::{Error, find_supported, list_hid_devices, open_device};
use openjazz_protocol::{DEVICE_INFO_FAMILY, DeviceInfo, Frame};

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
    }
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
    let candidate = find_supported()?;

    println!("Device: {}", candidate.label());
    println!("Path:   {}", candidate.path.to_string_lossy());

    let device = open_device(&candidate)?;
    let request = Frame::get(DEVICE_INFO_FAMILY);
    let reply = device.query(DEVICE_INFO_FAMILY, Duration::from_millis(timeout))?;

    println!("Request: {}", hex(request.as_bytes()));
    println!("Reply:   {}", hex(reply.as_bytes()));
    println!("Declared payload length: {}", reply.reply_payload_len());

    let info = DeviceInfo::parse(&reply)?;
    print_device_info(&info);

    Ok(())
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
    println!("Rate capability: {:#04x}", info.rate_capability);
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
