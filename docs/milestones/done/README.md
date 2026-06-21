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

The latest validated slice adds the mixed icon-wordmark gate:

- `logo-karo-form-icon-mixed-wordmark` brings the Golden fixture corpus to 202
  committed fixture bundles.
- A fictional two-color logo now gates efficient color-segment separation into
  an `icon_group` plus a mixed-component `lettering_like_group`.
- The recovered wordmark keeps primitive geometry, `tapered_component_count`
  metadata, and `ocr_text: null`.
