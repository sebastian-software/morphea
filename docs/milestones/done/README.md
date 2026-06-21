# Milestone Done

Date: 2026-06-21
Status: Current implementation snapshot

This is the compact "done" view for milestone planning. The authoritative
long-form evidence remains in
[Implementation Progress](../../implementation-progress.md).

## Implemented or Seeded Areas

- [M0-M1: Foundation, Fixtures, and Evaluation](foundation-fixtures-evaluation.md)
- [M2-M3: Raster Evidence, Vectorization, and Logo Normalization](raster-vector-logo.md)
- [M4-M7: Topology, Groups, AI, Robustness, and Product Surface](topology-groups-product.md)

## Recent Validated Slice

- Added conservative perceptual palette clustering for logo normalization:
  palette candidates still map through stable RGB nearest-seed assignment, but
  candidate merging now also accepts OKLab-near foreground colors.
- Verified the perceptual merge against generated-logo gates without path/node
  regression: max path count stayed 13 and max node count stayed 10022 on the
  10-logo smoke.
- Extended logo normalization provenance with `color_distance`,
  remapped-pixel, denoised-pixel, and antialias-boundary ratios so coverage
  evidence is comparable across input sizes.
- Added `morphea analyze --normalize-raster logo` for single-raster
  LayerMaskBundle analysis through the same Rust-core logo normalizer used by
  vectorization.
- Added `morphea vectorize logo-smoke`, a repeatable generated-logo robustness
  smoke over the committed `fixtures/generated/ai-logos` PNG inputs.
- Current generated-logo smoke is green on 10 fictional bank/trade/salon logos
  with max normalized pixel error 0.00055, max edge error 0.00427, max path
  count 13, and max node count 10022 against gates of 0.001, 0.005, 16, and
  12000.
- Added six synthetic logo/logotype Golden fixtures: two segment logotypes,
  two icon/wordmark logos, one curved wordmark with counters, and one
  mixed-component wordmark with varied glyph proportions.
- Promoted those synthetic logo/logotype fixtures from loose rectangle
  components to gated segmented wordmark groups without OCR or SVG text output.
- Added curved wordmark grouping for rounded-rectangle, ellipse, and
  compound-counter glyph components.
- Added mixed-component wordmark grouping for rectangle, compound-counter,
  polygon, rounded-rectangle, and ellipse glyph components.
