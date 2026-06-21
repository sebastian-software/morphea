# Generated AI Logo Inputs

Date: 2026-06-21
Status: Generated benchmark inputs

This directory contains AI-generated, fictional logo raster inputs for the
`morphea vectorize logo-smoke` robustness check. They are not real-world brand
assets and are not part of the curated qualitative review gate.

The smoke command normalizes each input with the Rust-core logo raster
normalizer before vectorization, gates the generated SVG against the normalized
input, and keeps comparison against the raw input as diagnostic evidence.

```text
cargo run -p morphea -- vectorize logo-smoke
```
