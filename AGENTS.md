# AGENTS.md

## Project

This repository implements an SDL3 TFT controller emulator in Rust. It accepts framed SPI-like bus operations on stdin, writes raw controller-read bytes to stdout, and renders the active framebuffer in a resizable window.

Supported profiles live in `src/controller/`:

- ILI9341
- ILI9486
- ILI9488
- ST7789V/ST7789VW
- ST7735S
- HX8357-D

## Architecture

- `src/protocol.rs` decodes transport records into `BusOp` values.
- `src/controller/mod.rs` owns command dispatch, bus state, resets, register retention, and snapshots.
- `src/controller/common.rs` contains shared MIPI DCS behavior.
- Each controller profile contains only controller-specific descriptors, reset values, reads, and timing formulas.
- `src/model.rs` owns GRAM, addressing, MADCTL mapping, pixel decoding, and frame data.
- `src/app.rs` owns the stdin worker and SDL main-thread loop.

Keep transport, controller behavior, and presentation separate. Add a second transport as an adapter over `BusOp`; do not route it through SDL or controller profiles.

## Invariants

- stdout contains only raw bytes produced by Read records.
- Diagnostics and tracing go to stderr.
- SDL stays on the main thread. The protocol worker uses `std::thread`.
- The frame slot keeps only the latest snapshot.
- Presentation pacing follows the active simulated controller refresh rate.
- Shared DCS behavior belongs in `common.rs`; profile differences stay in the profile file.
- Every command handler is a distinct function instrumented with `#[tracing::instrument(level = "debug", skip(...))]`.
- Circuit-dependent analog, voltage, gate, gamma, OTP, and panel effects remain deterministic state-only models unless a digital effect is documented and testable.
- Preserve GRAM and documented interface-register retention across resets.
- Bound all work derived from untrusted protocol values before allocation or iteration.

## Changes

Read the relevant datasheet behavior and nearby profile tests before changing a command. Prefer an existing shared handler when semantics match exactly. Keep profile descriptor tables explicit rather than hiding them behind cross-module code generation.

When presentation behavior changes, update the frame invalidation key in `src/controller/mod.rs` alongside `ControllerState::snapshot`.

## Validation

Run the smallest focused test while developing. Before finishing, run:

```sh
cargo fmt --all -- --check
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
```

Tests should name one observable controller or protocol behavior. Avoid broad tests that duplicate descriptor tables without checking semantics.
