# AJAZZ AJ179 V2 Max Protocol

Status: **draft**. Only the USB descriptor is confirmed. The wire format below is
the working hypothesis until the first captures and read-back checks on real
hardware.

## Implementation status

- `Frame` builder/parser and checksum validation are implemented.
- The `0x10` device-information reply parser is implemented.
- `openjazzctl list` identifies interface 2 at `/dev/hidraw4`.
- `openjazzctl probe` is ready, but the hardware reply has not been recorded
  yet because the udev rule is not installed.

## Device and interface

| Item | Value |
| --- | --- |
| Device | AJAZZ AJ179 V2 Max |
| Device ID | `N625` (to confirm) |
| 2.4 GHz receiver | `249a:5c2f` |
| USB cable | `248a:5c2e`, `248a:5d2e`, `248a:5e2e` |
| Configuration interface | USB interface 2 |
| Endpoints | `0x84` IN, `0x05` OUT |
| Report size | 32 bytes |
| Report ID | none |
| Descriptor usage | generic desktop `0x01`/`0x00` |

The receiver exposes three HID interfaces. The first two are boot mouse and boot
keyboard. The third is the configuration interface used here.

## Report layout

Working hypothesis:

```text
offset  size  meaning
0       1     command family
1       1     status (0x00 in requests; 0x00 OK, 0x01 no answer, 0x02 asleep in replies)
2       1     mode: 0x01 SET, 0x00 GET; macro chunks use (index << 4) | count
3       1     opcode on SET, meaningful payload length on replies
4       27    payload, zero padded
31      1     checksum = sum(bytes 4..=30) & 0xff
```

The public notes disagree about bytes 2 and 3. One describes byte 2 as a chunk
descriptor and byte 3 as a payload length. That conflicts with SET commands such
as the DPI table, where byte 3 carries the sub-command `0x25` and the payload is
27 bytes. The capture phase must settle this.

## Replies

- A reply echoes the command family in byte 0.
- Byte 1 is a status. `0x00` means OK; `0x01` means the receiver could not get an
  answer from the mouse; `0x02` means the mouse is asleep or not connected.
- Byte 3 appears to carry the number of meaningful payload bytes.
- Frames starting with `0xc0` are unsolicited status pushes, not replies.

## Command families

All rows below are hypotheses from public protocol notes and must be confirmed.

| Family | Direction | Opcode | Purpose |
| --- | --- | --- | --- |
| `0x10` | GET | - | Device information |
| `0x11` | GET | - | Button/key table (disputed) |
| `0x12` | GET | - | Polling rate |
| `0x13` | GET | - | DPI table |
| `0x14` | GET | - | DPI stage colours |
| `0x15` | GET | - | Lighting state |
| `0x16` | GET | - | Sensor settings |
| `0x17` | GET | - | Power settings |
| `0x20` | GET | - | Receiver firmware or battery (disputed) |
| `0x02` | SET | `0x01` | Polling rate |
| `0x03` | SET | `0x25` | DPI table |
| `0x04` | SET | `0x12` | DPI stage colours |
| `0x05` | SET | varies | Lighting |
| `0x06` | SET | `0x05` | Sensor settings |
| `0x07` | SET | `0x04` | Power settings |
| `0x0d` | SET | `0x01` | Reset polling rate |
| `0x0e` | SET | `0x01` | Reset lighting |
| `0x0f` | SET | `0x01` | Factory reset |

## Device information

The `0x10` reply is expected to contain:

| Payload byte | Meaning |
| --- | --- |
| 0..3 | Device ID, four ASCII bytes (`N625`) |
| 8..9 | Firmware version (to confirm) |
| 10 | Sensor ID |
| 11 | Polling-rate capability |
| 12 | Charging flag |
| 13 | Battery percentage |
| 14 | Wireless mouse connected |

The battery byte is expected to be a 0-100 percentage. Confirm it against the
mouse's own status push and the official software.

## Open questions

- Exact meaning of bytes 2 and 3 in requests and replies.
- Battery source: `0x10` payload byte 9 (wire byte 13) or `0x20`.
- Sensor ID and DPI encoding for the PAW3311.
- Supported lighting modes on this model.
- Whether the button table has 6 or 9 slots.
- Whether a button-table read-back exists.
- Report ID handling in `hidapi` on Linux.

## Sources

- USB descriptor captured from the connected receiver on 2026-12-07.
- Public notes: [`Rockeyxx/aj179-linux`](https://github.com/Rockeyxx/aj179-linux)
  (MIT) and [`Geovane2dd/Ajazzy`](https://github.com/Geovane2dd/Ajazzy)
  (GPL-3.0), used only as hypotheses. See
  [`REVERSE_ENGINEERING.md`](REVERSE_ENGINEERING.md).
