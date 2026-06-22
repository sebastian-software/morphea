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
- Logo-normalized vectorization applies conservative 0.5px contour
  simplification so anti-aliased stair-step boundaries do not inflate editable
  node counts unnecessarily.
- `vectorize logo-smoke` records per-case and batch-level structure coverage
  from the emitted SceneGraph.
- Logo-normalized generic color-family path nodes are grouped as
  `logo_path_segments` instead of remaining completely path-only.
- Later M5 logo-layout candidate grouping emits conservative generated-logo
  `icon_group` and `lettering_like_group` candidates for 7 of 10 cases.

## Current Generated-Logo Gate

The generated-logo smoke is green on 10 fictional bank, trade, and salon logo
PNGs with normalized render, edge, path-count, node-count, and compatibility
gates. The current default node-count gate is `8000`; the latest validated run
observed a maximum of `7876` nodes and `13` paths. The current structure
summary shows 0 path-only cases, 10 `logo_path_segments` cases, 4 cases with
primitive/group structure, and 7 cases with generated-logo icon plus lettering
candidate groups.

## Still Not Claimed

This does not yet claim broad real-world logo coverage, rich material
reconstruction, OCR, or font reconstruction.
