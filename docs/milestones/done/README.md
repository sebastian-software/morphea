# Milestone Done

Date: 2026-06-21
Status: Validated implementation inventory

This directory records what is already implemented or seeded in the repo. It is
the state-sorted companion to the long-form
[Implementation Progress](../../implementation-progress.md).

## Done Documents

- [M0 Repository and Runtime Foundation](m0-foundation.md)
- [M1 Fixtures and Evaluation](m1-fixtures-evaluation.md)
- [M2 Raster Evidence and Logo Normalization](m2-raster-evidence.md)
- [M3 Baseline Vectorization and Logo Smoke](m3-vectorization-logo-smoke.md)
- [M4 Topology and Layer Seeds](m4-topology-layer-seeds.md)
- [M5 Strokes, Repetition, and Lettering Seeds](m5-lettering-logotype-seeds.md)
- [M6 AI Proposal Boundary](m6-ai-proposal-boundary.md)
- [M7 Robustness, Materials, and Product Surface Seeds](m7-robustness-product-seeds.md)

## Latest Done Slice

The latest validated slice adds the slanted synthetic wordmark gate:

- `logotype-soren-slanted-wordmark` brings the Golden fixture corpus to 200
  committed fixture bundles.
- Slanted quadrilateral glyph components now participate in conservative
  lettering-like groups.
- Recovered groups record `diagonal_component_count` metadata while preserving
  primitive geometry and `ocr_text: null`.
