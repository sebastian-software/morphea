# M2 Done: Raster Evidence and Logo Normalization

Date: 2026-06-21
Status: Implemented seed

## Implemented or Seeded

- `analyze` emits palette evidence, color-family segments, antialias and
  coverage evidence, ignored-background evidence, overlays, review operations,
  and visible IoU where ground truth exists.
- Material and deferred-material evidence is surfaced in raster analysis.
- `analyze --normalize-raster logo` runs the same Rust-core logo normalizer used
  by vectorization.
- Logo normalization preserves input resolution by default, estimates
  border-derived background candidates, dynamically clusters foreground colors,
  maps antialias/boundary pixels into dominant color families, removes small
  color components, and records provenance ratios.
- Palette candidate merging keeps stable RGB nearest-seed assignment while also
  allowing conservative OKLab-near foreground merging.

## Validation Anchors

- Golden analysis smoke.
- Generated-logo normalization smoke.
- Stable `LayerMaskBundle` metadata and review artifacts.

## Still Not Claimed

Normalization is a deterministic logo-raster cleanup path, not a general
photo/vectorization preprocessor.
