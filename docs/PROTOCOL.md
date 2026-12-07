# AJAZZ AJ179 V2 Max Protocol

Status: **partially confirmed**. The framing, checksum, GET request and the
`0x10` device-information reply were confirmed on hardware on 2026-12-07.
Setting commands remain hypotheses until captured and validated.

## Implementation status

- `Frame` builder/parser and checksum validation are implemented.
- The `0x10` device-information reply parser is implemented and tested against a
  hardware fixture.
- `openjazzctl list` identifies interface 2 at `/dev/hidraw4`.
- `openjazzctl probe` reads the device information over the 2.4 GHz receiver.
- No setting has been written to the mouse yet.

## Device and interface

| Item | Value |
| --- | --- |
| Device | AJAZZ AJ179 V2 Max |
| Device ID | `N625` (confirmed) |
| 2.4 GHz receiver | `249a:5c2f` |
| USB cable | `248a:5c2e`, `248a:5d2e`, `248a:5e2e` |
| Configuration interface | USB interface 2 |
| Endpoints | `0x84` IN, `0x05` OUT |
| Report size | 32 bytes |
| Report ID | none |
| Descriptor usage | generic desktop `0x01`/`0x00` |

The receiver exposes three HID interfaces. The first two are boot mouse and boot
keyboard. The third is the configuration interface used here.

## Confirmed framing

### GET request

A GET request is a 32-byte report with the family in byte 0 and zeroes
everywhere else:

```text
10 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
```

### Reply

The reply to the `0x10` GET confirmed the following layout:

```text
byte 0      command family (0x10)
byte 1      status (0x00 = OK)
byte 2      0x01
byte 3      number of meaningful payload bytes (0x0b = 11)
bytes 4..30 payload, zero padded
byte 31     checksum
```

This resolves the public-notes disagreement: byte 3 is the payload length in a
reply, while it carries an opcode in a SET request. Byte 2 is `0x00` in a GET
request and `0x01` in a successful reply.

### Error status frames

When the mouse is asleep or not connected, the receiver answers a GET with a
short status frame:

```text
12 02 ff 00 00 00 00 00 00 00 00 00 00 00 00 00
00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
```

- Byte 1 is `0x02`.
- Byte 2 is `0xff`.
- Byte 3 is `0x00`, so there is no payload.
- The family byte still echoes the request.

Do not parse the payload of an error status frame.

### Checksum

The checksum is the sum of bytes 4 through 30, modulo 256:

```text
4e + 36 + 32 + 35 + 84 + 01 + 11 + 01 + 00 + 43 + 01 = 0x1c6
0x1c6 & 0xff = 0xc6
```

## Hardware evidence: `0x10`

Captured on 2026-12-07 over the 2.4 GHz receiver, interface 2:

```text
Request: 10 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
         00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
Reply:   10 00 01 0b 4e 36 32 35 84 01 11 01 00 43 01 00
         00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 c6
```

Parsed values:

| Field | Value | Status |
| --- | --- | --- |
| Device ID | `N625` | Confirmed |
| Firmware bytes | `84 01` | Raw; version format unconfirmed |
| Sensor ID | `0x11` | ID confirmed; sensor name unconfirmed |
| Capability byte | `0x01` | Value confirmed; meaning unconfirmed |
| Charging | no | Confirmed |
| Battery | 67% | Location confirmed; percentage cross-check pending |
| Wireless connected | yes while awake | Confirmed live flag |

A second probe about a minute later, while the mouse was idle, returned the same
bytes except payload byte 10 was `0x00` and the checksum was `0xc5`. The receiver
still answers the cached `0x10` information. This confirms that payload byte 10
is a live wireless-connected/awake flag, not a constant.

The USB device descriptor reports `bcdDevice 1.84`. The firmware bytes may be a
little-endian BCD version (`0x0184` = 1.84), but the CLI prints them raw.

## Device information fields

The `0x10` reply payload is expected to contain:

| Payload byte | Meaning |
| --- | --- |
| 0..3 | Device ID, four ASCII bytes |
| 4..5 | Firmware bytes, raw |
| 6 | Sensor ID |
| 7 | Capability byte, meaning unknown |
| 8 | Charging flag |
| 9 | Battery percentage |
| 10 | Wireless mouse connected |

## Command families

| Family | Direction | Opcode | Purpose | Status |
| --- | --- | --- | --- | --- |
| `0x10` | GET | - | Device information | Confirmed |
| `0x11` | GET | - | Button/key table (disputed) | Unconfirmed |
| `0x12` | GET | - | Polling rate | Unconfirmed |
| `0x13` | GET | - | DPI table | Unconfirmed |
| `0x14` | GET | - | DPI stage colours | Unconfirmed |
| `0x15` | GET | - | Lighting state | Unconfirmed |
| `0x16` | GET | - | Sensor settings | Unconfirmed |
| `0x17` | GET | - | Power settings | Unconfirmed |
| `0x20` | GET | - | Receiver firmware or battery (disputed) | Unconfirmed |
| `0x02` | SET | `0x01` | Polling rate | Unconfirmed |
| `0x03` | SET | `0x25` | DPI table | Unconfirmed |
| `0x04` | SET | `0x12` | DPI stage colours | Unconfirmed |
| `0x05` | SET | varies | Lighting | Unconfirmed |
| `0x06` | SET | `0x05` | Sensor settings | Unconfirmed |
| `0x07` | SET | `0x04` | Power settings | Unconfirmed |
| `0x0d` | SET | `0x01` | Reset polling rate | Unconfirmed |
| `0x0e` | SET | `0x01` | Reset lighting | Unconfirmed |
| `0x0f` | SET | `0x01` | Factory reset | Unconfirmed |

## HIDAPI details

- HIDAPI always expects a report ID byte in `write`, even for unnumbered devices.
  The core writes 33 bytes: `0x00` followed by the 32-byte report.
- The hardware probe confirmed that this write path works.
- Reads return 32 bytes. The core also tolerates a leading report ID and scans
  for a valid frame.

## Open questions

- Firmware version format.
- Sensor name for ID `0x11`.
- Meaning of the capability byte `0x01`.
- Battery percentage cross-check against another source.
- DPI encoding and range.
- Supported lighting modes on this model.
- Whether the button table has 6 or 9 slots.
- Whether a button-table read-back exists.
- What `0x20` returns on this firmware.

## Sources

- USB descriptor captured from the connected receiver on 2026-12-07.
- Hardware `0x10` probe captured on 2026-12-07.
- Public notes: [`Rockeyxx/aj179-linux`](https://github.com/Rockeyxx/aj179-linux)
  (MIT) and [`Geovane2dd/Ajazzy`](https://github.com/Geovane2dd/Ajazzy)
  (GPL-3.0), used only as hypotheses. See
  [`REVERSE_ENGINEERING.md`](REVERSE_ENGINEERING.md).
