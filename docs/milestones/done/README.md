# Milestone Done

Date: 2026-06-22
Status: Validated implementation inventory

This directory records what is already implemented or seeded in the repo. It is
the state-sorted companion to the long-form
[Implementation Progress](../../implementation-progress.md).

## Done Inventory

| Area | Document | Current done state |
| --- | --- | --- |
| M0 | [Repository and Runtime Foundation](m0-foundation.md) | Workspace, CLI, schemas, runtime contracts, and CI smoke exist. |
| M1 | [Fixtures and Evaluation](m1-fixtures-evaluation.md) | 210 Golden fixture bundles, drift checks, evaluation output, and qualitative-gate contract are seeded. |
| M2 | [Raster Evidence and Logo Normalization](m2-raster-evidence.md) | Raster analysis, palette/background handling, overlays, and Rust-core logo normalization are implemented. |
| M3 | [Baseline Vectorization and Logo Smoke](m3-vectorization-logo-smoke.md) | Deterministic SVG export, SceneGraph/RegionGraph reports, compatibility gates, and generated-logo smoke exist. |
| M4 | [Topology and Layer Seeds](m4-topology-layer-seeds.md) | Topology, cutout, occlusion, same-color, export-equivalence, and layer-order seed cases are gated. |
| M5 | [Strokes, Repetition, and Lettering Seeds](m5-lettering-logotype-seeds.md) | Stroke, repetition, pseudo-lettering, icon/wordmark, curved, mixed, slanted, tapered, mixed icon-wordmark, counter-rich icon-wordmark, multicolor icon-wordmark, multicolor wordmark, accent wordmark, multi-accent wordmark, mixed-accent wordmark, contrast wordmark, and stacked wordmark groups are seeded. |
| M5 | [Mixed-Accent Wordmark](m5-mixed-accent-wordmark.md) | The latest synthetic logotype slice validates dot plus polygonal accent markers inside one editable lettering group. |
| M5 | [Multi-Accent Wordmark](m5-multi-accent-wordmark.md) | A synthetic logotype slice validates two above-baseline dot markers inside one editable lettering group. |
| M5 | [Accent Wordmark](m5-accent-wordmark.md) | A synthetic logotype slice validates small above-baseline accent markers inside an editable lettering group. |
| M5 | [Icon Multicolor Wordmark](m5-icon-multicolor-wordmark.md) | A synthetic logo slice validates one icon group plus two editable mixed-component wordmark color groups. |
| M5 | [Stacked Wordmark Row Splitting](m5-stacked-wordmark-row-splitting.md) | Same-color two-line wordmark row splitting is validated as two independent editable lettering groups. |
| M6 | [AI Proposal Boundary](m6-ai-proposal-boundary.md) | Structured proposal boundary and deterministic ablation reporting exist, with real models disabled by default. |
| M7 | [Robustness, Materials, and Product Surface Seeds](m7-robustness-product-seeds.md) | Degradation, generated-logo robustness, narrow material handling, deterministic mode, and review reports are seeded. |

## Latest Done Slice

The latest validated slice adds the mixed-accent wordmark gate. See
[Mixed-Accent Wordmark](m5-mixed-accent-wordmark.md) for the small standalone
record.

- `logotype-nara-salon-mixed-accent-wordmark` brings the Golden fixture corpus to 210
  committed fixture bundles.
- A fictional salon-style wordmark now gates one dot marker plus one polygonal
  above-baseline marker inside the same efficient mixed-component
  `lettering_like_group`.
- The recovered group keeps rounded, compound-counter, ellipse, polygon,
  tapered, and accent marker geometry while preserving `ocr_text: null`.

## Promotion Rule

A done document should describe only behavior that has fixtures or reports in
the repo and has passed the relevant drift, smoke, docs, and test checks.
