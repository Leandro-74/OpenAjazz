# Capture Guide

This guide explains how to capture the official AJAZZ Windows software and how
to use the captures to confirm the OpenAjazz protocol.

Use it only with software and hardware that you own. Do not capture or publish
firmware update traffic.

## What you need

- A Windows 10 or 11 machine.
- Wireshark with the USBPcap component installed.
- The official AJAZZ Driver (X) for the AJ179 V2 Max.
- The mouse and the 2.4 GHz receiver, or the USB cable.
- A Linux machine with `innoextract` for the installer configuration.
- A local `captures/` directory. It is ignored by git.

Record these details before starting:

| Item | Value |
| --- | --- |
| Official driver version | |
| Installer SHA-256 | |
| Mouse firmware (from the official app) | |
| Windows version | |
| Capture date | |

## 1. Extract the installer configuration

Copy the official installer to the Linux machine. Extract it without running
it:

```bash
mkdir -p captures/driver
innoextract -e "AJAZZ Driver (X)-x.x.x.x.exe" -d captures/driver
find captures/driver -iname 'config.xml' -o -iname 'mouse_*.xml'
```

The installer is proprietary. Keep the extracted files in `captures/` and never
commit them. Extract only the facts needed for detection and capabilities.

Record the installer SHA-256:

```bash
sha256sum "AJAZZ Driver (X)-x.x.x.x.exe"
```

## 2. Install the capture tools on Windows

1. Install Wireshark with USBPcap enabled.
2. Reboot Windows after the USBPcap driver is installed.
3. Connect the 2.4 GHz receiver directly to the machine, not through a hub.
4. Open the official AJAZZ software once and confirm that it detects the mouse.
5. Close the official software before starting the first capture.

## 3. Choose the capture interface

USBPcap exposes one interface per USB root hub. The receiver is on one of them.

1. Open Wireshark.
2. Look for the `USBPcap` interfaces.
3. Start a short capture on each interface until you see traffic from
   `249a:5c2f`.
4. Stop the capture.

Use this display filter:

```text
usb.idVendor == 0x249a && usb.idProduct == 0x5c2f
```

The configuration interface uses endpoints `0x05` (OUT) and `0x84` (IN). These
filters help:

```text
usb.endpoint_address == 0x05 || usb.endpoint_address == 0x84
usb.transfer_type == 0x03
```

The reports are 32 bytes. The Windows driver may pass a report ID byte to
HIDAPI, but the interrupt transfer should show the 32-byte report.

## 4. Capture one action at a time

Keep the mouse awake. Move it before each capture.

For every action:

1. Start a new capture.
2. Perform exactly one change in the official software.
3. Wait 3 to 5 seconds.
4. Stop the capture.
5. Save it with the name from the table below.
6. Write the action and the chosen value in `captures/NOTES.md`.

Do not change two settings in the same capture if you can avoid it.

| File | Action | Expected family |
| --- | --- | --- |
| `00-baseline.pcapng` | Open the app and let it read the device | `0x10` |
| `01-rate-125.pcapng` | Polling rate 125 Hz | `0x02` SET, `0x12` GET |
| `02-rate-250.pcapng` | Polling rate 250 Hz | `0x02` SET, `0x12` GET |
| `03-rate-500.pcapng` | Polling rate 500 Hz | `0x02` SET, `0x12` GET |
| `04-rate-1000.pcapng` | Polling rate 1000 Hz | `0x02` SET, `0x12` GET |
| `05-dpi-stage-1.pcapng` | DPI stage 1 to a distinctive value | `0x03` SET, `0x13` GET |
| `06-dpi-stage-2.pcapng` | DPI stage 2 to a distinctive value | `0x03` SET, `0x13` GET |
| `07-dpi-active.pcapng` | Switch the active DPI stage | `0x03` SET |
| `08-dpi-colour-1.pcapng` | DPI indicator colour for stage 1 | `0x04` SET, `0x14` GET |
| `09-lighting-off.pcapng` | Lighting off | `0x05` SET, `0x15` GET |
| `10-lighting-steady.pcapng` | Steady red, maximum brightness | `0x05` SET, `0x15` GET |
| `11-lighting-breathing.pcapng` | Breathing with two colours | `0x05` SET, `0x15` GET |
| `12-sensor.pcapng` | Toggle lift-off, angle snap, motion sync and any ripple control one at a time | `0x06` SET, `0x16` GET |
| `13-power.pcapng` | Change sleep, wake on movement, idle light-off, debounce one at a time | `0x07` SET, `0x17` GET |
| `14-battery.pcapng` | Let the app show the battery and plug/unplug the cable | `0x10`, `0xc0` |

For the sensor and power captures, prefer one toggled value per file, for
example `12a-lod.pcapng`, `12b-angle-snap.pcapng`, and so on.

## 5. Repeat the essential captures over the cable

If possible, connect the mouse with the USB cable and repeat:

- device information;
- one polling-rate change;
- one DPI change;
- one lighting change;
- one sensor change;
- one power change.

Cable and receiver replies may differ in timing and in the
connected/awake byte.

## 6. Verify the captures

For each file:

1. Apply the VID/PID filter.
2. Find the 32-byte reports on endpoints `0x05` and `0x84`.
3. Compare the first byte with the expected family.
4. Confirm the checksum with the payload sum.
5. Note the request and reply bytes in `captures/NOTES.md`.

The expected report layout is in [`PROTOCOL.md`](PROTOCOL.md). Treat bytes that
do not match as new evidence, not as an error in the capture.

## 7. Compare with OpenAjazz

On Linux, with the mouse awake:

```bash
openjazzctl probe
openjazzctl info --timeout 2000
```

Close the official software first. It may write settings while OpenAjazz reads
them.

The values should match the last state written by the official app. If they do
not, run `info` again while moving the mouse, then record both outputs.

## 8. Share the captures

- Keep `captures/` out of git.
- Do not publish the installer or the extracted XML files.
- Review the captures before sharing. They contain HID traffic from your device,
  but no personal files.
- Attach only the smallest capture that shows the action.
- Include the driver version, firmware, link (cable or receiver) and date.

## Troubleshooting

- **No USBPcap interface**: reinstall Wireshark with USBPcap and reboot.
- **No traffic from the receiver**: check `249a:5c2f` in Windows Device Manager,
  try another USB port, and restart the capture.
- **The app cannot find the mouse**: wake the mouse by moving it and reopen the
  app.
- **The capture only shows movement reports**: the configuration interface is
  idle until the app changes a setting. Operate one control after starting the
  capture.
- **The reply is empty**: move the mouse first. The receiver does not relay data
  while the mouse is asleep.
