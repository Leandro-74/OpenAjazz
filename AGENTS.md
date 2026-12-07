# AGENTS.md

## Stack

- Rust 2024, MSRV 1.88.
- Workspace crates:
  - `openjazz-protocol`: pure wire protocol, no I/O.
  - `openjazz-core`: HID transport and high-level device API.
  - `openjazzctl`: diagnostic CLI.
- The GUI is intentionally absent until the backend is validated on hardware.

## Commands

- `cargo fmt --all --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test --all-targets`
- `cargo test --doc`
- `cargo build --release`
- `cargo run -p openjazzctl -- --help`
- `./packaging/check-rules.sh`

Run these before every commit. If a command cannot run, say which one and why.

## Documentation

`docs/INDEX.md` is the map of all documentation. Update it when a document is added, removed, or renamed.

## Device invariants

- First supported device: AJAZZ AJ179 V2 Max, dev_id `N625`.
- 2.4 GHz receiver: `249a:5c2f`.
- USB cable: `248a:5c2e`, `248a:5d2e`, `248a:5e2e`.
- Configuration interface: USB interface 2.
- Reports: 32 bytes, no report ID, checksum in the last byte.
- HIDAPI writes 33 bytes: a leading `0x00` report ID followed by the 32-byte report.
- The interface descriptor uses generic desktop usage (`0x01`/`0x00`), not a vendor-specific usage page. Discover it by VID/PID and interface number.
- Firmware bytes, the sensor name and the capability byte are raw until their meaning is confirmed.
- Never implement firmware updates.
- Factory reset requires explicit confirmation in the CLI or GUI.
- Check the device identity before writing. Do not send settings to an unknown device.
- Preserve unknown bytes in read-modify-write operations.
- `raw` must require explicit `--confirm` and must validate length and checksum.
- GET queries may be retried. Never blindly retry a SET command, because it may have applied even when the reply was lost.
- Prefer the wired link when both the cable and the receiver are present.
- The receiver only answers some commands while the mouse is awake. Retry empty replies and tell the user to move the mouse.

## Protocol changes

- Every command needs a unit test with a captured or documented fixture.
- Every write command needs a read-back path and a manual hardware check.
- Update `docs/PROTOCOL.md` and `docs/DEVICES.md` in the same commit as the code.
- Record unresolved behavior in `docs/PITFALLS.md` or the open questions section of the protocol document.

## Licensing

- The project is MIT.
- Do not copy GPL code or GPL documentation text.
- Public prior art may be used as a hypothesis only. Record the source and the boundary in `docs/REVERSE_ENGINEERING.md`.
- New dependencies require user approval.
