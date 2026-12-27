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
- Batch 1 (2026-12-27, Arch Linux, USB cable) exercised the remaining cable
  checks and restored the baseline afterwards (final `info` output identical
  to the pre-session baseline): polling rates 125/500 Hz, DPI active-stage
  switching (raw-proven, then typed as `dpi-active`), every named power
  field, and the sensor/power unknown bytes — the device does not store the
  sensor bytes 3–4 or the power trailing byte through SET. Lighting GET
  variants produced no well-formed reply, so lighting stays blocked (#5/#11).
- Issues #1, #2, #3, #4 and #6 are complete. Issue #5 (typed write/read-back
  commands) is largely implemented and hardware-validated over the USB cable
  for polling rate, DPI table and active stage, DPI colours, power and the
  sensor payload; lighting remains open.
- Batch 2 (2026-12-27, Arch Linux, 2.4 GHz receiver, mouse awake) validated
  every typed write path over the receiver with restore (final `info`
  identical to the receiver baseline), plus `watch`/`raw`. Paired same-day
  captures resolved the firmware bytes: the `0x10` field is link-dependent
  (`84 01` receiver vs `21 03` cable) while `0x20` returns `21 03` on both
  links. The `0x15` anomaly is identical over the receiver.
- GitHub repository: `Leandro-74/OpenAjazz`.
- Rust workspace: `openjazz-protocol`, `openjazz-core` and `openjazzctl`.
  Project documentation, MIT license, CI and udev rule are in place.
- Typed CLI commands: `rate [--set Hz]`, `dpi`, `dpi-set`, `dpi-active`,
  `dpi-colors`,
  `dpi-color`, `power`, `power-set`, `sensor`, `sensor-set`, `sensor-lod`,
  `buttons`, plus `list`, `probe`, `read`, `info`, `watch` and confirm-gated
  `raw`. Writes verify the device ID (`N625`) first, send one SET with no
  blind retry, and read the setting back; a mismatch is reported as an error.
  `info` does not query the button table (`0x11`); use `buttons` or `read 11`.
- GET queries retry empty replies and sleep status frames three times with a
  short backoff. A mock transport covers retries, scans and the verified
  write paths (success, mismatch without SET retry, identity refusal).
- The `0x15` lighting reply arrived with an invalid checksum on every
  attempt over both links; there is no lighting codec or write path yet.
  See PITFALLS.md.
- The GUI is intentionally absent until the backend is validated on hardware.

## Verification

| System | Commit | Checks | Result |
| --- | --- | --- | --- |
| Windows, offline work machine (no device attached; Rust 1.99.1) | `9a7ecb4` | `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets` (46 tests), `cargo test --doc`, `cargo build --release`, `cargo run -p openjazzctl -- --help` | Pass. `packaging/check-rules.sh` did not pass here (CRLF checkout; fixed by `.gitattributes`, #7). |
| Windows, mouse attached over USB cable (AJ179 V2 Max `248a:5d2e`) | `beta` branch, 2026-12-16 validation slice | `cargo test --all-targets`, `cargo clippy --all-targets -- -D warnings`, release build; hardware write/read-back for rate, DPI table, DPI colours, power, sensor (each restored); full `info` re-read matches the pre-test baseline byte for byte except the known `0x15` anomaly | Pass for everything except lighting reads. |
| Arch Linux, home notebook (no device attached) | `b9f9ce4` | `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets` (66 tests), `cargo test --doc`, `cargo build --release`, `cargo run -p openjazzctl -- --help`, `./packaging/check-rules.sh` | Pass. |
| Arch Linux, mouse attached over USB cable (AJ179 V2 Max `248a:5d2e`) | `beta` at `f359ada`, 2026-12-27 | Full automated battery (67 tests) plus hardware write/read-back with restore: rates 125/500 Hz, DPI active-stage (raw and `dpi-active`), power sleep/wake/light-off/debounce fields; sensor bytes 3–4 and the power trailing byte read back unchanged after raw toggles; final `info` identical to baseline except the known `0x15` anomaly | Pass for everything except lighting. |
| Arch Linux, mouse awake over 2.4 GHz receiver (`249a:5c2f`) | `beta` at `7e8d2a6`, 2026-12-27 | Full automated battery (67 tests) plus hardware write/read-back with restore for every typed SET path (rate, DPI table/active/colour, power debounce, sensor lift-off); `watch` captured a raw `0x10` GET; final `info`/`buttons` identical to receiver baseline except the known `0x15` anomaly | Pass for everything except lighting. |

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
- On 2026-12-27 over the same cable (`248a:5d2e`, Arch Linux/`hidraw5`): the
  baseline was byte-identical to 2026-12-16. Rates 125/500 Hz, DPI
  active-stage switching, and every named power field were validated by
  write/read-back and restored. Raw toggles of sensor bytes 3–4 and the
  power trailing byte read back unchanged (device does not store them).
  Lighting GET variants (`0x15` byte 3 = `01`/`02`, via `watch`) produced no
  well-formed reply; no lighting SET was guessed. Details in
  [PROTOCOL.md](PROTOCOL.md).
- On 2026-12-27 over the receiver (`249a:5c2f`, Arch Linux/`hidraw5`, mouse
  awake): settings payloads matched the cable baseline; `0x10` firmware
  bytes were `84 01` (charging no) while `0x20` returned `21 03` as over the
  cable, resolving the link discrepancy. Every typed SET path passed
  write/read-back and was restored; `0x15` returned the identical invalid
  frame as over the cable. Details in [PROTOCOL.md](PROTOCOL.md).

Full details: [PROTOCOL.md](PROTOCOL.md), [PITFALLS.md](PITFALLS.md) and
[REVERSE_ENGINEERING.md](REVERSE_ENGINEERING.md).

## Next steps

Batch plan (2026-12-27). Batches 0, 1 and 2 are done; the rest needs the
Windows capture machine or the official installer:

1. Lighting (#5, via #11): explain the `0x15` reply from an
   official-software capture per [CAPTURE_GUIDE.md](CAPTURE_GUIDE.md) (GET
   variants alone did not produce a well-formed reply), then add the
   lighting codec, builder and CLI commands with the same write/read-back
   discipline.
2. Capture/installer batch (#11): set up Windows capture and run
   `innoextract` on the official installer; cross-check DPI scaling for
   sensor `0x11`, sensor flag labels and the meaning of bytes 3–4, battery
   percentage and supported lighting modes against the official software.
   Update [PROTOCOL.md](PROTOCOL.md) and [DEVICES.md](DEVICES.md) in the same
   commits as any correction.
3. Later work: buttons/profiles protocol and writes; factory reset behind
   explicit confirmation (only once lighting is resolved); GUI as a separate
   issue after the backend is validated.

## Blockers

- Lighting is blocked on the `0x15` framing anomaly: no valid reply has been
  captured yet, so no codec or write path can be validated. See
  PITFALLS.md and the open questions in [PROTOCOL.md](PROTOCOL.md).
- Writes through the receiver are validated only while the mouse is awake
  (Batch 2); behavior if it falls asleep mid-write is documented behavior of
  the read-back error path, not a separate validation target (#10).
- The meanings of sensor payload bytes 3–4 are still open, although Batch 1
  showed the device does not store them through the `0x06` SET (#11).
- DPI scaling for sensor `0x11` and the sensor flag labels are hypotheses
  from public notes for a sibling model until cross-checked against the
  official software (#11).
- Windows capture is not set up on the capture machine at home, and the
  official installer has not been copied to the Linux machine at home for
  `innoextract` (#11). Procedure: [CAPTURE_GUIDE.md](CAPTURE_GUIDE.md).
