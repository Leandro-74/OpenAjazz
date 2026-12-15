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
- Read-only codecs are implemented for polling rate, DPI table, DPI colours and
  power settings. They are not hardware-confirmed yet.
- Experimental SET frame builders mirror those reply layouts in
  `openjazz-protocol`. No CLI or core command sends them yet; they exist so a
  hardware capture can be compared byte for byte.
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

## Settings reply codecs (hypothesis)

Read-only codecs are implemented for the most stable layouts. They are not
confirmed on hardware yet. `openjazzctl info` always prints the raw payload and
adds the parsed values with an `experimental` label.

### `0x12` polling rate

`payload[0]` is the interval in milliseconds:

| Value | Rate |
| --- | --- |
| `0x08` | 125 Hz |
| `0x04` | 250 Hz |
| `0x02` | 500 Hz |
| `0x01` | 1000 Hz |

### `0x13` DPI table

`payload[0]` packs the active stage and the stage count:

```text
(active_stage << 4) | stage_count
```

`active_stage` is zero-based. `stage_count` is expected to be 1 through 6.
`payload[1..25]` stores six stages of four bytes:

```text
X_lo X_hi Y_lo Y_hi
```

The values are little-endian raw units. The DPI scaling is not confirmed for
sensor ID `0x11`. The CLI prints the raw values and does not claim a DPI number.

### `0x14` DPI stage colours

`payload[0..18]` stores six RGB triples in stage order:

```text
R G B | R G B | R G B | R G B | R G B | R G B
```

### `0x17` power settings

`payload[0..4]` is expected to contain:

| Byte | Meaning |
| --- | --- |
| 0 | Sleep timer in 10-second units |
| 1 | Wake on movement |
| 2 | Turn the light off when idle |
| 3 | Button debounce in milliseconds |

The lighting (`0x15`) and sensor (`0x16`) replies are still raw because the
public notes disagree about their layouts.

### Settings write frames (hypothesis)

SET builders mirror the reply payloads above, using the SET families and
opcodes from the command-families table:

| Setting | SET family | Opcode | Payload |
| --- | --- | --- | --- |
| Polling rate | `0x02` | `0x01` | interval byte as in `0x12` |
| DPI table | `0x03` | `0x25` | flags byte plus six raw stages as in `0x13` |
| DPI colours | `0x04` | `0x12` | six RGB triples as in `0x14` |
| Power | `0x07` | `0x04` | four bytes as in `0x17` |

These builders are unit-tested against synthetic fixtures only. They are not
hardware-confirmed, and no command path sends them. Lighting (`0x05`, opcode
varies) and sensor (`0x06`) have no builder until their layouts are captured.
Reset and factory-reset families are also omitted for now; a factory reset
must require explicit confirmation in the command layer when it is added.

## HIDAPI details

- HIDAPI always expects a report ID byte in `write`, even for unnumbered devices.
  The core writes 33 bytes: `0x00` followed by the 32-byte report.
- The hardware probe confirmed that this write path works.
- Reads return 32 bytes. The core also tolerates a leading report ID and scans
  for a valid frame.
- GET queries retry empty replies and status `0x02` up to three times with a
  150 ms backoff. The last status frame is returned when every attempt fails.

## Research commands

`openjazzctl watch` only reads reports. `openjazzctl raw` validates the 32-byte
length and the checksum and requires `--confirm`. On 2026-12-07, `watch` captured
the `0x10` reply produced by a `raw` GET request, confirming both paths on
hardware.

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
