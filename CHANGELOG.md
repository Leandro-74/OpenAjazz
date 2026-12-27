# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Initial Rust workspace with `openjazz-protocol`, `openjazz-core` and `openjazzctl`.
- MIT license, bilingual README, project documentation and CI.
- udev rule for the AJAZZ AJ179 V2 Max USB identifiers.
- Protocol frame builder/parser with checksum validation.
- `0x10` device-information reply parsing.
- HID discovery by VID/PID and interface number 2.
- `openjazzctl list` and `openjazzctl probe`.
- `openjazzctl read` and `openjazzctl info` for raw settings reads.
- `openjazzctl watch` and the confirm-gated `openjazzctl raw`.
- Codecs for polling rate, DPI table, DPI colours, power settings, sensor
  payload, button table (raw) and `0x20` firmware bytes, with captured
  hardware fixtures.
- SET frame builders for polling rate, DPI table, DPI colours, power and
  sensor settings.
- Typed CLI commands (`rate`, `dpi`, `dpi-set`, `dpi-colors`, `dpi-color`,
  `power`, `power-set`, `sensor`, `sensor-set`, `sensor-lod`, `buttons`)
  that check the device identity, send one SET and verify by read-back.
- GET retries for empty replies and sleep status frames, with a mock transport.
- Hardware verification of `watch` and `raw`.
- Hardware validation over the USB cable (2026-12-16) of the polling-rate,
  DPI-table, DPI-colour, power and sensor write paths by read-back, with
  original values restored after each test.
- `openjazzctl dpi-active <stage>` to switch the active DPI stage, verified
  by read-back over the cable (2026-12-27).

### Changed

- Confirmed the `0x10` reply, checksum, HIDAPI write path and device information
  on an AJAZZ AJ179 V2 Max.
- Added the Windows capture guide and the manual hardware validation checklist.
- Recorded that the `0x15` lighting reply fails its checksum over the cable,
  so lighting has no codec or write path yet (see `docs/PITFALLS.md`).
- Settings codecs now reject replies whose declared payload is shorter than
  the layout needs, instead of reading the zero padding past it.
- Validated every typed write path over the 2.4 GHz receiver (2026-12-27);
  `0x20` firmware bytes are link-independent while the `0x10` firmware field
  is link-dependent.
