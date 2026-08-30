# TFT controller emulator

SDL3 simulator for these TFT LCD controller profiles:

- ILI9341
- ILI9486
- ILI9488
- ST7789V, using the supplied ST7789VW datasheet variant
- ST7735S
- HX8357-D

The simulator models controller registers, display RAM, addressing, MADCTL, pixel formats, display modes, inversion, partial display, scrolling, controller reads, reset state, refresh timing, and the visible result. The SDL window is resizable and always stretches the framebuffer to the full client area. SDL presentation is paced by the controller's current simulated refresh rate, including normal, idle, and partial-mode frame-rate registers.

## Requirements

- Stable Rust with edition 2024 support
- SDL3 development files discoverable through `pkg-config`

Check the SDL installation with:

```sh
pkg-config --modversion sdl3
```

## Build and test

```sh
cargo build --release
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
```

## Run

```sh
cargo run --release -- --controller ili9341
```

Use `--help` for every controller and option. ST7735S supports its three datasheet GM geometries:

```sh
cargo run --release -- \
  --controller st7735s \
  --st7735-geometry 128x160
```

Malformed input warns and continues by default. Use `--error-policy strict` to stop on the first protocol or controller error.

Set `RUST_LOG=debug` to see the debug span for every command. `tracing` always writes to stderr. Runtime stdout is reserved for binary controller-read data.

## stdin protocol

stdin contains binary records:

```text
[kind: u8][payload length: u32 little-endian][payload bytes]
```

| Kind | Name | Payload |
|---:|---|---|
| `0x00` | Command | One or more SPI bytes transferred with D/C low |
| `0x01` | Data | SPI bytes transferred with D/C high |
| `0x02` | Reset assert | Empty |
| `0x03` | Reset release | Empty |
| `0x04` | CS assert | Empty |
| `0x05` | CS release | Empty |
| `0x06` | Read | A `u32` little-endian serial clock count |

CS starts released. Assert it before sending commands or data. A Read record returns `ceil(clock_count / 8)` raw bytes on stdout. If the final byte is partial, unused low bits are zero. Read output has no framing because stdout has no other runtime output.

The maximum record payload is 16 MiB. Split larger display writes across Data records. RAM write commands are streaming, so pixel packing may cross record boundaries.

This Python fragment displays one red RGB565 pixel on an ILI9341 and then leaves stdin open only until the process consumes the records:

```python
import struct
import sys


def record(kind: int, payload: bytes = b"") -> None:
    sys.stdout.buffer.write(bytes([kind]))
    sys.stdout.buffer.write(struct.pack("<I", len(payload)))
    sys.stdout.buffer.write(payload)


record(0x04)                    # CS low
record(0x00, b"\x11")          # SLPOUT
record(0x00, b"\x29")          # DISPON
record(0x00, b"\x3a")          # COLMOD
record(0x01, b"\x05")          # RGB565
record(0x00, b"\x2c")          # RAMWR
record(0x01, b"\xf8\x00")      # red
record(0x05)                    # CS high
```

Pipe it to the emulator:

```sh
python3 draw.py | cargo run --release -- --controller ili9341
```

EOF closes the window. Escape and the window close button stop the worker. On Unix, stdin polling makes this interruptible even while no input is arriving.

## Transport seam

`ProtocolReader<R>` accepts any `std::io::Read`, and `Controller::apply` consumes transport-independent `BusOp` values. stdin is the first adapter. A future TCP adapter can decode the same records without changing controller code or SDL ownership. SDL remains on the main thread; a classic `std::thread` owns input, controller state, and stdout.

## Explicit stubs and deterministic choices

The supplied controllers support more hardware than this process can observe. The command remains recognized and its register bytes remain available for deterministic readback, but these effects are intentionally not invented:

- Parallel 6800/8080, RGB/DPI, MIPI DSI, MDDI, ST7789VW two-data-lane serial, and other non-SPI bus modes do not switch the emulator transport.
- Three-wire 9-bit SPI is represented semantically by Command and Data records. The emulator does not accept packed electrical 9-bit words.
- Gate and source drive, charge pumps, booster factors, voltage rails, VCOM, and physical panel scan timing have no electrical model. Frame-rate commands pace SDL presentation when the datasheet supplies a nominal clock and formula; otherwise the profile retains the setting and uses its documented nominal refresh rate.
- Analog gamma curves and panel chemistry do not alter ideal RGB pixels. Digital inversion and idle-mode quantization do.
- CABC, LED pin polarity, PWM divider, and backlight circuitry retain state but do not control a simulated external backlight.
- OTP/NVM writes do not burn fuses, wear out after a write count, or persist between runs. Unlock rules that affect command acceptance, such as HX8357-D extension access, are modeled where the datasheet defines them.
- Glass-break, panel-attachment, booster, rail, and similar physical diagnostics use deterministic values because there is no panel circuit to test.
- Datasheet delays after reset and Sleep Out are not wall-clock enforced. Commands execute in input order.
- Power-on GRAM is deterministic black. Hardware and software resets preserve it, matching the documented reset behavior rather than random power-on contents.
- Undefined address windows and out-of-range mapped pixels do not write GRAM. Warn mode keeps unknown command parameters as deterministic raw register state; strict mode rejects the command.
- RAM reads currently return the modeled framebuffer data without emulating a physical read latch, per-command dummy cycles, or an advancing incremental read cursor.

These limits are deliberate. Voltage and gate behavior depends on the attached panel and board circuit, so a guessed visual effect would be less accurate than a documented state-only no-op.

## License

Licensed under either of the following, at your option:

- [Apache License, Version 2.0](LICENSE-APACHE)
- [MIT License](LICENSE-MIT)
