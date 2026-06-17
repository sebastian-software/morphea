# Competitor Profile: VTracer

Date: 2026-06-17
URL: https://github.com/visioncortex/vtracer

## Summary

VTracer is a modern open-source raster-to-vector converter implemented in Rust, with CLI, web, and library usage paths.

## Core Implementation Idea

Color clustering plus hierarchical shape stacking/cutout strategies, followed by curve fitting to compact SVG output.

## Why It Matters

VTracer is likely the most useful open-source implementation reference for a practical MVP. It handles color images, has a web app, exposes useful options, and is written in Rust.

## Repository and License

- Repository: https://github.com/visioncortex/vtracer
- Web app: https://www.visioncortex.org/vtracer/
- License: MIT

## Claims or Observed Behavior

The project describes itself as a converter from raster images such as JPG and PNG into SVG. It supports graphics and photographs and outputs compact vector files.

Exposed options include:

- color mode: color or black-and-white
- color precision
- corner threshold
- speckle filtering
- gradient step
- hierarchical mode: stacked or cutout
- curve fitting mode: pixel, polygon, spline
- path precision
- presets such as bw, poster, photo
- segment length and splice threshold

The README claims VTracer handles colored high-resolution scans, uses an O(n) approach compared with Potrace's O(n^2) fitting, and produces compact output through stacking.

## Implementation Details to Extract

High-priority code inspection:

- color clustering algorithm
- hierarchical stacked versus cutout representation
- path extraction from clustered regions
- spline fitting and splice threshold behavior
- speckle filtering
- gradient handling
- CLI/library API boundaries
- WASM/web architecture
- Python bindings

## Strengths to Learn From

- Open-source Rust implementation.
- Color vectorization pipeline.
- Compact output emphasis.
- Useful CLI parameters that map directly to engine controls.
- Good candidate for comparative tests and possible reuse/reference depending on licensing and architecture fit.

## Gaps and Risks

- No semantic AI layer.
- Limited explicit occlusion reconstruction.
- README notes future work around path simplification, perfect cutout mode, pencil tracing, and denoising.
- Does not appear designed around editable semantic layers.

## Benchmark Role

Highest-priority open-source baseline.

## Sources

- Repository: https://github.com/visioncortex/vtracer
- Web app: https://www.visioncortex.org/vtracer/
- Main landscape: ../competitors.md
