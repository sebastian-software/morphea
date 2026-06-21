# M3 Done: Baseline Vectorization and Logo Smoke

Date: 2026-06-21
Status: Implemented seed

## Implemented or Seeded

- Deterministic SVG export for simple flat-fill shapes.
- `faithful` and `editable` vectorization profiles.
- SceneGraph, RegionGraph, render metrics, topology metrics, editability
  metrics, construction decisions, and SVG compatibility output.
- `vectorize --normalize-raster logo` uses the Rust-core normalizer before
  vectorization and records provenance.
- `vectorize logo-smoke` runs the committed generated-logo corpus through
  normalized vectorization.

## Current Generated-Logo Gate

The generated-logo smoke is green on 10 fictional bank, trade, and salon logo
PNGs with normalized render, edge, path-count, node-count, and compatibility
gates.

## Still Not Claimed

This does not yet claim broad real-world logo coverage, rich material
reconstruction, OCR, or font reconstruction.
