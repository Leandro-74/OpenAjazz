# AJAZZ AJ179 V2 Max Protocol

Status: **partially confirmed**. The framing, checksum, GET requests and the
`0x10` device-information reply were confirmed on hardware on 2026-12-07.
On 2026-12-16, over the USB cable, the settings replies and the SET requests
for polling rate, DPI table, DPI colours, power and the sensor payload were
captured and validated by write/read-back (original values restored after
each test). On 2026-12-27, over the cable on Arch Linux, the remaining
cable checks followed: all four polling rates, DPI active-stage switching,
every named power field, and the sensor/power unknown bytes (below).
Later on 2026-12-27, over the 2.4 GHz receiver, every typed write path was
validated by write/read-back and restored, and the `0x20`/firmware link
behavior was resolved (below). Lighting (`0x15`) still returns an invalid
checksum, and DPI scaling and the sensor flag labels remain hypotheses.

## Implementation status

- `Frame` builder/parser and checksum validation are implemented.
- The `0x10` device-information reply parser is implemented and tested against a
  hardware fixture.
- `openjazzctl list` identifies interface 2 at `/dev/hidraw4`.
- `openjazzctl probe` reads the device information over the 2.4 GHz receiver.
- Codecs are implemented for polling rate, DPI table, DPI colours, sensor
  (raw payload), power settings, the button table (raw entries) and the
  `0x20` firmware bytes. Their reply layouts were captured over the USB
  cable on 2026-12-16.
- SET frame builders for polling rate, DPI table, DPI colours, power and the
  sensor payload mirror those reply layouts. Each was validated on hardware
  on 2026-12-16 by write/read-back, then restored to the captured baseline
  (DPI active-stage switching joined them on 2026-12-27).
  The core verifies the device ID (`N625`) before writing, sends each SET
  exactly once, and reads the setting back instead of retrying blindly.
- Lighting has no codec or builder yet: the `0x15` reply captured on
  2026-12-16 declared a one-byte payload and carried an invalid checksum
  (see PITFALLS.md).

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
| Connected/awake | yes while awake | Confirmed live flag |

A second probe about a minute later, while the mouse was idle, returned the same
bytes except payload byte 10 was `0x00` and the checksum was `0xc5`. The receiver
still answers the cached `0x10` information. This confirms that payload byte 10
is a live connected/awake flag, not a constant.

The USB device descriptor reports `bcdDevice 1.84`. The firmware bytes may be a
little-endian BCD version (`0x0184` = 1.84), but the CLI prints them raw.

## Hardware evidence: settings over the USB cable (2026-12-16)

Captured on 2026-12-16 over the USB cable (`248a:5d2e`, interface 2) with
`openjazzctl info --timeout 2000`, plus a separate `buttons` read for `0x11`
(`info` does not query the button table). The mouse answered every query in
milliseconds. Baseline values read before any write:

| Family | Payload | Notes |
| --- | --- | --- |
| `0x10` | `4e 36 32 35 21 03 11 01 01 64 01` | `N625`, firmware bytes `21 03`, sensor `0x11`, capability `0x01`, charging, battery 100%, connected `01` |
| `0x12` | `04` | interval 4 ms (250 Hz) |
| `0x13` | `03` + 6 × u16 X/Y | active stage 1 of 3; raw values 24, 44, 76, 82, 81, 86 (X = Y) |
| `0x14` | 6 × RGB | `#e616e6 #e01d00 #ffff00 #f7f7ff #ffff00 #ff00ff` |
| `0x15` | — | invalid checksum, see below |
| `0x16` | `02 00 00 01 00` | 5-byte payload; bytes 1 and 2 writable independently |
| `0x17` | `1e 01 00 08 00` | 5-byte reply; four named fields plus a trailing zero byte |
| `0x11` | 6 × 3 bytes | `100100 100200 100400 700106 700119 400100` |
| `0x20` | `21 03` | identical to the `0x10` firmware bytes over the cable |

Two link-dependent observations:

- The `0x10` firmware bytes over the cable (`21 03`) differ from the ones
  captured through the receiver on 2026-12-07 (`84 01`, matching the
  receiver's `bcdDevice` 1.84). Over the cable, payload byte 10 (`01`)
  reads as a generic connected/awake flag, not specifically wireless.
- `0x15` consistently returned `15 00 01 01` followed by zeros and a final
  `01` byte: a declared one-byte payload of `0x00` whose checksum byte
  (`0x01`) does not equal the payload sum (0). Every other family returned
  a valid checksum. This is recorded as a framing anomaly, not parsed.

Validated by write/read-back on the same session (each value restored to
the baseline above and re-read afterwards):

- Polling rate `0x02`/`0x01`: 250 Hz → 1000 Hz → 250 Hz.
- DPI table `0x03`/`0x25`: stage 1 raw 24 → 25 → 24, other stages unchanged.
  Byte 3 of the SET request is `0x25` even though the reply declares a
  25-byte payload (`0x19`); the two directions carry byte 3 differently.
- DPI colours `0x04`/`0x12`: stage 1 `#e616e6` → `#000000` → `#e616e6`.
- Power `0x07`/`0x04`: debounce 8 → 9 → 8 ms. The SET carries four payload
  bytes; the reply's trailing zero byte stayed zero.
- Sensor `0x06`/byte3 `0x05`: lift-off 2 → 1 → 2, and payload bytes 1 and 2
  toggled to `01` and back independently. Byte 3 (`01`) and byte 4 (`00`)
  were preserved untouched, so their writability and meaning are still open.

### Additional cable validation (2026-12-27, Arch Linux)

Same device and baseline values as the 2026-12-16 session; the full `info`
output after this session matched the pre-session baseline byte for byte:

- Polling rate: 125 Hz and 500 Hz exercised (125 → 500 → 250 restored), so
  all four rates are now hardware-confirmed.
- DPI active-stage switching: a raw SET with flags `0x13` (stage 2 of 3)
  preserved every stage and the count and read back as active stage 2;
  flags `0x03` restored stage 1. `openjazzctl dpi-active` sends that same
  verified frame through the typed path (fixture in the protocol tests).
- Power: sleep timer 30 → 31 → 30, wake-on-move and light-off-on-idle
  toggled and restored, each verified by the typed path, so every named
  `0x17` field is now exercised. A raw SET with trailing byte 4 = `01`
  read back `00`: the device ignores that byte.
- Sensor bytes 3–4: raw SETs toggling byte 3 (`01` → `00`) and byte 4
  (`00` → `01`) each read back unchanged (`01`, `00`). The device does not
  store them through the `0x06` SET; their meaning is still open.
- Lighting: GET `0x15` variants with byte 3 = `01`/`02` (captured with
  `watch`) produced no well-formed reply. The anomaly is unchanged and no
  lighting SET was guessed.

### Receiver validation (2026-12-27, Arch Linux)

Same device, receiver `249a:5c2f` interface 2 (`/dev/hidraw5`), mouse awake
(payload byte 10 = `01`). Every settings payload matched the cable baseline;
`0x15` returned the identical invalid frame as over the cable.

- Firmware bytes are link-dependent in `0x10` only: through the receiver the
  `0x10` firmware field is `84 01` (charging `no`), matching the receiver
  `bcdDevice` 1.84, while the cable gave `21 03` (charging `yes`) earlier
  the same day. `0x20` through the receiver returned `21 03`, the same as
  over the cable, so `0x20` is the link-independent firmware-bytes reply
  (its version format is still unconfirmed and kept raw).
- Typed write/read-back/restore passed through the receiver for every SET
  path: polling rate 500 → 250 Hz, DPI stage 1 raw 24 → 25 → 24, DPI
  active stage 2 → 1, DPI colour stage 1 to black and back, power debounce
  9 → 8 ms, and sensor lift-off 1 → 2.
- `watch` captured the reply to a raw `0x10` GET through the receiver.
- No sleep frames were observed while the mouse was awake (sleep behavior
  remains as documented from 2026-12-07). The final `info`/`buttons`
  outputs matched the receiver baseline byte for byte.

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
| 10 | Connected/awake flag (wireless mouse connected over the receiver) |

## Command families

| Family | Direction | Opcode | Purpose | Status |
| --- | --- | --- | --- | --- |
| `0x10` | GET | - | Device information | Confirmed (cable + receiver) |
| `0x11` | GET | - | Button/key table, 6 × 3 bytes | Layout captured; semantics open |
| `0x12` | GET | - | Polling rate | Confirmed (cable) |
| `0x13` | GET | - | DPI table | Layout confirmed (cable); DPI scaling open |
| `0x14` | GET | - | DPI stage colours | Confirmed (cable) |
| `0x15` | GET | - | Lighting state | Reply captured with invalid checksum |
| `0x16` | GET | - | Sensor settings | Layout captured (cable); flag labels open |
| `0x17` | GET | - | Power settings | Confirmed (cable) |
| `0x20` | GET | - | Firmware bytes | Confirmed over cable and receiver (`21 03` on both; the `0x10` firmware field is link-dependent) |
| `0x02` | SET | `0x01` | Polling rate | Confirmed by read-back (cable) |
| `0x03` | SET | `0x25` | DPI table | Confirmed by read-back (cable) |
| `0x04` | SET | `0x12` | DPI stage colours | Confirmed by read-back (cable) |
| `0x05` | SET | varies | Lighting | Unconfirmed; not implemented |
| `0x06` | SET | `0x05` (byte 3) | Sensor settings | Confirmed by read-back (cable) |
| `0x07` | SET | `0x04` | Power settings | Confirmed by read-back (cable) |
| `0x0d` | SET | `0x01` | Reset polling rate | Unconfirmed |
| `0x0e` | SET | `0x01` | Reset lighting | Unconfirmed |
| `0x0f` | SET | `0x01` | Factory reset | Unconfirmed |

## Settings reply codecs

The layouts for `0x12`, `0x13`, `0x14` and `0x17` were captured over the USB
cable on 2026-12-16 and parse with the codecs below. `openjazzctl info` always
prints the raw payload before the parsed values. DPI scaling, the sensor
flag labels and the lighting layout remain hypotheses; see the notes under
each codec.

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
sensor ID `0x11`: public notes for a sibling model with this sensor encode
`dpi / 50` up to 10000 DPI (raw 24 would be 1200 DPI), but that has not been
cross-checked against the official software on this device. The CLI prints
the raw values and does not claim a DPI number.

### `0x14` DPI stage colours

`payload[0..18]` stores six RGB triples in stage order:

```text
R G B | R G B | R G B | R G B | R G B | R G B
```

### `0x17` power settings

The captured reply declared a 5-byte payload. The first four bytes are:

| Byte | Meaning |
| --- | --- |
| 0 | Sleep timer in 10-second units |
| 1 | Wake on movement |
| 2 | Turn the light off when idle |
| 3 | Button debounce in milliseconds |
| 4 | Trailing byte, `0x00` in captures; a raw SET of `0x01` read back `0x00` on 2026-12-27, so it is ignored/reserved; not sent by the typed SET |

### Sensor settings (`0x16`, hypothesis labels)

The captured reply is five bytes: `02 00 00 01 00`. Payload byte 0 is treated
as the lift-off level (public notes for a sibling model say 1 = low,
2 = high), byte 1 as motion sync and byte 2 as angle snap. Those labels come
from public notes, not from a cross-check against the official software on
this model, so the CLI prints them as hypothesis-labelled. Bytes 3 (`0x01`)
and 4 (`0x00`) are preserved untouched by every write; raw toggles of either
byte on 2026-12-27 read back unchanged, so the device does not store them
through the `0x06` SET.

### Lighting (`0x15`, open)

Public notes for a sibling model describe a two-byte reply (mode, plus a
packed brightness/speed byte). On this device the captured reply declared
only one payload byte (`0x00`) and ended in `0x01` instead of the computed
checksum `0x00`, on every attempt over the cable. Until a capture explains
that frame, the `0x15` reply is treated as invalid and no lighting codec or
write path exists. See PITFALLS.md.

### Settings write frames

SET builders mirror the reply payloads, using the SET families and byte 3
values from the command-families table:

| Setting | SET family | Byte 3 | Payload |
| --- | --- | --- | --- |
| Polling rate | `0x02` | `0x01` | interval byte as in `0x12` |
| DPI table | `0x03` | `0x25` | flags byte plus six raw stages as in `0x13` |
| DPI colours | `0x04` | `0x12` | six RGB triples as in `0x14` |
| Sensor | `0x06` | `0x05` | the five `0x16` payload bytes, mirrored |
| Power | `0x07` | `0x04` | four bytes as in `0x17` (the reply's 5th byte is not sent) |

Each builder was validated on hardware on 2026-12-16 by writing one changed
field, reading it back through the matching GET, and restoring the captured
baseline (see the evidence table above). The core checks the device ID
before writing, sends the SET once with no blind retry, and reports a
read-back mismatch instead of trying again. Lighting (`0x05`) has no builder
until the `0x15` anomaly is understood. Reset and factory-reset families are
also omitted for now; a factory reset must require explicit confirmation in
the command layer when it is added.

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

- Firmware version format (`0x20` returns `21 03` on both links; the `0x10`
  firmware field is link-dependent — see the 2026-12-27 receiver evidence).
- Sensor name for ID `0x11`.
- Meaning of the capability byte `0x01`.
- Battery percentage cross-check against another source.
- DPI encoding and range for sensor `0x11` (raw*50 is only a hypothesis).
- The `0x15` lighting reply: why it declares one byte and fails its checksum,
  and which lighting modes this model supports.
- Meaning of sensor payload bytes 3 and 4 (not stored through the `0x06` SET;
  see the 2026-12-27 evidence), and whether bytes 1/2 really are motion sync
  and angle snap on this model (labels are from public notes).
- Semantics of the six `0x11` button entries and whether a button write path
  exists (no builder is implemented).
- Whether the receiver-validated SET requests behave the same while the
  mouse is asleep (reads are retried; writes should wait for wakefulness).

## Sources

- USB descriptor captured from the connected receiver on 2026-12-07.
- Hardware `0x10` probe captured on 2026-12-07.
- Full settings baseline and write/read-back validation over the USB cable
  on 2026-12-16 (see the evidence section above).
- Public notes: [`Rockeyxx/aj179-linux`](https://github.com/Rockeyxx/aj179-linux)
  (MIT) and [`Geovane2dd/Ajazzy`](https://github.com/Geovane2dd/Ajazzy)
  (GPL-3.0), used only as hypotheses. See
  [`REVERSE_ENGINEERING.md`](REVERSE_ENGINEERING.md).
