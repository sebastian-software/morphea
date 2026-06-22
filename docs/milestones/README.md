# Milestone Plan

Date: 2026-06-22
Status: Split into done and open work

This directory is the compact working view of the milestone plan. It is sorted
by completion state instead of by original milestone order:

- [Done](done/README.md): validated slices that exist in the repo.
- [Todo](todo/README.md): open slices that still need implementation,
  validation, or an explicit decision.

The canonical target bars stay in
[Implementation Milestones](../implementation-milestones.md). Detailed running
evidence stays in [Implementation Progress](../implementation-progress.md).

## Directory Contract

- `done/README.md` is the validated inventory, grouped by milestone area and
  implementation theme.
- `done/*.md` records one completed slice or one stable milestone seed.
- `todo/README.md` is the open-work queue, ordered by current priority.
- `todo/*.md` records one remaining decision or implementable slice.
- Finished work should be moved out of `todo/` instead of being described as
  "not open" in the todo index.

## Current State

| State | Milestone area | Summary |
| --- | --- | --- |
| Done | M0 | Runnable Rust workspace, CLI skeleton, schemas, runtime contracts, and CI smoke. |
| Done | M1 | 221 committed Golden fixtures, fixture drift checks, evaluation reports, and a seeded qualitative gate contract. |
| Done | M2 | Raster evidence, palette/background handling, overlays, correction logs, and library-internal logo normalization. |
| Done | M3 | Deterministic editable SVG export, SceneGraph/RegionGraph output, compatibility gates, generated-logo smoke, normalized contour simplification, structure summaries, and logo path-segment grouping. |
| Done | M4 | Seeded topology, cutout, occlusion, same-color, export-equivalence, and layer-order evidence. |
| Done | M5 | Stroke seeds, repetition evidence, pseudo-lettering, icon/wordmark, mixed icon-wordmark, counter-rich icon-wordmark, multicolor icon-wordmark, icon curved-wordmark, generated-logo icon/wordmark candidates, multicolor wordmark, tricolor wordmark, accent wordmark, multi-accent wordmark, mixed-accent wordmark, contrast wordmark, variable-spacing wordmark, rounded-counter wordmark, polygon-counter wordmark, ellipse-counter wordmark, mixed-counter wordmark, cross-counter wordmark, star-counter wordmark, lobe-bridge wordmark, slot-counter wordmark, stacked wordmark, curved, mixed, slanted, and tapered logotype groups. |
| Done | M6 | Structured AI proposal boundary and deterministic ablation reporting, with real models disabled by default. |
| Done | M7 | Degradation fixtures, generated-logo robustness and efficiency smoke, narrow material handling, deterministic mode, and review reports. |
| Todo | M1 | Curated qualitative samples with explicit source/license/permission provenance. |
| Todo | M4 | Deeper layer policies, amodal breadth, latent gaps, and blocking same-color export decisions. |
| Todo | M5 | Broaden synthetic wordmark/logotype variation beyond the current generated-logo corpus before any OCR or live-text claims. |
| Todo | M6 | Real proposal providers only after rejection/ablation gates are strong enough. |
| Todo | M7 | Broader material reconstruction and product-surface expansion without forking smoke reports. |

## Current Working Order

1. M5 synthetic wordmark/logotype depth remains the near-term implementation
   queue. The next slices should focus on new geometry or grouping behavior,
   not more images of the same type.
2. M1 qualitative or real-world samples stay deferred until provenance is
   explicit.
3. M4/M7 depth should add new evidence families, not near-duplicate fixtures or
   unchecked report paths.
4. M6 real providers stay behind deterministic rejection and ablation gates.

## Done/To-Do Boundary

Work belongs in `done/` only after the repo contains evidence for it: fixtures
or reports, expected metadata, smoke output, documentation, and relevant tests.
Everything else stays in `todo/`, even when the direction is already agreed.

## How To Read This

- `done/` is the source of truth for what already has repo evidence.
- `todo/` is the source of truth for what remains open.
- Each file should stay small enough to decide, implement, validate, and move
  as one cohesive slice.
- The long-form milestone plan remains stable and should not be edited just to
  move completed slices between `todo/` and `done/`.

## Maintenance Rule

Move an item from `todo/` to `done/` only when the relevant fixtures, gates,
reports, docs, and tests are updated and green. Keep this directory short; link
to the long-form docs instead of copying full milestone specifications here.
