# NMEA 2000 Simulator — Actisense NGX-1

> 🇬🇧 This document is in English — [Version française](README.md)

An **NMEA 2000** network simulator written in **Rust**, with a native GUI (egui).
It lets you configure the PGNs to send on the bus and transmit them through an
**Actisense NGX-1** gateway (also compatible with the NGT-1), or in a local
loopback mode to test without hardware.

![NMEA 2000 simulator screenshot](assets/screenshot.png)

## Features

- Native GUI (egui) to configure PGNs.
- **31 predefined PGNs** with typed fields: instruments (position, heading,
  speed, depth, wind, temperature, pressure, engine, tank, battery, time),
  **navigation** (route, XTE, distance, DOP), **AIS** (Class A/B position and
  static data) and **product information**.
- **Fast-packet**: PGNs larger than 8 bytes (AIS, product info, navigation) are
  automatically split using the ISO transport protocol (BAM, PGN 60416/60160).
- "Custom" PGN: 8 raw bytes + an arbitrary PGN number.
- **Temperatures in °C**: Kelvin fields are displayed/edited in degrees Celsius
  with automatic conversion.
- **Configurable variations**: each numeric field can vary over time
  (oscillation, noise, ramp, random walk) for a realistic simulation.
- Periodic transmission (per-PGN interval) or on demand.
- Per-PGN settings: source, priority, destination, interval, field values.
- TX/RX frame log with 29-bit CAN ID and field decoding.
- Save / reload configuration (`simu_n2k_config.json`).
- Encoding compliant with the NMEA 2000 standard (little-endian, reserved bits
  set to 1), verified by unit tests (`cargo test`).

## Build and run

Prerequisites: Rust 1.85+ (edition 2024) and, on Windows, a C/MSVC toolchain
(Visual Studio Build Tools).

```powershell
git clone https://github.com/Soleiado/simu_n2k.git
cd simu_n2k
cargo run --release
```

> The first build downloads and compiles the dependencies (eframe/egui):
> allow a few minutes.

## Using the Actisense NGX-1

1. Plug in the NGX-1 (USB-C) and install its driver: it appears as an FTDI
   virtual COM port (e.g. `COM3`).
2. In the app, at the top: **Actisense NGX-1 (serial)** mode, select the port,
   baud rate **115200** (or **230400** if needed), then **Connect**.
3. Add / enable PGNs and tick **periodic transmission** (or use "Send now").

The app speaks the **Actisense "NGT" binary protocol** (used by the NGX-1 in
*Transfer mode*):

```
<DLE><STX> <cmd> <len> <data…> <checksum> <DLE><ETX>
```

- `<checksum>` = two's complement of the sum `cmd + len + data` (verification:
  the total sum ≡ 0 mod 256).
- Any `0x10` (DLE) byte in the body is doubled (DLE stuffing).
- Transmission: command `0x94` (N2K_MSG_SEND), payload
  `[prio][PGN 3o][dest][len][data…]`.
- Reception: command `0x93` (N2K_MSG_RECEIVED), payload
  `[prio][PGN 3o][dest][src][time 4o][len][data…]`, decoded and displayed.

### Hardware notes

- The NGX-1 **reverts to "Convert" mode on every power-up**. On connect, the app
  automatically sends `SetOperatingMode` to switch it to
  **"Transfer Receive All"**, so it receives/sends every PGN.
- The source address of transmitted messages is the gateway's own address (the
  NGX-1/NGT-1 enforces its own source; you cannot spoof one). The "Source" field
  in the UI is used for the CAN ID preview.
- If no frame is received, check bus termination and that the NGX-1 is powered
  from the network.

## Local loopback mode (test)

Select this mode to test the UI and encoding **without hardware**: every emitted
PGN is immediately echoed back as "received", so you can check the decoding and
the frame preview.

## Configuring PGNs

- **Add**: pick a PGN from the list (or "Custom"), then click "Add".
- Each PGN exposes its fields (numbers, choice lists, raw bytes) and its
  transmission settings.
- The **frame preview** shows the CAN ID and the data bytes in real time.
- **Save / Reload** writes/reads `simu_n2k_config.json` in the current folder.

### Variations (evolving values)

Each numeric field has a "Var" selector:

| Mode | Effect | Parameters |
|------|--------|------------|
| — | fixed value | — |
| Oscillation | sine wave around the value | amplitude, period (s) |
| Noise | random jump around the value | amplitude, period (time step) |
| Ramp | sawtooth (counters, distances) | amplitude, period (ramp duration) |
| Walk | bounded random walk | amplitude (step/bounds), period (interval) |

The **base value** stays editable; the variation is added on top. Variations
restart from zero on each connection and each time periodic transmission is
enabled. Examples:

- Heading: Oscillation, amplitude 0.03 rad, period 30 s (slow yaw).
- SOG: Noise, amplitude 0.5 m/s, period 1 s.
- Distance Log: Ramp, amplitude 100 m, period 60 s.
- Tank level: Walk, amplitude 1 %, period 5 s (slow drift).

## Supported PGNs

| PGN | Name | Size |
|-----|------|------|
| 60928 | ISO Address Claim (64-bit NAME) | 8 B |
| 126992 | System Time | 8 B |
| 126996 | Product Information | fast-packet |
| 127250 | Vessel Heading | 8 B |
| 127251 | Rate of Turn | 8 B |
| 127257 | Attitude | 8 B |
| 127258 | Magnetic Variation | 8 B |
| 127488 | Engine Parameters, Rapid Update | 8 B |
| 127489 | Engine Parameters, Dynamic | fast-packet |
| 127505 | Fluid Level | 8 B |
| 127508 | Battery Status | 8 B |
| 128259 | Speed, Water Referenced | 8 B |
| 128267 | Water Depth | 8 B |
| 128275 | Distance Log | fast-packet |
| 129025 | Position, Rapid Update | 8 B |
| 129026 | COG & SOG, Rapid Update | 8 B |
| 129033 | Time & Date | 8 B |
| 129038 | AIS Class A Position Report | fast-packet |
| 129039 | AIS Class B Position Report | fast-packet |
| 129040 | AIS Class B Extended Position Report | fast-packet |
| 129283 | Cross Track Error | 8 B |
| 129284 | Navigation Data | fast-packet |
| 129291 | Set & Drift, Rapid Update | 8 B |
| 129539 | GNSS DOPs | 8 B |
| 129794 | AIS Class A Static & Voyage Data | fast-packet |
| 129809 | AIS Class B Static Data Part A | fast-packet |
| 129810 | AIS Class B Static Data Part B | fast-packet |
| 130306 | Wind Data | 8 B |
| 130312 | Temperature | 8 B |
| 130313 | Humidity | 8 B |
| 130314 | Actual Pressure | 8 B |

Field structures (lengths, resolutions, enumeration tables) are aligned with the
open-source reference database **canboat**.

## Current limitations

- The "Custom" PGN is limited to a **single frame** (8 bytes).
- Fast-packet is **broadcast (BAM) only**, up to 223 bytes (no addressed
  RTS/CTS).
- No automatic address claiming or advanced instance handling; the source
  address is set manually per PGN (and enforced by the gateway for real
  transmission).

## Tests

```powershell
cargo test
```

Verifies little-endian encoding (position, heading), Actisense binary framing
(two's complement checksum, length byte, DLE stuffing), fast-packet framing and
the encode/decode round-trip.

### Regenerating the screenshot

```powershell
$env:SIMU_N2K_SCREENSHOT = "assets/screenshot.png"
cargo run --release
```

The app captures its window after ~1.2 s, writes the PNG and exits.

## License

Distributed under the [MIT License](LICENSE).
