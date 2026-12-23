# sora architecture

## Rust ownership boundary

| Concern | Owner |
|---|---|
| UI component tree and reactive state | Rust / Leptos |
| Timer state machine | Rust |
| Elapsed-time calculation | Rust, reading browser `performance.now()` |
| Scramble selection and generation | Rust / TNoodle |
| Random seed acquisition | Rust calling Web Crypto through `web-sys` |
| Penalty rules | Rust |
| Averages and personal bests | Rust |
| Solve persistence | Rust calling LocalStorage through `web-sys` |
| User interaction | Rust event handlers |
| Visual presentation | CSS |

There is no hand-authored JavaScript or TypeScript in the application source.

## Timer precision

The visual refresh runs on a 16 ms browser interval. That interval does not increment a stopwatch counter. Each update calculates `elapsed = performance.now() - started_at`. This avoids accumulating scheduling drift and remains correct when a frame is delayed.

## Solve model

A solve stores the raw duration, scramble text, penalty, unique identifier, and wall-clock timestamp. Penalties are applied when calculating the effective time:

- OK: raw duration
- +2: raw duration plus 2,000 ms
- DNF: no numeric time

The ao5/ao12 functions sort the selected window, trim one fastest and one slowest result, then average the remaining results. A DNF that remains after trimming makes the average DNF.

## Local-first data

Solve history is serialized as JSON in browser LocalStorage. This is intentionally simple for the first release. A future IndexedDB migration can be made behind the storage module without changing the timer engine or UI contract.

## Scramble generation

The app uses the Rust port of TNoodle. It calls `generate_wca_scramble` with a Java-compatible PRNG seeded from Web Crypto in the browser. Scrambles are generated locally; no remote API is involved.

## Runtime

Leptos client-side rendering produces the app DOM in WebAssembly. Trunk generates the minimal JavaScript bootstrap glue required to load the WASM module. No application logic is authored in JavaScript.
