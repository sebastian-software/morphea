# Milestone Done

Date: 2026-06-21
Status: Validated implementation inventory

This directory records what is already implemented or seeded in the repo. It is
the state-sorted companion to the long-form
[Implementation Progress](../../implementation-progress.md).

## Done Inventory

| Area | Document | Current done state |
| --- | --- | --- |
| M0 | [Repository and Runtime Foundation](m0-foundation.md) | Workspace, CLI, schemas, runtime contracts, and CI smoke exist. |
| M1 | [Fixtures and Evaluation](m1-fixtures-evaluation.md) | 203 Golden fixture bundles, drift checks, evaluation output, and qualitative-gate contract are seeded. |
| M2 | [Raster Evidence and Logo Normalization](m2-raster-evidence.md) | Raster analysis, palette/background handling, overlays, and Rust-core logo normalization are implemented. |
| M3 | [Baseline Vectorization and Logo Smoke](m3-vectorization-logo-smoke.md) | Deterministic SVG export, SceneGraph/RegionGraph reports, compatibility gates, and generated-logo smoke exist. |
| M4 | [Topology and Layer Seeds](m4-topology-layer-seeds.md) | Topology, cutout, occlusion, same-color, export-equivalence, and layer-order seed cases are gated. |
| M5 | [Strokes, Repetition, and Lettering Seeds](m5-lettering-logotype-seeds.md) | Stroke, repetition, pseudo-lettering, icon/wordmark, curved, mixed, slanted, tapered, mixed icon-wordmark, and counter-rich icon-wordmark groups are seeded. |
| M6 | [AI Proposal Boundary](m6-ai-proposal-boundary.md) | Structured proposal boundary and deterministic ablation reporting exist, with real models disabled by default. |
| M7 | [Robustness, Materials, and Product Surface Seeds](m7-robustness-product-seeds.md) | Degradation, generated-logo robustness, narrow material handling, deterministic mode, and review reports are seeded. |

## Latest Done Slice

The latest validated slice adds the counter-rich icon-wordmark gate:

- `logo-sera-studio-icon-counter-wordmark` brings the Golden fixture corpus to 203
  committed fixture bundles.
- A fictional two-color logo now gates efficient color-segment separation into
  an `icon_group` plus a counter-rich mixed-component `lettering_like_group`.
- The recovered wordmark keeps rounded, compound-counter, ellipse, and tapered
  primitive geometry with `counter_count = 2`, nonuniform gap metadata, and
  `ocr_text: null`.

## Promotion Rule

A done document should describe only behavior that has fixtures or reports in
the repo and has passed the relevant drift, smoke, docs, and test checks.
