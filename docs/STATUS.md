# Status

Last updated: 2026-12-15.

## Current state

- Issues #1, #2, #4 and #6 are complete. Issue #3 is open and blocked on an
  awake mouse. Issue #5 is partially advanced: the SET frame builders now exist
  as unconfirmed protocol code, but no command sends them yet.
- GitHub repository: `Leandro-74/OpenAjazz`.
- Rust workspace: `openjazz-protocol`, `openjazz-core` and `openjazzctl`.
  Project documentation, MIT license, CI and udev rule are in place.
- `openjazzctl list` identifies interface 2. `probe`, `read` and `info` print
  raw replies. `watch` and the confirm-gated `raw` are verified on hardware.
- GET queries retry empty replies and sleep status frames three times with a
  short backoff. A mock transport covers the retry and scan paths.
- Read-only codecs are implemented for polling rate, DPI table, DPI colours
  and power. Experimental SET builders mirror those layouts
  (`0x02`/`0x01`, `0x03`/`0x25`, `0x04`/`0x12`, `0x07`/`0x04`) and are covered
  by synthetic-fixture round-trip tests. Lighting and sensor have no builder
  yet. Nothing here is hardware-confirmed beyond the `0x10` reply.
- The GUI is intentionally absent until the backend is validated on hardware.
- The mouse lives with the personal notebook at home. The Windows machine used
  for the offline work in this session never has access to it and is not the
  capture machine; hardware validation happens on the home notebook.

## Verification

| System | Commit | Checks | Result |
| --- | --- | --- | --- |
| Windows, offline work machine (no device attached; Rust 1.99.1) | `9a7ecb4` | `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all-targets` (46 tests), `cargo test --doc`, `cargo build --release`, `cargo run -p openjazzctl -- --help` | Pass. `packaging/check-rules.sh` did not pass here; see Blockers. |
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

Full details: [PROTOCOL.md](PROTOCOL.md), [PITFALLS.md](PITFALLS.md) and
[REVERSE_ENGINEERING.md](REVERSE_ENGINEERING.md).

## Next steps

Do this in one session on the home notebook, mouse awake and moved often:

1. #3: `openjazzctl probe`, then `openjazzctl info --timeout 2000`, saving the
   baseline. Record families `0x12` to `0x17` and `0x20`; compare against the
   official software where possible.
2. Confirm or correct the read codecs and the SET builders against those
   reads and the official-software captures from
   [CAPTURE_GUIDE.md](CAPTURE_GUIDE.md) (capture machine at home, not the
   offline Windows machine). Update [PROTOCOL.md](PROTOCOL.md) and
   [DEVICES.md](DEVICES.md) in the same commits.
3. #5, only after step 2: add core/CLI write commands with identity check
   before writing, one setting at a time, read-back, mismatch reporting and
   restore. Factory reset needs explicit confirmation. Repeat the essential
   checks over the USB cable.
4. GUI: scope a separate issue after the backend is validated.

## Blockers

- The user is away from home and the mouse is on the home notebook, so the
  awake `info` pass (#3) and every hardware confirmation (#5) must wait. The
  offline Windows machine has no access to the mouse at any time.
- Read codecs, SET builders, lighting and sensor layouts remain hypotheses
  until awake reads and captures confirm them. See the open questions in
  [PROTOCOL.md](PROTOCOL.md).
- Windows capture is not set up on the capture machine at home. Procedure:
  [CAPTURE_GUIDE.md](CAPTURE_GUIDE.md).
- The official installer must be copied to the Linux machine at home for
  `innoextract` so `config.xml` and the device XML can be inspected.
- `packaging/check-rules.sh` fails on the offline Windows machine: it is a
  Linux/udev script, and this checkout has no `.gitattributes`, so with
  `core.autocrlf=true` the working copy is CRLF and bash rejects
  `set -euo pipefail\r`. The indexed blob is LF, so a Linux checkout is
  unaffected; a future fix is an `eol=lf` attribute for `*.sh`.
