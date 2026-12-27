# Hardware Validation Checklist

Use this checklist before closing a protocol issue. It covers read-only checks
and, once write support exists, the write/read-back/restore cycle.

## Safety

- Never send a firmware update command.
- Close the official AJAZZ software before writing settings.
- Save a baseline with `openjazzctl info` before the first write.
- Change one setting at a time.
- Read the value back after every write.
- Restore the original value after the test.
- Stop on the first unexpected reply and save the output.

## Environment

| Item | Value |
| --- | --- |
| Date | |
| Linux distribution and kernel | |
| Rust version | |
| OpenAjazz commit | |
| Link (USB cable or 2.4 GHz receiver) | |
| USB ID | |
| Device ID | |
| Firmware bytes | |
| Official driver version | |

## Preconditions

- [ ] udev rule installed and `getfacl /dev/hidraw*` shows the current user.
- [ ] `openjazzctl list` shows the configuration interface.
- [ ] The official software is closed.
- [ ] The mouse is awake.
- [ ] `openjazzctl probe` shows the connected/awake flag set (over the
  receiver: `Wireless connected: yes`; over the cable the same byte is a
  generic connected flag).
- [ ] Baseline saved with `openjazzctl info --timeout 2000 > captures/baseline.txt`.

## Research commands

- [ ] `openjazzctl raw` without `--confirm` refuses to send.
- [ ] Start `openjazzctl watch --count 1 --timeout 5000` in one terminal.
- [ ] In another terminal, run `openjazzctl raw --confirm "10 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00"`.
- [ ] `watch` prints the `0x10` reply.

## Read-only checks

Run:

```bash
openjazzctl info --timeout 2000
```

Record every family:

| Family | Purpose | Reply status | Payload | Notes |
| --- | --- | --- | --- | --- |
| `0x10` | Device information | | | |
| `0x12` | Polling rate | | | |
| `0x13` | DPI table | | | |
| `0x14` | DPI colours | | | |
| `0x15` | Lighting | | | |
| `0x16` | Sensor | | | |
| `0x17` | Power | | | |
| `0x20` | Firmware bytes | | | |

Compare the values with the official software where possible. If the mouse
sleeps, move it and run the command again.

## Write checks

Only run these after the write commands are implemented and reviewed.

### Polling rate

- [ ] Record the original value.
- [ ] Set 500 Hz.
- [ ] Read back 500 Hz.
- [ ] Restore the original value.
- [ ] Read back the original value.

### DPI

- [ ] Record the full six-stage table and the active stage.
- [ ] Change stage 1 to a distinctive value.
- [ ] Read back the table.
- [ ] Restore the original stage 1.
- [ ] Switch the active stage and restore it.

### DPI colours

- [ ] Record the six colours.
- [ ] Set stage 1 to a distinctive colour.
- [ ] Read back the colour.
- [ ] Restore the original colour.

### Lighting

- [ ] Record the original mode, brightness, speed and colour.
- [ ] Set steady red at maximum brightness.
- [ ] Read back the state.
- [ ] Confirm the physical LED.
- [ ] Restore the original state.

### Sensor

- [ ] Record all five raw sensor payload bytes, the provisional labels
  (lift-off, motion sync, angle snap), and any ripple control the official
  app exposes.
- [ ] Toggle one value.
- [ ] Read it back.
- [ ] Restore it.
- [ ] Repeat for each value.

### Power

- [ ] Record sleep, wake on movement, idle light-off and debounce.
- [ ] Change debounce to 10 ms.
- [ ] Read it back.
- [ ] Restore the original value.
- [ ] Repeat for the other fields if they are safe to observe.

### Factory reset

- [ ] Confirm explicitly with the user.
- [ ] Save a full baseline first.
- [ ] Run the reset.
- [ ] Read all settings and record the factory values.
- [ ] Do not run this as part of routine validation.

## Results

| Check | Expected | Observed | Pass |
| --- | --- | --- | --- |
| Device information | | | |
| Polling read | | | |
| Polling write/read-back | | | |
| DPI read | | | |
| DPI write/read-back | | | |
| DPI colours read | | | |
| DPI colours write/read-back | | | |
| Lighting read | | | |
| Lighting write/read-back | | | |
| Sensor read | | | |
| Sensor write/read-back | | | |
| Power read | | | |
| Power write/read-back | | | |

## Completed session: 2026-12-16, USB cable

Windows host (hidapi), AJAZZ AJ179 V2 Max `248a:5d2e`, device `N625`,
firmware bytes `21 03`. Baseline captured with `info --timeout 2000`;
details and payloads in `docs/PROTOCOL.md`.

Done and restored to baseline afterwards:

- Polling rate write/read-back (250 → 1000 → 250 Hz).
- DPI stage 1 write/read-back (raw 24 → 25 → 24; other stages unchanged).
- DPI colour stage 1 write/read-back (`#e616e6` → `#000000` → restored).
- Power debounce write/read-back (8 → 9 → 8 ms).
- Sensor lift-off write/read-back (2 → 1 → 2) and payload bytes 1–2 toggled
  individually via `raw --confirm`, then restored; `sensor-set` re-tested
  the same bytes through the typed path.

Still pending from this checklist:

- Lighting read/write: the `0x15` reply fails its checksum (see PITFALLS.md).
- DPI active-stage switching (completed 2026-12-27, see below).
- Every check repeated over the 2.4 GHz receiver with the mouse awake
  (completed 2026-12-27, see below).
- Cross-checks against the official software (DPI scaling, sensor labels).

## Completed session: 2026-12-27, USB cable (Arch Linux)

Baseline identical to the 2026-12-16 session; the post-session `info` output
matched the pre-session baseline byte for byte. Details in
`docs/PROTOCOL.md` ("Additional cable validation").

Done and restored to baseline afterwards:

- Polling rates 125 Hz and 500 Hz write/read-back (125 → 500 → 250 Hz).
- DPI active-stage switching via raw SET and the typed `dpi-active`
  command (stage 1 → 2 → 1); stages and count preserved. Stage numbers
  beyond the configured count are refused before any SET is sent.
- Power sleep timer (30 → 31 → 30), wake-on-move and light-off-on-idle
  toggles, each verified by read-back and restored.
- Sensor bytes 3–4 and power trailing byte: raw SET toggles read back
  unchanged, so the device does not store them through SET.
- Lighting GET variants (byte 3 = `01`/`02`, captured with `watch`):
  no well-formed reply; the `0x15` anomaly is unchanged.

Still pending from this checklist:

- Lighting read/write: blocked on the `0x15` anomaly; needs an
  official-software capture (#11).
- Every check repeated over the 2.4 GHz receiver with the mouse awake
  (completed 2026-12-27, see below).
- Cross-checks against the official software (DPI scaling, sensor labels
  and bytes 3–4 meanings, battery percentage).

## Completed session: 2026-12-27, 2.4 GHz receiver (Arch Linux)

Receiver `249a:5c2f` interface 2, mouse awake. Details in
`docs/PROTOCOL.md` ("Receiver validation").

Done and restored to baseline afterwards:

- Full awake baseline: every family answered except `0x15`, which returned
  the identical invalid-checksum frame as over the cable. Settings matched
  the cable baseline; `0x10` firmware bytes were `84 01` while `0x20`
  returned `21 03` (link-independent), resolving the firmware discrepancy.
- Typed write/read-back/restore over the receiver for every SET path:
  polling rate, DPI table stage 1, DPI active stage, DPI colour stage 1,
  power debounce, and sensor lift-off.
- `watch` captured the reply to a raw `0x10` GET over the receiver.
- Final `info`/`buttons` outputs matched the receiver baseline byte for
  byte. No sleep frames were observed while the mouse was awake.

Still pending from this checklist:

- Lighting read/write: blocked on the `0x15` anomaly; needs an
  official-software capture (#11).
- Cross-checks against the official software (DPI scaling, sensor labels
  and bytes 3–4 meanings, battery percentage).

## On failure

1. Stop writing.
2. Save `openjazzctl info` output.
3. Note the last command and the raw reply.
4. Open an issue with the output, the firmware bytes and the link type.
5. Do not retry with guessed bytes.
