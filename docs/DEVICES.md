# Devices

## Supported

| Model | Device ID | 2.4 GHz | USB cable | Configuration interface | Status |
| --- | --- | --- | --- | --- | --- |
| AJAZZ AJ179 V2 Max | `N625` | `249a:5c2f` | `248a:5c2e`, `248a:5d2e`, `248a:5e2e` | 2 | Descriptor, detection, `0x10` and settings reads/writes confirmed over cable and receiver; lighting open |

## Detection

1. Enumerate HID devices with `hidapi`.
2. Keep entries whose VID/PID match the table above.
3. Prefer interface 2.
4. If the cable and the receiver are both present, prefer the cable.
5. Read the `0x10` device information and confirm the device ID before writing.

The interface descriptor uses generic desktop usage (`0x01`/`0x00`), so usage
page matching is not enough.

## Capability status

Validated over the USB cable (2026-12-16, extended 2026-12-27) and over the
2.4 GHz receiver (2026-12-27, mouse awake) by write/read-back, with the
original values restored after each test:

- [x] Device information and battery.
- [x] DPI stages and colours (raw values; DPI scaling for sensor `0x11`
  unconfirmed; active-stage switching exercised 2026-12-27).
- [x] Polling rate (125–1000 Hz; all four rates exercised).
- [ ] Lighting (`0x15` reply fails its checksum; no codec yet).
- [x] Sensor payload (bytes 0–2 writable and read back; bytes 3–4 are not
  stored through SET and read back unchanged; lift-off/motion-sync/
  angle-snap labels still hypothesis).
- [x] Power (every named field exercised by write/read-back; trailing byte
  is ignored by the device).
- [ ] Buttons and macros (read-only raw table exists; writes later).
- [ ] Profiles (later).

## Hardware snapshot

Captured on 2026-12-07 over the 2.4 GHz receiver:

- Device ID: `N625`.
- Firmware bytes: `84 01`.
- Sensor ID: `0x11`.
- Capability byte: `0x01`.
- Battery: 67%, not charging.
- Connected/awake flag: yes while awake over the receiver. A later probe
  returned `0x00`, confirming that this is a live flag. The receiver still
  answers with cached information while the mouse is idle.

Captured on 2026-12-16 over the USB cable (`248a:5d2e`):

- Device ID: `N625`, firmware bytes `21 03`, sensor ID `0x11`, capability
  `0x01`, charging yes, battery 100%.
- Settings baseline: 250 Hz; DPI stages raw 24/44/76/82/81/86 (3 stages,
  stage 1 active); sensor payload `02 00 00 01 00`; power sleep 30,
  wake-on-move yes, light-off-idle no, debounce 8.
- The firmware bytes differ from the receiver capture (`84 01`). Whether
  they are link-specific or changed with firmware is unresolved; `0x20`
  over the cable returned the same `21 03`.

Captured again on 2026-12-27 over the 2.4 GHz receiver (same day as the
cable capture above): `0x10` firmware bytes `84 01` again (charging no,
battery 100%), while `0x20` returned `21 03` — so the `0x10` firmware field
is link-dependent and `0x20` is the link-independent reply. All settings
payloads matched the cable baseline, and every typed write path passed
write/read-back through the receiver and was restored.

The firmware version format, the sensor name and the capability-byte meaning are
still unconfirmed.

## Adding a model

Do not assume that another AJAZZ model shares this protocol. Add a new entry only
after a capture or a hardware read-back confirms the identifiers and the
capability set. Keep unconfirmed models clearly marked.
