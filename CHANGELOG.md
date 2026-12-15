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
- Read-only codecs for polling rate, DPI table, DPI colours and power settings.
- Experimental SET frame builders for those settings, not yet sent by any command.
- GET retries for empty replies and sleep status frames, with a mock transport.
- Hardware verification of `watch` and `raw`.

### Changed

- Confirmed the `0x10` reply, checksum, HIDAPI write path and device information
  on an AJAZZ AJ179 V2 Max.
- Added the Windows capture guide and the manual hardware validation checklist.
