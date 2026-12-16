# Status

Last updated: 2026-12-16.

## Current state

- Work happens on the `beta` branch first; a slice is merged to `main` only
  after it is validated on hardware. The 2026-12-16 cable validation slice
  (below) followed that flow: developed and hardware-tested on `beta`, then
  merged to `main`.
- Issues #1, #2, #4 and #6 are complete. Issue #3 (awake settings baseline)
  was satisfied over the USB cable on 2026-12-16 except for lighting.
  Issue #5 (typed write/read-back commands) is largely implemented and
  hardware-validated for polling rate, DPI table, DPI colours, power and
  the sensor payload; lighting remains open.
- GitHub repository: `Leandro-74/OpenAjazz`.
- Rust workspace: `openjazz-protocol`, `openjazz-core` and `openjazzctl`.
  Project documentation, MIT license, CI and udev rule are in place.
- On 2026-12-16 the mouse was attached to the Windows work machine over the
  USB cable (`248a:5d2e`, interface 2). `list`, `probe`, `info`, `read`,
  `watch` and `raw` all worked through hidapi on Windows; the documented
  Linux/`hidraw` path was confirmed earlier (2026-12-07) over the receiver.
- Typed CLI commands now exist: `rate [--set Hz]`, `dpi`, `dpi-set`,
  `dpi-colors`, `dpi-color`, `power`, `power-set`, `sensor`, `sensor-set`,
  `sensor-lod`, `buttons`. Writes verify the device ID (`N625`) first, send
  one SET with no blind retry, and read the setting back; a mismatch is
  reported as an error.
- GET queries retry empty replies and sleep status frames three times with a
  short backoff. A mock transport covers retries, scans and the verified
  write paths (success, mismatch without SET retry, identity refusal).
- Hardware-validated by write/read-back on 2026-12-16, each restored to the
  captured baseline afterwards: polling rate, DPI table stage 1, DPI colour
  stage 1, power debounce, sensor lift-off and sensor payload bytes 1–2.
  DPI scaling for sensor `0x11`, the sensor flag labels (motion sync / angle
  snap), sensor bytes 3–4, and everything about lighting are still open.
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
| Windows, offline work machine (no device attached; Rust 1.99.1) | `9a7ecb4` | `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets` (46 tests), `cargo test --doc`, `cargo build --release`, `cargo run -p openjazzctl -- --help` | Pass. `packaging/check-rules.sh` did not pass here; see Blockers. |
| Windows, mouse attached over USB cable (AJ179 V2 Max `248a:5d2e`) | `beta` branch, 2026-12-16 validation slice | `cargo test --all-targets`, `cargo clippy --all-targets -- -D warnings`, release build; hardware write/read-back for rate, DPI table, DPI colours, power, sensor (each restored); full `info` re-read matches the pre-test baseline byte for byte except the known `0x15` anomaly | Pass for everything except lighting reads. |
| Arch Linux, home notebook (hardware host) | last hardware evidence from 2026-12-07 commits | Automated suite | No passing record in this file; treat as unverified until it is run there. |

## Hardware evidence

Captured on 2026-12-07 over the 2.4 GHz receiver (`249a:5c2f`), interface 2
(endpoints `0x84` IN / `0x05` OUT, 32-byte reports, no report ID, generic
desktop usage `0x01`/`0x00`):

- `0x10` reply: device ID `N625`, firmware bytes `84 01`, sensor ID `0x11`,
  capability byte `0x01`, not charging, battery 67%, checksum `0xc6`.
- Payload byte 10 is a live wireless-connected flag: a later idle probe
  returned `0x00` (checksum `0xc5`). A cached `0x10` reply does not prove the
  mouse is awake.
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

1. Lighting: explain the `0x15` reply (official-software capture per
   [CAPTURE_GUIDE.md](CAPTURE_GUIDE.md), or a mode-changing write observed
   visually with read-back attempts), then add the codec, builder and CLI
   commands with the same write/read-back discipline. Factory reset still
   needs explicit confirmation and is out of scope until then.
2. Repeat the essential reads over the 2.4 GHz receiver (mouse awake) and
   confirm the firmware-byte discrepancy and `0x20` behaviour there.
3. Cross-check semantics against the official software: DPI scaling for
   sensor `0x11`, sensor flag labels and bytes 3–4, supported lighting
   modes. Update [PROTOCOL.md](PROTOCOL.md) and [DEVICES.md](DEVICES.md) in
   the same commits as any correction.
4. Buttons/profiles are later work. GUI: scope a separate issue after the
   backend is validated.

## Blockers

- Lighting is blocked on the `0x15` framing anomaly: no valid reply has been
  captured yet, so no codec or write path can be validated. See
  PITFALLS.md and the open questions in [PROTOCOL.md](PROTOCOL.md).
- Receiver-path validation is still pending: the settings reads/writes were
  confirmed over the cable only. Repeat them through the receiver with the
  mouse awake before claiming receiver support for writes.
- DPI scaling for sensor `0x11` and the sensor flag labels are hypotheses
  from public notes for a sibling model until cross-checked against the
  official software.
- Windows capture is not set up on the capture machine at home. Procedure:
  [CAPTURE_GUIDE.md](CAPTURE_GUIDE.md).
- The official installer must be copied to the Linux machine at home for
  `innoextract` so `config.xml` and the device XML can be inspected.
- `packaging/check-rules.sh` fails on the offline Windows machine: it is a
  Linux/udev script, and this checkout has no `.gitattributes`, so with
  `core.autocrlf=true` the working copy is CRLF and bash rejects
  `set -euo pipefail\r`. The indexed blob is LF, so a Linux checkout is
  unaffected; a future fix is an `eol=lf` attribute for `*.sh`.
