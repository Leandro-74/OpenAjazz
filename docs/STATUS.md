# Status

Last updated: 2026-12-27.

## Current state

- Work happens on the `beta` branch first; a slice is merged to `main` only
  after it is validated. The 2026-12-16 cable validation slice followed that
  flow: developed and hardware-tested on `beta`, then merged to `main`.
- Batch 0 (2026-12-27, no hardware involved) landed on `beta`: `.gitattributes`
  keeps `*.sh` files LF on Windows checkouts (#7); README/architecture/protocol
  claims were reconciled with the validated state (#8); codecs now reject
  replies whose declared payload is shorter than their layout, with mock
  coverage for every verified-write path (#9, 66 tests). No device-facing
  behavior changed for well-formed replies: every captured hardware fixture
  still parses unchanged. The Windows working copy needs a fresh checkout
  for the `.gitattributes` rule to apply to `check-rules.sh` there.
- Issues #1, #2, #3, #4 and #6 are complete. Issue #5 (typed write/read-back
  commands) is largely implemented and hardware-validated over the USB cable
  for polling rate, DPI table, DPI colours, power debounce and the sensor
  payload; lighting and the fields listed under Next steps remain open.
- GitHub repository: `Leandro-74/OpenAjazz`.
- Rust workspace: `openjazz-protocol`, `openjazz-core` and `openjazzctl`.
  Project documentation, MIT license, CI and udev rule are in place.
- Typed CLI commands: `rate [--set Hz]`, `dpi`, `dpi-set`, `dpi-colors`,
  `dpi-color`, `power`, `power-set`, `sensor`, `sensor-set`, `sensor-lod`,
  `buttons`, plus `list`, `probe`, `read`, `info`, `watch` and confirm-gated
  `raw`. Writes verify the device ID (`N625`) first, send one SET with no
  blind retry, and read the setting back; a mismatch is reported as an error.
  `info` does not query the button table (`0x11`); use `buttons` or `read 11`.
- GET queries retry empty replies and sleep status frames three times with a
  short backoff. A mock transport covers retries, scans and the verified
  write paths (success, mismatch without SET retry, identity refusal).
- The `0x15` lighting reply arrived with an invalid checksum on every
  attempt over the cable; there is no lighting codec or write path yet.
  See PITFALLS.md.
- `0x10` firmware bytes differ by link (`84 01` via receiver 2026-12-07,
  `21 03` via cable 2026-12-16, repeated by `0x20` over the cable); do not
  treat either as canonical yet.
- The GUI is intentionally absent until the backend is validated on hardware.

## Verification

| System | Commit | Checks | Result |
| --- | --- | --- | --- |
| Windows, offline work machine (no device attached; Rust 1.99.1) | `9a7ecb4` | `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets` (46 tests), `cargo test --doc`, `cargo build --release`, `cargo run -p openjazzctl -- --help` | Pass. `packaging/check-rules.sh` did not pass here (CRLF checkout; fixed by `.gitattributes`, #7). |
| Windows, mouse attached over USB cable (AJ179 V2 Max `248a:5d2e`) | `beta` branch, 2026-12-16 validation slice | `cargo test --all-targets`, `cargo clippy --all-targets -- -D warnings`, release build; hardware write/read-back for rate, DPI table, DPI colours, power, sensor (each restored); full `info` re-read matches the pre-test baseline byte for byte except the known `0x15` anomaly | Pass for everything except lighting reads. |
| Arch Linux, home notebook (no device attached) | `b9f9ce4` | `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets` (66 tests), `cargo test --doc`, `cargo build --release`, `cargo run -p openjazzctl -- --help`, `./packaging/check-rules.sh` | Pass. |

## Hardware evidence

Captured on 2026-12-07 over the 2.4 GHz receiver (`249a:5c2f`), interface 2
(endpoints `0x84` IN / `0x05` OUT, 32-byte reports, no report ID, generic
desktop usage `0x01`/`0x00`):

- `0x10` reply: device ID `N625`, firmware bytes `84 01`, sensor ID `0x11`,
  capability byte `0x01`, not charging, battery 67%, checksum `0xc6`.
- Payload byte 10 is a live connected/awake flag: over the receiver it means
  the wireless mouse is connected; a later idle probe returned `0x00`
  (checksum `0xc5`). A cached `0x10` reply does not prove the mouse is awake.
- While asleep, other GETs returned `family 02 ff 00 ...` status frames
  (status `0x02`, byte 2 `0xff`, no payload); do not parse their payload.
- HIDAPI writes 33 bytes (`0x00` report ID plus the 32-byte report) and reads
  32 bytes.
- On 2026-12-16 over the USB cable (`248a:5d2e`, Windows/hidapi): all GET
  families answered except `0x15` (invalid checksum every attempt); SET
  requests for rate, DPI table, DPI colours, power and sensor were each
  validated by read-back and restored to the captured baseline. Full
  payloads are recorded in [PROTOCOL.md](PROTOCOL.md).

Full details: [PROTOCOL.md](PROTOCOL.md), [PITFALLS.md](PITFALLS.md) and
[REVERSE_ENGINEERING.md](REVERSE_ENGINEERING.md).

## Next steps

Batch plan (2026-12-27). Batch 0 above is done; the rest needs hardware or
the Windows capture machine, in this order:

1. Cable batch (#5): explain the `0x15` lighting reply (official-software
   capture per [CAPTURE_GUIDE.md](CAPTURE_GUIDE.md), or a mode-changing write
   observed visually with read-back attempts), then add the lighting codec,
   builder and CLI commands with the same write/read-back discipline. In the
   same batch, exercise the settings validated only in part: DPI active-stage
   switching, polling rates 125/500 Hz, the power fields beyond debounce,
   and sensor payload bytes 3–4.
2. Receiver batch (#10): repeat the essential reads and write/read-back
   cycles over the 2.4 GHz receiver with the mouse awake; capture `0x20`
   there and resolve the firmware-byte discrepancy with paired captures.
3. Capture/installer batch (#11): set up Windows capture and run
   `innoextract` on the official installer; cross-check DPI scaling for
   sensor `0x11`, sensor flag labels and bytes 3–4, battery percentage and
   supported lighting modes against the official software. Update
   [PROTOCOL.md](PROTOCOL.md) and [DEVICES.md](DEVICES.md) in the same
   commits as any correction.
4. Later work: buttons/profiles protocol and writes; factory reset behind
   explicit confirmation (only once lighting is resolved); GUI as a separate
   issue after the backend is validated.

## Blockers

- Lighting is blocked on the `0x15` framing anomaly: no valid reply has been
  captured yet, so no codec or write path can be validated. See
  PITFALLS.md and the open questions in [PROTOCOL.md](PROTOCOL.md).
- Receiver-path validation is still pending (#10): the settings reads/writes
  were confirmed over the cable only. Repeat them through the receiver with
  the mouse awake before claiming receiver support for writes.
- Some settings are only partially exercised on hardware: polling rates
  125/500 Hz, DPI active-stage switching, power fields beyond debounce, and
  sensor payload bytes 3–4 (Batch 1, #5).
- DPI scaling for sensor `0x11` and the sensor flag labels are hypotheses
  from public notes for a sibling model until cross-checked against the
  official software (#11).
- Windows capture is not set up on the capture machine at home, and the
  official installer has not been copied to the Linux machine at home for
  `innoextract` (#11). Procedure: [CAPTURE_GUIDE.md](CAPTURE_GUIDE.md).
