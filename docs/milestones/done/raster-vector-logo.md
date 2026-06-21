# M2-M3 Done

Date: 2026-06-21
Status: Active seed with logo-normalized smoke green

## M2 Raster Evidence and LayerMaskBundle Baseline

Implemented or seeded:

- `analyze` emits palette evidence, color-family segments,
  antialias/coverage evidence, background-ignore evidence, material/deferred
  evidence, overlays, review operations, and visible IoU where ground truth
  exists.
- `analyze --normalize-raster logo` runs the Rust-core logo normalizer, writes
  `normalized-input.png`, analyzes the effective input without downscaling, and
  records original input, effective input, and raster-normalization provenance
  in bundle metadata.
- Logo normalization preserves input resolution, estimates border background
  candidates, dynamically clusters foreground colors, maps antialias/boundary
  pixels into dominant color families, removes small color components, and
  reports normalization coverage ratios.
- Palette candidate merging is conservative and perceptual-aware: stable RGB
  nearest-seed assignment is kept, while OKLab-near foreground candidates may
  merge when RGB thresholds alone would keep nearly identical candidates apart.

## M3 Baseline Shape Vectorizer

Implemented or seeded:

- `vectorize` writes SVG, SceneGraph, RegionGraph, render metrics, topology
  metrics, editability metrics, construction decisions, and SVG compatibility
  results.
- `vectorize --normalize-raster logo` uses the same Rust-core logo normalizer
  before vectorization and records normalization provenance.
- `vectorize logo-smoke` runs the generated logo corpus through normalized
  vectorization and blocks on render, edge, path-count, node-count, and
  compatibility gates.
- Editable smoke is green on the committed Golden set, and generated-logo smoke
  is green on 10 fictional logo PNGs.
