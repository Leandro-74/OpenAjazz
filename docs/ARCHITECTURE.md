# Architecture

## Overview

OpenAjazz is a Rust 2024 workspace. The backend is deliberately split so the
wire protocol can be reused without a HID transport or an operating system.

The GUI is not part of the workspace yet. It will be added only after the
protocol is validated on real hardware.

## Crates

### `openjazz-protocol`

- Pure wire protocol.
- No I/O, no OS dependencies, no `unsafe`.
- Builds and parses the 32-byte configuration reports.
- Owns command families, payload layouts, checksums and value codecs.
- Unit tests use captured fixtures.

### `openjazz-core`

- HID transport using `hidapi`; on Linux this uses `hidraw`.
- Device discovery by VID/PID and USB interface number.
- Session handling: write, wait for a reply, match the command, retry empty
  replies, detect sleep.
- High-level device API with read, write and read-back operations.
- A mock transport for tests without hardware.
- Prefers the wired link when both the cable and the receiver are present.

### `openjazzctl`

- Diagnostic CLI and hardware validation harness.
- Thin wrapper around `openjazz-core`.
- Commands: `list`, `probe`, `read`, `info`, `buttons`, setting groups, `raw`, `watch`.
- Useful for protocol research before the GUI exists.

## Data flow

```text
openjazzctl
    |
    v
openjazz-core  (discovery, session, retries, read-back)
    |
    v
hidapi -> /dev/hidrawN -> USB interface 2 -> receiver or cable -> mouse
    |
    v
openjazz-protocol  (report structs, checksums, payload codecs)
```

The protocol crate never knows whether a report came from the cable or the
receiver.

## Invariants

- The configuration interface is USB interface 2.
- Reports are 32 bytes with no report ID.
- The checksum is the last byte and covers bytes 4 through 30.
- The interface descriptor uses generic desktop usage, so discovery must not
  depend on a vendor-specific usage page.
- The device identity is checked before any write.
- Unknown bytes in a read-modify-write table are preserved.
- Firmware updates are never implemented.
- A factory reset requires explicit confirmation.
- The receiver may report the mouse as asleep. Reads retry and surface a clear
  user-facing message.

## Error handling

- Protocol errors are typed and do not depend on the transport.
- Transport errors distinguish:
  - device not found;
  - permission denied;
  - write failure;
  - timeout;
  - mouse asleep;
  - stale path after reconnection.
- User-facing messages include the next action: install the udev rule, move the
  mouse, or reconnect the device.

## Testing

- Unit tests in `openjazz-protocol` for frames and codecs, using captured
  fixtures.
- Mock transport tests in `openjazz-core` for timeouts, sleep status handling,
  retries and verified-write paths.
- Manual hardware checklist in `tests/manual/`.
- CI runs formatting, clippy, tests, `./packaging/check-rules.sh` and a release
  build on Ubuntu with Rust 1.88 and stable.

## Future GUI

The GUI will be a separate `openjazz-gui` crate using iced. It will own a worker
thread that serialises device operations and keeps the UI responsive. The core
API stays synchronous and testable.
