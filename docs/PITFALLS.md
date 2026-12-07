# Pitfalls

Curated lessons from the device and the protocol. Add an entry when a bug or a
surprise costs time.

## Interface discovery

The configuration interface uses generic desktop usage page `0x01` and usage
`0x00`. Do not reuse the vendor-specific usage-page heuristic from the HuskyNext
keyboard project. Match the known VID/PID and interface number 2.

## hidraw numbers are not stable

The receiver exposes three HID interfaces and the kernel assigns
`/dev/hidrawN` dynamically. Never hardcode a path. Enumerate with `hidapi` and
match on VID, PID and interface number.

## Permissions

The configuration node is `root:root 0600` by default. Install
`packaging/70-openjazz.rules` and reconnect the device. `TAG+="uaccess"` grants
access to the active local session without opening the device to every user.

The rule must load before `73-seat-late.rules`. That file runs the `uaccess`
builtin, which reads the tag and applies the ACL. A rule named `99-...` adds the
tag after the builtin has already run, so the device keeps its `0600` mode even
though `udevadm info` shows `TAGS=:uaccess:`.

`hidapi` may report an open failure as `HidApiError` with a message instead of an
`IoError`. The core maps both forms to a friendly permission error. `openjazzctl
list` works without permissions; `openjazzctl probe` needs the udev rule.

## HIDAPI report ID

The interface has no report ID and the report is 32 bytes. HIDAPI always expects
a report ID byte in `write`, even for unnumbered devices. The core writes 33
bytes: a leading `0x00` followed by the 32-byte report. Reads are normalised by
scanning for a valid 32-byte frame, so a leading report ID is tolerated.

Confirmed on hardware on 2026-12-07: the 33-byte write works and the read
returns 32 bytes.

## Mouse sleep

Over the 2.4 GHz receiver, only the identity query may be answered while the
mouse is asleep. Empty or status `0x02` replies mean "move the mouse". Retry
after a short delay instead of showing zero values as real settings.

The `0x10` reply is cached by the receiver. It still contains the device ID and
battery while the mouse is idle, but payload byte 10 switches to `0x00`. Treat
that byte as a live connection flag; do not use the presence of a `0x10` reply
as proof that the mouse is awake.

An asleep mouse produces a status frame such as `12 02 ff 00 ... 00`: status
`0x02`, byte 2 `0xff`, payload length zero. Do not parse its payload as data.

## Unsolicited status frames

The receiver can push frames that start with `0xc0`. They are not replies to the
current command. Match replies by the command byte and status, and ignore or
surface unsolicited frames separately.

## Public protocol notes disagree

The public notes differ on:

- battery source (`0x20` versus the `0x10` reply);
- button-table size (6 versus 9 slots);
- sensor ID and DPI encoding;
- reply byte semantics.

The hardware probe resolved the reply semantics and the battery location for
this firmware: `0x10` payload byte 9 is the battery percentage, and reply byte 3
is the payload length. The sensor ID is `0x11`, not the `0x95` from the public
notes, and the capability byte is `0x01`, which does not match the public
polling-rate mapping. Treat the remaining claims as hypotheses.

Treat all public notes as hypotheses. Captures and read-back win. Record the
resolution in `docs/PROTOCOL.md`.

## Stale reads after a write

Some settings do not read back immediately. A short delay and a retry are safer
than displaying the previous value as if the write failed.

## Prefer the cable

When both the cable and the receiver are connected, prefer the wired link for
writes. Some settings are less reliable over the receiver.

## DPI values are raw until confirmed

The `0x13` reply stores raw 16-bit values. Public notes say DPI = raw * 100 on a
different sensor. Sensor ID `0x11` may use another scale. Print the raw values
and compare them with the official software before applying any conversion.

## Do not guess the DPI maximum

Read the device information and sensor ID first. The AJ179 V2 Max is advertised
as a 12,000 DPI class device, but the encoding and the accepted range must be
confirmed on hardware.

## Retrying GETs

GET queries retry empty replies and status `0x02` up to three times with a short
backoff. This is safe because a GET has no side effects. Do not blindly retry a
SET command: the device may have applied it even when the reply was lost.

## Raw reports

`openjazzctl raw` validates the report length and checksum, but it does not
validate the command semantics. It requires `--confirm` for a reason. Never use
it to guess at firmware update commands.

## Firmware updates

Firmware update commands are out of scope. Do not reverse engineer or expose
them.
