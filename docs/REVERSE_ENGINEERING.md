# Reverse Engineering

## Method

OpenAjazz uses a hybrid method:

1. Capture the official Windows software with Wireshark and USBPcap.
2. Extract the installer's device configuration with `innoextract`, without
   running it.
3. Implement the smallest possible command path in Rust.
4. Validate every command on real hardware with write and read-back.
5. Cross-check public protocol notes as hypotheses, never as copied text.

This keeps the implementation independent while avoiding weeks of rediscovering
facts that are already public.

## Environment

- Host: Arch Linux, kernel 7.3.6.
- Rust 1.99 (MSRV 1.88).
- Device: AJAZZ AJ179 V2 Max, 2.4 GHz receiver `249a:5c2f`.
- Capture machine: physical Windows machine with the official AJAZZ Driver (X).

## Evidence log

### 2026-12-07: USB descriptor

```text
249a:5c2f XCTECH Wireless-Receiver
├── interface 0  boot mouse     /dev/hidraw1
├── interface 1  boot keyboard  /dev/hidraw2
└── interface 2  configuration /dev/hidraw4
    ├── endpoint 0x84 IN  interrupt
    ├── endpoint 0x05 OUT interrupt
    └── 32-byte reports, no report ID
```

Report descriptor of interface 2:

```text
05 01 09 00 a1 01 19 00 2a ff 00 15 00 26 ff 00
75 08 95 20 81 01 75 08 95 20 91 01 c0
```

This confirms generic desktop usage and 32-byte input/output reports. It does not
confirm any command family.

### 2026-12-07: `0x10` hardware probe

After installing the udev rule, `openjazzctl probe` captured this reply over the
2.4 GHz receiver:

```text
10 00 01 0b 4e 36 32 35 84 01 11 01 00 43 01 00
00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 c6
```

This confirms:

- 32-byte reports with no report ID.
- Reply byte 2 is `0x01`.
- Reply byte 3 is the payload length (`0x0b` = 11).
- The checksum covers bytes 4 through 30 (`0xc6`).
- Device ID `N625`, firmware bytes `84 01`, sensor ID `0x11`, capability byte
  `0x01`, not charging, battery 67%, wireless mouse connected.
- HIDAPI accepts a 33-byte write with a leading `0x00` report ID.

A second probe while the mouse was idle returned the same payload except byte 10
was `0x00` and the checksum was `0xc5`. The receiver still answers the cached
information, and byte 10 is a live connection flag.

While the mouse was asleep, other GET requests returned status frames such as
`12 02 ff 00 ... 00`: byte 1 `0x02`, byte 2 `0xff`, payload length 0. The receiver
does not relay data until the mouse wakes.

## Capture plan

Capture one action at a time, with 3-5 second gaps:

1. Connect and read device information and battery.
2. Change each DPI stage to a distinctive value.
3. Switch the active DPI stage.
4. Change each DPI indicator colour.
5. Change the polling rate through every supported value.
6. Lighting: off, steady colour, breathing.
7. Sensor: lift-off, angle snap, ripple control, motion sync.
8. Power: sleep, wake on movement, idle light-off, debounce.
9. Repeat the essential captures over the USB cable.

Save one `.pcapng` per action. Keep captures out of git. Extract only the
relevant frames into test fixtures.

## Installer extraction

The official installer is Inno Setup. Extract it on Linux without running it:

```bash
innoextract -e "AJAZZ Driver (X)-x.x.x.x.exe" -d captures/driver
find captures/driver -iname 'config.xml' -o -iname 'mouse_*.xml'
```

The `config.xml` and device XML files are proprietary. Do not commit them.
Record only the facts needed for detection and capabilities.

## Known discrepancies to resolve

Resolved on 2026-12-07:

- Battery location: `0x10` payload byte 9.
- Reply bytes 2 and 3: `0x01` and payload length.

Still open:

- Whether `0x20` returns receiver firmware or battery.
- Button table size (6 versus 9 slots).
- Sensor name for ID `0x11` and its DPI encoding.
- Meaning of the capability byte `0x01`.
- Supported lighting modes.
- Whether the button table is readable.

## Prior art and license boundary

Public work used as a cross-check:

- [`Rockeyxx/aj179-linux`](https://github.com/Rockeyxx/aj179-linux), MIT, with a
  detailed protocol document.
- [`Geovane2dd/Ajazzy`](https://github.com/Geovane2dd/Ajazzy), GPL-3.0, tested
  on the AJ179 V2 MAX.

OpenAjazz is an independent implementation. No GPL code or documentation text is
copied. Protocol facts are re-derived from captures and hardware read-back. The
MIT project can therefore remain MIT.

## Contributing captures

- Remove unrelated USB traffic and personal data before sharing.
- Prefer small captures with one action each.
- Include the official driver version and the mouse firmware version.
- Say whether the capture is over the cable or the receiver.
