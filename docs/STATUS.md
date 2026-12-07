# Status

Last updated: 2026-12-07.

## Current state

Issue #2 in progress: probe the device and confirm the report framing.

- GitHub repository renamed to `Leandro-74/OpenAjazz`.
- Rust workspace created with `openjazz-protocol`, `openjazz-core` and
  `openjazzctl`.
- Project documentation, MIT license, CI and udev rule added.
- `openjazzctl list` works without opening the device.
- `openjazzctl probe` is implemented but has not run on hardware yet.
- The GUI is intentionally absent.

## Hardware evidence

- The 2.4 GHz receiver is connected as `249a:5c2f`.
- The receiver exposes three HID interfaces.
- Interface 2 is the configuration interface:
  - endpoints `0x84` IN and `0x05` OUT;
  - 32-byte reports;
  - no report ID;
  - generic desktop usage page `0x01`, usage `0x00`.
- `openjazzctl list` identifies interface 2 at `/dev/hidraw4`.
- No protocol command has been sent to the mouse yet. The node is still
  `root:root 0600`, so the udev rule must be installed.

## Next steps

- #2: finish the hardware probe and record the `0x10` reply.
- #3: implement DPI, polling, lighting, sensor and power.
- #4: add retries, sleep handling and the remaining CLI commands.
- #5: add the iced GUI after the backend is validated.

## Blockers

- The udev rule is not installed. The user must run the install commands from
  the README before the probe can open `/dev/hidraw*`.
- Windows traffic capture is not set up yet. The user has a Windows machine and
  the official software.
- The official installer must be copied to Linux for `innoextract` so the
  `config.xml` and device XML can be inspected.
