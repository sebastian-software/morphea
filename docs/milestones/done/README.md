# Milestone Done

Date: 2026-06-22
Status: Validated implementation inventory

This directory records what is already implemented or seeded in the repo. It is
the state-sorted companion to the long-form
[Implementation Progress](../../implementation-progress.md).

## Completion Summary

The repo is past the foundation phase and has validated seeds across M0-M7. In
practice, "done" means the listed slice has concrete fixtures, reports, metadata,
docs, and tests. It does not mean the whole topic is exhausted.

### Foundation And Cross-Cutting Seeds

| Area | Document | Current done state |
| --- | --- | --- |
| M0 | [Repository and Runtime Foundation](m0-foundation.md) | Workspace, CLI, schemas, runtime contracts, and CI smoke exist. |
| M1 | [Fixtures and Evaluation](m1-fixtures-evaluation.md) | 221 Golden fixture bundles, drift checks, evaluation output, and qualitative-gate contract are seeded. |
| M2 | [Raster Evidence and Logo Normalization](m2-raster-evidence.md) | Raster analysis, palette/background handling, overlays, and Rust-core logo normalization are implemented. |
| M3 | [Baseline Vectorization and Logo Smoke](m3-vectorization-logo-smoke.md) | Deterministic SVG export, SceneGraph/RegionGraph reports, compatibility gates, and generated-logo smoke exist. |
| M4 | [Topology and Layer Seeds](m4-topology-layer-seeds.md) | Topology, cutout, occlusion, same-color, export-equivalence, and layer-order seed cases are gated. |
| M5 | [Strokes, Repetition, and Lettering Seeds](m5-lettering-logotype-seeds.md) | Stroke, repetition, pseudo-lettering, icon/wordmark, curved, mixed, slanted, tapered, mixed icon-wordmark, counter-rich icon-wordmark, multicolor icon-wordmark, icon curved-wordmark, multicolor wordmark, tricolor wordmark, accent wordmark, multi-accent wordmark, mixed-accent wordmark, contrast wordmark, variable-spacing wordmark, rounded-counter wordmark, polygon-counter wordmark, ellipse-counter wordmark, mixed-counter wordmark, cross-counter wordmark, star-counter wordmark, lobe-bridge wordmark, slot-counter wordmark, and stacked wordmark groups are seeded. |
| M6 | [AI Proposal Boundary](m6-ai-proposal-boundary.md) | Structured proposal boundary and deterministic ablation reporting exist, with real models disabled by default. |
| M7 | [Robustness, Materials, and Product Surface Seeds](m7-robustness-product-seeds.md) | Degradation, generated-logo robustness, narrow material handling, deterministic mode, and review reports are seeded. |

### Generated-Logo Recognition

| Area | Document | Current done state |
| --- | --- | --- |
| M3/M7 | [Generated-Logo Contour Efficiency](m3-logo-contour-efficiency.md) | Logo-normalized vectorization uses conservative contour simplification and gates the generated-logo corpus under an 8k node budget. |
| M3/M7 | [Generated-Logo Structure Summary](m3-logo-structure-summary.md) | Logo-smoke reports expose path-only, primitive, group, icon, and lettering coverage for the generated-logo corpus. |
| M3/M7 | [Generated-Logo Path Segment Grouping](m3-logo-path-segment-grouping.md) | Logo-normalized generic color-family paths are grouped as `logo_path_segments`, reducing path-only generated-logo cases to zero. |
| M5 | [Generated-Logo Icon and Wordmark Candidates](m5-generated-logo-icon-wordmark-candidates.md) | All 10 generated-logo smoke cases emit conservative `icon_group` and `lettering_like_group` candidates from logo layout contours. |

### M5 Wordmark And Logotype Slices

| Area | Document | Current done state |
| --- | --- | --- |
| M5 | [Star-Counter Wordmark](m5-star-counter-wordmark.md) | The latest synthetic logotype slice validates a star-shaped non-convex counter inside one editable mixed-component wordmark glyph. |
| M5 | [Cross-Counter Wordmark](m5-cross-counter-wordmark.md) | A synthetic logotype slice validates a cross-shaped counter inside one editable mixed-component wordmark glyph. |
| M5 | [Mixed-Counter Wordmark](m5-mixed-counter-wordmark.md) | A synthetic logotype slice validates rectangle plus ellipse counters inside one editable mixed-component wordmark glyph. |
| M5 | [Ellipse-Counter Wordmark](m5-ellipse-counter-wordmark.md) | The latest synthetic logotype slice validates an oval counter inside one editable mixed-component wordmark group. |
| M5 | [Lobe-Bridge Wordmark](m5-lobe-bridge-wordmark.md) | A synthetic logotype slice validates a stroke-contrast-like lobe/bridge glyph inside an editable mixed-component wordmark group. |
| M5 | [Polygon-Counter Wordmark](m5-polygon-counter-wordmark.md) | A synthetic logotype slice validates a diamond-like polygonal counter inside an editable mixed-component wordmark group. |
| M5 | [Slot-Counter Wordmark](m5-slot-counter-wordmark.md) | The latest synthetic logotype slice validates two line-like counters inside one editable mixed-component wordmark group. |
| M5 | [Icon Curved Wordmark](m5-icon-curved-wordmark.md) | A synthetic logo slice validates icon separation with a curved editable wordmark group. |
| M5 | [Tricolor Wordmark](m5-tricolor-wordmark.md) | A synthetic logotype slice validates three editable mixed-component wordmark color groups. |
| M5 | [Rounded-Counter Wordmark](m5-rounded-counter-wordmark.md) | A synthetic logotype slice validates rounded-rectangle counters inside an editable lettering group. |
| M5 | [Variable-Spacing Wordmark](m5-variable-spacing-wordmark.md) | A synthetic logotype slice validates non-template-like glyph spacing inside one editable lettering group. |
| M5 | [Mixed-Accent Wordmark](m5-mixed-accent-wordmark.md) | A synthetic logotype slice validates dot plus polygonal accent markers inside one editable lettering group. |
| M5 | [Multi-Accent Wordmark](m5-multi-accent-wordmark.md) | A synthetic logotype slice validates two above-baseline dot markers inside one editable lettering group. |
| M5 | [Accent Wordmark](m5-accent-wordmark.md) | A synthetic logotype slice validates small above-baseline accent markers inside an editable lettering group. |
| M5 | [Icon Multicolor Wordmark](m5-icon-multicolor-wordmark.md) | A synthetic logo slice validates one icon group plus two editable mixed-component wordmark color groups. |
| M5 | [Stacked Wordmark Row Splitting](m5-stacked-wordmark-row-splitting.md) | Same-color two-line wordmark row splitting is validated as two independent editable lettering groups. |

## Not Claimed Done

These topics are intentionally not promoted by this inventory:

- real-world or licensed logo samples without approved provenance metadata;
- OCR, recognized text, font matching, or live SVG `<text>` output;
- real AI proposal providers;
- broad material reconstruction beyond the existing renderer-verified seeds;
- exhaustive amodal/layer-policy coverage beyond the current seed families.

## Current High-Water Mark

The latest validated slice in this inventory is star-counter wordmark recovery.
See [Star-Counter Wordmark](m5-star-counter-wordmark.md) for the standalone
record.

- The Golden corpus now has 221 fixture bundles.
- `logotype-aster-bank-star-counter-wordmark` gates a fictional wordmark glyph
  with a star-shaped counter.
- The recovered compound path carries `negative_shape_hint = "polygon"` and
  `cutout_point_count = 10`.
- Lettering groups keep `ocr_text: null`.

## Promotion Rule

A done document should describe only behavior that has fixtures or reports in
the repo and has passed the relevant drift, smoke, docs, and test checks.
