# Status

Last updated: 2026-12-07.

## Current state

Bootstrap in progress under issue #1.

- GitHub repository renamed to `Leandro-74/OpenAjazz`.
- Rust workspace created with `openjazz-protocol`, `openjazz-core` and
  `openjazzctl`.
- Project documentation, MIT license, CI and udev rule added.
- The GUI is intentionally absent.

## Hardware evidence

- The 2.4 GHz receiver is connected as `249a:5c2f`.
- The receiver exposes three HID interfaces.
- Interface 2 is the configuration interface:
  - endpoints `0x84` IN and `0x05` OUT;
  - 32-byte reports;
  - no report ID;
  - generic desktop usage page `0x01`, usage `0x00`.
- No protocol command has been sent to the mouse yet.

## Next steps

- #2: probe the device over `hidraw` and read the `0x10` information reply.
- #3: implement the protocol foundation with fixtures.
- #4: implement DPI, polling, lighting, sensor and power.
- #5: implement the core transport, retries and CLI commands.
- #6: add the iced GUI after the backend is validated.

## Blockers

- Windows traffic capture is not set up yet. The user has a Windows machine and
  the official software.
- The official installer must be copied to Linux for `innoextract` so the
  `config.xml` and device XML can be inspected.
- The udev rule must be installed before the CLI can open `/dev/hidraw*` as a
  normal user.
