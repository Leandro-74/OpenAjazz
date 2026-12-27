use std::time::Duration;

use clap::{Parser, Subcommand};
use openjazz_core::{Device, Error, find_supported, list_hid_devices, open_device};
use openjazz_protocol::{
    BUTTON_TABLE_FAMILY, ButtonTable, DEVICE_INFO_FAMILY, DPI_COLORS_FAMILY, DPI_TABLE_FAMILY,
    DeviceInfo, DpiColors, DpiStage, DpiTable, FIRMWARE_FAMILY, FirmwareBytes, Frame, POWER_FAMILY,
    PowerState, REPORT_LEN, REPORT_RATE_FAMILY, ReportRate, Rgb, SENSOR_FAMILY, STATUS_ASLEEP,
    STATUS_NO_MOUSE, STATUS_OK, SensorState,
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

    /// Read the polling rate, or set it with --set (verified by read-back).
    Rate {
        /// New rate in Hz: 125, 250, 500 or 1000.
        #[arg(long, value_name = "HZ", value_parser = parse_hz)]
        set: Option<u16>,

        /// Reply timeout in milliseconds.
        #[arg(long, default_value_t = 4000)]
        timeout: u64,
    },

    /// Read the DPI table (raw device units).
    Dpi {
        /// Reply timeout in milliseconds.
        #[arg(long, default_value_t = 4000)]
        timeout: u64,
    },

    /// Set one DPI stage to a raw value (X and Y), preserving the others.
    DpiSet {
        /// Stage number, 1 to 6.
        #[arg(value_name = "STAGE", value_parser = parse_stage_index)]
        stage: u8,

        /// Raw value stored by the device (DPI scaling unconfirmed).
        #[arg(value_name = "RAW")]
        raw: u16,

        /// Reply timeout in milliseconds.
        #[arg(long, default_value_t = 4000)]
        timeout: u64,
    },

    /// Read the DPI stage colours.
    DpiColors {
        /// Reply timeout in milliseconds.
        #[arg(long, default_value_t = 4000)]
        timeout: u64,
    },

    /// Set one DPI stage colour, preserving the others.
    DpiColor {
        /// Stage number, 1 to 6.
        #[arg(value_name = "STAGE", value_parser = parse_stage_index)]
        stage: u8,

        /// Colour as `#rrggbb` or `rrggbb`.
        #[arg(value_name = "HEX", value_parser = parse_rgb)]
        color: Rgb,

        /// Reply timeout in milliseconds.
        #[arg(long, default_value_t = 4000)]
        timeout: u64,
    },

    /// Switch the active DPI stage, preserving the table.
    DpiActive {
        /// Stage number, 1 to 6.
        #[arg(value_name = "STAGE", value_parser = parse_stage_index)]
        stage: u8,

        /// Reply timeout in milliseconds.
        #[arg(long, default_value_t = 4000)]
        timeout: u64,
    },

    /// Read the power settings.
    Power {
        /// Reply timeout in milliseconds.
        #[arg(long, default_value_t = 4000)]
        timeout: u64,
    },

    /// Update power settings, preserving fields that are not given.
    PowerSet {
        /// Sleep timer in 10-second units.
        #[arg(long)]
        sleep_units: Option<u8>,

        /// Wake on movement: true or false.
        #[arg(long)]
        wake_on_move: Option<String>,

        /// Turn the light off when idle: true or false.
        #[arg(long)]
        light_off_on_idle: Option<String>,

        /// Button debounce in milliseconds.
        #[arg(long)]
        debounce_ms: Option<u8>,

        /// Reply timeout in milliseconds.
        #[arg(long, default_value_t = 4000)]
        timeout: u64,
    },

    /// Read the sensor settings (raw payload bytes).
    Sensor {
        /// Reply timeout in milliseconds.
        #[arg(long, default_value_t = 4000)]
        timeout: u64,
    },

    /// Update sensor settings, preserving fields that are not given.
    SensorSet {
        /// Lift-off level: 1 = low, 2 = high.
        #[arg(long, value_name = "LEVEL", value_parser = parse_lod)]
        lift_off: Option<u8>,

        /// Motion sync flag (hypothesis label): true or false.
        #[arg(long)]
        motion_sync: Option<String>,

        /// Angle snap flag (hypothesis label): true or false.
        #[arg(long)]
        angle_snap: Option<String>,

        /// Reply timeout in milliseconds.
        #[arg(long, default_value_t = 4000)]
        timeout: u64,
    },

    /// Set the lift-off distance level (1 or 2), preserving other bytes.
    SensorLod {
        /// Lift-off level: 1 = low, 2 = high.
        #[arg(value_name = "LEVEL", value_parser = parse_lod)]
        level: u8,

        /// Reply timeout in milliseconds.
        #[arg(long, default_value_t = 4000)]
        timeout: u64,
    },

    /// Read the button table (raw entries; no write path exists yet).
    Buttons {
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
        Command::Read { family, timeout } => read(family, timeout),
        Command::Info { timeout } => info(timeout),
        Command::Watch { timeout, count } => watch(timeout, count),
        Command::Raw { frame, confirm } => raw(&frame, confirm),
        Command::Rate { set, timeout } => rate(set, timeout),
        Command::Dpi { timeout } => dpi(timeout),
        Command::DpiSet {
            stage,
            raw,
            timeout,
        } => dpi_set(stage, raw, timeout),
        Command::DpiColors { timeout } => dpi_colors_cmd(timeout),
        Command::DpiColor {
            stage,
            color,
            timeout,
        } => dpi_color(stage, color, timeout),
        Command::DpiActive { stage, timeout } => dpi_active(stage, timeout),
        Command::Power { timeout } => power_cmd(timeout),
        Command::PowerSet {
            sleep_units,
            wake_on_move,
            light_off_on_idle,
            debounce_ms,
            timeout,
        } => power_set(
            sleep_units,
            wake_on_move.as_deref(),
            light_off_on_idle.as_deref(),
            debounce_ms,
            timeout,
        ),
        Command::Sensor { timeout } => sensor_cmd(timeout),
        Command::SensorSet {
            lift_off,
            motion_sync,
            angle_snap,
            timeout,
        } => sensor_set(
            lift_off,
            motion_sync.as_deref(),
            angle_snap.as_deref(),
            timeout,
        ),
        Command::SensorLod { level, timeout } => sensor_lod(level, timeout),
        Command::Buttons { timeout } => buttons_cmd(timeout),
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

fn rate(set: Option<u16>, timeout_ms: u64) -> Result<(), Error> {
    let timeout = Duration::from_millis(timeout_ms);
    let device = connect()?;
    let current = device.report_rate(timeout)?;

    println!("Polling rate: {} Hz", current.hz());

    if let Some(hz) = set {
        let target = rate_from_hz(hz);
        let verified = device.set_report_rate(target, timeout)?;
        println!("Set: {} Hz (verified by read-back)", verified.hz());
    }

    Ok(())
}

fn rate_from_hz(hz: u16) -> ReportRate {
    ReportRate::ALL
        .iter()
        .copied()
        .find(|rate| rate.hz() == hz)
        .expect("parse_hz only accepts supported rates")
}

fn dpi(timeout_ms: u64) -> Result<(), Error> {
    let device = connect()?;
    let table = device.dpi_table(Duration::from_millis(timeout_ms))?;

    print_dpi_table(&table);
    Ok(())
}

fn dpi_set(stage: u8, raw: u16, timeout_ms: u64) -> Result<(), Error> {
    let timeout = Duration::from_millis(timeout_ms);
    let device = connect()?;
    let current = device.dpi_table(timeout)?;

    println!("Current table:");
    print_dpi_table(&current);

    let mut updated = current;
    updated.stages[usize::from(stage)] = DpiStage { x: raw, y: raw };

    let verified = device.set_dpi_table(updated, timeout)?;
    println!("\nVerified by read-back:");
    print_dpi_table(&verified);
    Ok(())
}

fn dpi_colors_cmd(timeout_ms: u64) -> Result<(), Error> {
    let device = connect()?;
    let colors = device.dpi_colors(Duration::from_millis(timeout_ms))?;

    print_dpi_colors(&colors);
    Ok(())
}

fn dpi_color(stage: u8, color: Rgb, timeout_ms: u64) -> Result<(), Error> {
    let timeout = Duration::from_millis(timeout_ms);
    let device = connect()?;
    let current = device.dpi_colors(timeout)?;

    println!("Current colours:");
    print_dpi_colors(&current);

    let mut updated = current;
    updated.0[usize::from(stage)] = color;

    let verified = device.set_dpi_colors(updated, timeout)?;
    println!("\nVerified by read-back:");
    print_dpi_colors(&verified);
    Ok(())
}

fn dpi_active(stage: u8, timeout_ms: u64) -> Result<(), Error> {
    let timeout = Duration::from_millis(timeout_ms);
    let device = connect()?;
    let current = device.dpi_table(timeout)?;

    println!("Current table:");
    print_dpi_table(&current);

    if stage >= current.stage_count {
        return Err(Error::InvalidInput(format!(
            "stage {} is beyond the {} configured stages",
            stage + 1,
            current.stage_count
        )));
    }

    let mut updated = current;
    updated.active_stage = stage;

    let verified = device.set_dpi_table(updated, timeout)?;
    println!("\nVerified by read-back:");
    print_dpi_table(&verified);
    Ok(())
}

fn power_cmd(timeout_ms: u64) -> Result<(), Error> {
    let device = connect()?;
    let power = device.power_state(Duration::from_millis(timeout_ms))?;

    print_power(&power);
    Ok(())
}

fn power_set(
    sleep_units: Option<u8>,
    wake_on_move: Option<&str>,
    light_off_on_idle: Option<&str>,
    debounce_ms: Option<u8>,
    timeout_ms: u64,
) -> Result<(), Error> {
    let wake_on_move = parse_optional_bool(wake_on_move, "wake-on-move")?;
    let light_off_on_idle = parse_optional_bool(light_off_on_idle, "light-off-on-idle")?;

    if sleep_units.is_none()
        && wake_on_move.is_none()
        && light_off_on_idle.is_none()
        && debounce_ms.is_none()
    {
        return Err(Error::InvalidInput(
            "power-set needs at least one of --sleep-units, --wake-on-move, \
             --light-off-on-idle or --debounce-ms"
                .to_owned(),
        ));
    }

    let timeout = Duration::from_millis(timeout_ms);
    let device = connect()?;
    let current = device.power_state(timeout)?;

    println!("Current power settings:");
    print_power(&current);

    let mut updated = current;
    if let Some(value) = sleep_units {
        updated.sleep_units = value;
    }
    if let Some(value) = wake_on_move {
        updated.wake_on_move = value;
    }
    if let Some(value) = light_off_on_idle {
        updated.light_off_on_idle = value;
    }
    if let Some(value) = debounce_ms {
        updated.debounce_ms = value;
    }

    let verified = device.set_power_state(updated, timeout)?;
    println!("\nVerified by read-back:");
    print_power(&verified);
    Ok(())
}

fn sensor_cmd(timeout_ms: u64) -> Result<(), Error> {
    let device = connect()?;
    let sensor = device.sensor_state(Duration::from_millis(timeout_ms))?;

    print_sensor_state(&sensor);
    Ok(())
}

fn sensor_set(
    lift_off: Option<u8>,
    motion_sync: Option<&str>,
    angle_snap: Option<&str>,
    timeout_ms: u64,
) -> Result<(), Error> {
    let motion_sync = parse_optional_bool(motion_sync, "motion-sync")?;
    let angle_snap = parse_optional_bool(angle_snap, "angle-snap")?;

    if lift_off.is_none() && motion_sync.is_none() && angle_snap.is_none() {
        return Err(Error::InvalidInput(
            "sensor-set needs at least one of --lift-off, --motion-sync or --angle-snap".to_owned(),
        ));
    }

    let timeout = Duration::from_millis(timeout_ms);
    let device = connect()?;
    let current = device.sensor_state(timeout)?;

    println!("Current sensor settings:");
    print_sensor_state(&current);

    let mut updated = current;
    if let Some(level) = lift_off {
        updated.payload[0] = level;
    }
    if let Some(value) = motion_sync {
        updated.payload[1] = u8::from(value);
    }
    if let Some(value) = angle_snap {
        updated.payload[2] = u8::from(value);
    }

    let verified = device.set_sensor_state(updated, timeout)?;
    println!("\nVerified by read-back:");
    print_sensor_state(&verified);
    Ok(())
}

fn sensor_lod(level: u8, timeout_ms: u64) -> Result<(), Error> {
    let timeout = Duration::from_millis(timeout_ms);
    let device = connect()?;
    let current = device.sensor_state(timeout)?;

    println!("Current sensor settings:");
    print_sensor_state(&current);

    let mut updated = current;
    updated.payload[0] = level;

    let verified = device.set_sensor_state(updated, timeout)?;
    println!("\nVerified by read-back:");
    print_sensor_state(&verified);
    Ok(())
}

fn buttons_cmd(timeout_ms: u64) -> Result<(), Error> {
    let device = connect()?;
    let table = device.button_table(Duration::from_millis(timeout_ms))?;

    print_button_table(&table);
    Ok(())
}

fn print_sensor_state(sensor: &SensorState) {
    println!("Sensor payload (raw): {}", hex(&sensor.payload));
    println!(
        "  lift-off: {} (1 = low, 2 = high, hypothesis)",
        sensor.lift_off()
    );
    println!(
        "  byte1 {} (motion sync?), byte2 {} (angle snap?), byte3 {}, byte4 {}",
        yes_no(sensor.motion_sync()),
        yes_no(sensor.angle_snap()),
        sensor.payload[3],
        sensor.payload[4],
    );
}

fn print_button_table(table: &ButtonTable) {
    println!("Button table (raw entries):");

    for (index, entry) in table.entries.iter().enumerate() {
        println!(
            "  button {}: {:02x} {:02x} {:02x}",
            index + 1,
            entry[0],
            entry[1],
            entry[2]
        );
    }
}

fn parse_hz(value: &str) -> Result<u16, String> {
    match value {
        "125" => Ok(125),
        "250" => Ok(250),
        "500" => Ok(500),
        "1000" => Ok(1000),
        _ => Err(format!(
            "rate must be one of 125, 250, 500, 1000, got {value}"
        )),
    }
}

fn parse_stage_index(value: &str) -> Result<u8, String> {
    let stage: u8 = value
        .parse()
        .map_err(|_| format!("stage must be a number from 1 to 6, got {value}"))?;

    if (1..=6).contains(&stage) {
        Ok(stage - 1)
    } else {
        Err(format!("stage must be from 1 to 6, got {stage}"))
    }
}

fn parse_lod(value: &str) -> Result<u8, String> {
    match value {
        "1" => Ok(1),
        "2" => Ok(2),
        _ => Err(format!("lift-off level must be 1 or 2, got {value}")),
    }
}

fn parse_rgb(value: &str) -> Result<Rgb, String> {
    let digits = value.strip_prefix('#').unwrap_or(value);
    if digits.len() != 6 {
        return Err(format!("colour must look like #rrggbb, got {value}"));
    }

    let channel = |index: usize| {
        u8::from_str_radix(&digits[index..index + 2], 16)
            .map_err(|_| format!("colour must be hexadecimal, got {value}"))
    };

    Ok(Rgb::new(channel(0)?, channel(2)?, channel(4)?))
}

fn parse_optional_bool(value: Option<&str>, field: &str) -> Result<Option<bool>, Error> {
    match value {
        None => Ok(None),
        Some("true") => Ok(Some(true)),
        Some("false") => Ok(Some(false)),
        Some(other) => Err(Error::InvalidInput(format!(
            "--{field} must be true or false, got {other}"
        ))),
    }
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
                println!("Parsed: {} Hz", rate.hz());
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
        BUTTON_TABLE_FAMILY => {
            if let Ok(table) = ButtonTable::parse(reply) {
                print_button_table(&table);
            }
        }
        SENSOR_FAMILY => {
            if let Ok(sensor) = SensorState::parse(reply) {
                print_sensor_state(&sensor);
            }
        }
        FIRMWARE_FAMILY => {
            if let Ok(firmware) = FirmwareBytes::parse(reply) {
                println!(
                    "Firmware bytes (0x20): {:02x} {:02x}",
                    firmware.0[0], firmware.0[1]
                );
            }
        }
        _ => {}
    }
}

fn print_dpi_table(table: &DpiTable) {
    println!(
        "Parsed: active stage {} of {}, {} stages",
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
    println!("Parsed:");

    for (index, color) in colors.0.iter().enumerate() {
        println!("  stage {}: {}", index + 1, color.hex());
    }
}

fn print_power(power: &PowerState) {
    println!(
        "Parsed: sleep raw {} (x10 s), wake on move {}, light off idle {}, debounce {} ms",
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
    fn parses_rate_arguments() {
        use super::parse_hz;

        assert_eq!(parse_hz("125").expect("125"), 125);
        assert_eq!(parse_hz("1000").expect("1000"), 1000);
        assert!(parse_hz("350").is_err());
        assert!(parse_hz("fast").is_err());
    }

    #[test]
    fn parses_stage_arguments_as_zero_based() {
        use super::parse_stage_index;

        assert_eq!(parse_stage_index("1").expect("stage 1"), 0);
        assert_eq!(parse_stage_index("6").expect("stage 6"), 5);
        assert!(parse_stage_index("0").is_err());
        assert!(parse_stage_index("7").is_err());
    }

    #[test]
    fn parses_rgb_arguments() {
        use super::parse_rgb;
        use openjazz_protocol::Rgb;

        assert_eq!(
            parse_rgb("#00ff10").expect("colour"),
            Rgb::new(0, 0xff, 0x10)
        );
        assert_eq!(
            parse_rgb("00ff10").expect("colour"),
            Rgb::new(0, 0xff, 0x10)
        );
        assert!(parse_rgb("#fff").is_err());
        assert!(parse_rgb("#gggggg").is_err());
    }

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
