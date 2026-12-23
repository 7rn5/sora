# TNoodle source provenance

The Rust generator is vendored from [cube-tui / tnoodle-rs](https://github.com/RicardoMilos7/cube-tui), package version `0.1.1`, at upstream commit:

- `e10065a5015b0bf0c8cbd691227e561b6f4d82cc` — 2026-11-06

The implementation is a Rust port of the official WCA [tnoodle-lib](https://github.com/thewca/tnoodle-lib). The official TNoodle release used for compatibility updates is:

- [TNoodle v1.3.1](https://github.com/thewca/tnoodle/releases/tag/v1.3.1) — published 2026-12-20
- `tnoodle-lib` release-preparation commit: `86e2dd5b9cba84b6a74a61809cdd6dbbc4803b74`

The vendored source includes the official 1.3.1 changes relevant to this port:

1. WCA scramble generation rejects puzzles whose configured minimum scramble distance is above two, before invoking the generic fringe solver.
2. FTO integer power uses checked multiplication and rejects overflow.
3. FTO SVG outline stroke width is one instead of two.

This project keeps the generator implementation in Rust and exposes it to browser code through wasm-bindgen. Do not add a parallel JavaScript scramble algorithm.

The root `tests/tnoodle_differential.rs` test and `tests/fixtures/puzzles.json` are adapted from the upstream Java differential suite. They cover all 17 registry puzzles, seeded scrambles, SVG drawings, move behavior, and solver results. The four FTO SVG fixture outputs were updated to the official 1.3.1 one-pixel stroke width.

## Important compatibility note

The upstream Rust port documents a few implementation-level differences from the Java implementation (for example, nondeterministic identity-hash ordering and OS-entropy-backed solver randomness). The 3x3 generator is configured here with TNoodle's 200 ms minimum search time. These details should remain covered by differential tests when the source is updated; do not describe all scramble outputs as byte-for-byte identical without a matching official fixture test.
