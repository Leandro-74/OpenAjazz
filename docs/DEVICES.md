# Devices

## Supported

| Model | Device ID | 2.4 GHz | USB cable | Configuration interface | Status |
| --- | --- | --- | --- | --- | --- |
| AJAZZ AJ179 V2 Max | `N625` (to confirm) | `249a:5c2f` | `248a:5c2e`, `248a:5d2e`, `248a:5e2e` | 2 | USB descriptor and interface detection confirmed; `0x10` reply pending hardware probe |

## Detection

1. Enumerate HID devices with `hidapi`.
2. Keep entries whose VID/PID match the table above.
3. Prefer interface 2.
4. If the cable and the receiver are both present, prefer the cable.
5. Read the `0x10` device information and confirm the device ID before writing.

The interface descriptor uses generic desktop usage (`0x01`/`0x00`), so usage
page matching is not enough.

## Capability status

No setting has been validated on hardware yet. The status will change as each
command is captured and read back:

- [ ] Device information and battery.
- [ ] DPI stages and colours.
- [ ] Polling rate.
- [ ] Lighting.
- [ ] Sensor.
- [ ] Power.
- [ ] Buttons and macros (later).
- [ ] Profiles (later).

## Adding a model

Do not assume that another AJAZZ model shares this protocol. Add a new entry only
after a capture or a hardware read-back confirms the identifiers and the
capability set. Keep unconfirmed models clearly marked.
