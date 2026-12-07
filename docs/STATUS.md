# Status

Last updated: 2026-12-07.

## Current state

Issue #2 is complete: the device probe and the report framing are confirmed on
hardware.

- GitHub repository renamed to `Leandro-74/OpenAjazz`.
- Rust workspace created with `openjazz-protocol`, `openjazz-core` and
  `openjazzctl`.
- Project documentation, MIT license, CI and udev rule added.
- `openjazzctl list` identifies interface 2.
- `openjazzctl probe` reads the `0x10` device information over the receiver.
- The GUI is intentionally absent.

## Hardware evidence

- The 2.4 GHz receiver is connected as `249a:5c2f`.
- The receiver exposes three HID interfaces.
- Interface 2 is the configuration interface:
  - endpoints `0x84` IN and `0x05` OUT;
  - 32-byte reports;
  - no report ID;
  - generic desktop usage page `0x01`, usage `0x00`.
- `0x10` reply captured on 2026-12-07:
  - device ID `N625`;
  - firmware bytes `84 01`;
  - sensor ID `0x11`;
  - capability byte `0x01`;
  - not charging, battery 67%;
  - wireless mouse connected while awake;
  - checksum `0xc6` matches the payload sum.
- A second probe while the mouse was idle returned payload byte 10 as `0x00`
  and checksum `0xc5`, confirming that the byte is a live connection flag.
- While the mouse was asleep, other GET requests returned `family 02 ff 00 ...`
  status frames: status `0x02`, byte 2 `0xff`, no payload.
- HIDAPI writes 33 bytes (`0x00` report ID plus the 32-byte report) and reads 32
  bytes.

## Next steps

- #3: implement DPI, polling, lighting, sensor and power.
- #4: add retries, sleep handling and the remaining CLI commands.
- #5: add the iced GUI after the backend is validated.

## Blockers

- Windows traffic capture is not set up yet. The user has a Windows machine and
  the official software.
- The official installer must be copied to Linux for `innoextract` so the
  `config.xml` and device XML can be inspected.
