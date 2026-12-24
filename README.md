# sora

**sora** is an independent speedcubing timer built with Rust and WebAssembly.

It is a separate project and does not share code, design systems, repositories, services, or infrastructure with any other project.

## Core principles

- **Rust-first:** application logic, state transitions, timing, scramble generation, statistics, persistence, and UI behavior are written in Rust.
- **WebAssembly:** Rust is compiled to WASM and runs in the browser.
- **No hand-written JavaScript or TypeScript:** the small JavaScript loader/glue emitted by the Rust/WASM toolchain is generated build output, not application logic.
- **Accurate timing:** elapsed time is always derived from the browser's monotonic `performance.now()` clock, never accumulated from display frame intervals.
- **Local-first:** solves and preferences are stored in the browser. No account or backend is required for the initial release.

## Stack

| Area | Technology |
|---|---|
| Language | Rust |
| Browser runtime | WebAssembly |
| UI | Leptos CSR |
| Scrambles | `tnoodle-rs` (TNoodle Rust port) |
| Browser APIs | `web-sys` from Rust |
| Local persistence | LocalStorage |
| Build | Cargo + Trunk |
| Tests | Cargo unit tests |

## Development

Install the stable Rust toolchain, the `wasm32-unknown-unknown` target, and Trunk.

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked trunk
trunk serve
```

Then open the local URL printed by Trunk.

## Checks

```sh
cargo fmt --all -- --check
cargo test --all-targets
trunk build --release
```

`cargo test --all-targets` includes a Java TNoodle differential suite for all 17 WCA registry puzzles, using recorded seeded-scramble and SVG fixtures.

## Current scope

- 2×2 through 7×7 and selected WCA puzzles
- TNoodle-based WCA-style random-state scrambles
- Space-key timer with press-to-arm / release-to-start behavior and multi-phase split capture by Enter or touch control
- Optional inspection mode
- +2 and DNF penalties
- Event- and session-separated solve history
- Session management with create, rename, switch, delete, and versioned backup restore
- Named saved-scramble library with validation, apply, delete, and backup support
- TNoodle-validated custom scramble input
- In-memory scramble history, per-event PB indicators, and selectable 2s / 5s / 10s time distribution
- Manual time entry and CSV export including per-phase split durations
- Responsive white-and-black interface with customizable color tokens
- Browser-facing Rust/WASM scramble API (`window.sora.generateScrambles` and `window.sora.generateSeededScrambles`, 1–50 results), single and batch validation (`window.sora.validateScramble` / `window.sora.validateScrambles`), and SVG drawing (`window.sora.drawScrambleSvg`). Batch validation returns an ordered `{ valid, error }` result for each input.
- Rust-generated puzzle SVGs (`window.sora.drawScrambleSvg`)

The application keeps timing, scramble generation, statistics, data migration, and session management in Rust. The public browser interface is a Rust/WASM API exposed as `window.sora`; it is not an internet-facing HTTP REST server. The vendored TNoodle Rust port tracks the official WCA TNoodle-WCA 1.3.1 updates and includes Java differential fixtures for all 17 registry puzzles. The upstream port documents implementation-level differences where Java behavior is nondeterministic or not fully reproduced.
