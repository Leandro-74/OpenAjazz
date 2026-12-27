<h1 align="center">OpenAjazz</h1>

<p align="center">
  Open-source Linux backend and CLI for configuring AJAZZ mice, starting with the AJ179 V2 Max.
</p>

<p align="center">
  <a href="https://github.com/Leandro-74/OpenAjazz">English</a> | <a href="README.pt-BR.md">Português</a>
</p>

> ⚠️ Unofficial project. It has no affiliation with AJAZZ. The protocol was obtained through reverse engineering and may vary between models and firmware revisions. Use it at your own risk.

## About

OpenAjazz talks directly to the vendor HID interface of AJAZZ mice over Linux `hidraw`. It does not need the official Windows software, Wine, or a virtual machine.

The wire protocol lives in a standalone Rust crate. Other projects can use it without pulling in the CLI or any device transport.

The first supported device is the **AJAZZ AJ179 V2 Max**. The project is under active development. The backend and CLI come first. The native iced GUI will be added after the protocol is validated on hardware.

## Status

- [x] Rust workspace, documentation, CI and udev rule.
- [x] Device detection and information.
- [x] DPI stages/colours, polling rate, sensor and power settings over the USB cable (raw DPI units; sensor labels provisional).
- [ ] Lighting settings (`0x15` reply anomaly; see `docs/PITFALLS.md`).
- [ ] Read-back validation over the 2.4 GHz receiver.
- [ ] Native iced GUI.

## Features

The first backend milestone covers:

- Detect the mouse over the USB cable or the 2.4 GHz receiver.
- Read device information, firmware, sensor, battery and charging state.
- Read and write DPI stages and their indicator colours.
- Read and write the polling rate, sensor and power settings.
- Verify writes with read-back.
- Expose the protocol as a reusable library.

## Requirements

- Linux with `hidraw` and udev.
- Rust 1.88 or newer.
- `pkg-config` or `pkgconf`.
- libudev development headers: `libudev-dev` on Debian and Ubuntu, `systemd-libs` on Arch Linux.
- AJAZZ AJ179 V2 Max.
  - 2.4 GHz receiver: `249a:5c2f`.
  - USB cable: `248a:5c2e`, `248a:5d2e` or `248a:5e2e`.

### Note for Linux

The configuration interface is USB interface 2. It is owned by `root` by default. Install the udev rule to grant access to the active local session.

## Installation

```bash
git clone https://github.com/Leandro-74/OpenAjazz.git
cd OpenAjazz
cargo build --release
sudo install -Dm755 target/release/openjazzctl /usr/local/bin/openjazzctl
```

Install the udev rule:

```bash
sudo install -Dm644 packaging/70-openjazz.rules /etc/udev/rules.d/70-openjazz.rules
sudo udevadm control --reload-rules
sudo udevadm trigger
```

Reconnect the mouse or the receiver after loading the rule.

## Usage

```bash
openjazzctl --help
openjazzctl --version
```

`openjazzctl list` shows the supported HID interfaces without opening the device. `openjazzctl probe` reads the device information without changing any setting.

```text
$ openjazzctl probe
Device: 249a:5c2f interface 2 (2.4 GHz receiver)
Path:   /dev/hidraw4
Device ID: N625
Firmware bytes: 84 01
Sensor ID: 0x11
Capability byte: 0x01
Charging: no
Battery: 67%
Wireless connected: yes
```

The output above omits the raw request and reply lines.

For protocol research:

```bash
openjazzctl watch
openjazzctl raw --confirm "10 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00"
```

`raw` accepts exactly 32 bytes (64 hexadecimal digits, spaces allowed), validates the checksum and refuses to run without `--confirm`. `watch` only reads reports.

Settings commands (writes check the device ID first and are verified by
reading the setting back; DPI values are raw device units):

- `rate [--set HZ]`: read or set the polling rate (125/250/500/1000).
- `dpi` / `dpi-set <stage> <raw>` / `dpi-active <stage>`: read the DPI table, set one stage, or switch the active stage.
- `dpi-colors` / `dpi-color <stage> <#rrggbb>`: read or set stage colours.
- `sensor` / `sensor-set [--lift-off 1|2] [--motion-sync true|false] [--angle-snap true|false]` / `sensor-lod <level>`: read or update sensor payload bytes (flag labels provisional).
- `power` / `power-set [--sleep-units N] [--wake-on-move true|false] [--light-off-on-idle true|false] [--debounce-ms N]`: read or update power settings.
- `buttons`: read the raw button table (no write path yet).

Lighting commands are not implemented yet: the `0x15` reply fails its
checksum on this firmware (see `docs/PITFALLS.md`).

### First run

1. Connect the mouse with the USB cable or the 2.4 GHz receiver.
2. Install the udev rule and reconnect the device.
3. Run `openjazzctl probe`.
4. Move the mouse if the receiver reports that it is asleep.

## Project structure

```text
OpenAjazz/
├── crates/
│   ├── openjazz-protocol/  # pure wire protocol, no I/O
│   ├── openjazz-core/      # HID transport and device API
│   └── openjazzctl/        # diagnostic CLI
├── docs/                   # architecture, protocol and reverse engineering notes
├── packaging/              # udev rule
└── .github/workflows/      # CI
```

## How it works

The configuration interface is USB interface 2, on both the cable and the receiver. It uses 32-byte reports without a report ID. The last byte is a checksum.

The receiver relays commands to the mouse. It only answers some queries while the mouse is awake. The CLI retries empty replies and asks you to move the mouse when needed.

The complete protocol notes are in [`docs/PROTOCOL.md`](docs/PROTOCOL.md). The capture method and evidence are in [`docs/REVERSE_ENGINEERING.md`](docs/REVERSE_ENGINEERING.md). The Windows capture procedure is in [`docs/CAPTURE_GUIDE.md`](docs/CAPTURE_GUIDE.md).

## Prior art

The protocol research is cross-checked against public work:

- [`Rockeyxx/aj179-linux`](https://github.com/Rockeyxx/aj179-linux) (MIT), with a detailed protocol document.
- [`Geovane2dd/Ajazzy`](https://github.com/Geovane2dd/Ajazzy) (GPL-3.0), tested on the AJ179 V2 MAX.

OpenAjazz is an independent implementation. No GPL code or documentation text is copied. See [`docs/adr/0002-prior-art-and-license.md`](docs/adr/0002-prior-art-and-license.md).

## Troubleshooting

- **Permission denied on `/dev/hidraw*`**: install the udev rule, reload the rules and reconnect the device.
- **Device not found**: check `lsusb` for `249a:5c2f` or one of the cable IDs. Try another USB port.
- **The receiver does not answer**: move the mouse to wake it, then run the command again.
- **Unexpected values**: close the official software, which may write settings at the same time, and run `openjazzctl info` again.

## Contributing

Found a bug or have an idea? Open an [issue](https://github.com/Leandro-74/OpenAjazz/issues) or send a pull request.

Keep public text in English and run the checks before sending changes.

## License

This project is licensed under the MIT license. See the [LICENSE](LICENSE) file for details.
