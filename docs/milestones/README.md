# Milestone Plan

Date: 2026-06-21
Status: Sorted working inventory

This directory is the compact milestone inventory. It deliberately separates
completed or seeded evidence from open work:

- [Done](done/README.md): validated implementation slices that exist in the
  repo.
- [Todo](todo/README.md): remaining slices that should still be implemented,
  validated, or decided.

The canonical target bars stay in
[Implementation Milestones](../implementation-milestones.md). Detailed running
evidence stays in [Implementation Progress](../implementation-progress.md).

## Current State

| State | Milestone area | Summary |
| --- | --- | --- |
| Done | M0 | Runnable Rust workspace, CLI skeleton, schemas, runtime contracts, and CI smoke. |
| Done | M1 | 202 committed Golden fixtures, fixture drift checks, evaluation reports, and a seeded qualitative gate contract. |
| Done | M2 | Raster evidence, palette/background handling, overlays, correction logs, and library-internal logo normalization. |
| Done | M3 | Deterministic editable SVG export, SceneGraph/RegionGraph output, compatibility gates, and generated-logo smoke. |
| Done | M4 | Seeded topology, cutout, occlusion, same-color, export-equivalence, and layer-order evidence. |
| Done | M5 | Stroke seeds, repetition evidence, pseudo-lettering, icon/wordmark, mixed icon-wordmark, curved, mixed, slanted, and tapered logotype groups. |
| Done | M6 | Structured AI proposal boundary and deterministic ablation reporting, with real models disabled by default. |
| Done | M7 | Degradation fixtures, generated-logo robustness smoke, narrow material handling, deterministic mode, and review reports. |
| Todo | M1 | Curated qualitative samples with explicit source/license/permission provenance. |
| Todo | M4 | Deeper layer policies, amodal breadth, latent gaps, and blocking same-color export decisions. |
| Todo | M5 | Broader synthetic wordmark/logotype variation before any OCR or live-text claims. |
| Todo | M6 | Real proposal providers only after rejection/ablation gates are strong enough. |
| Todo | M7 | Broader material reconstruction and product-surface expansion without forking smoke reports. |

## Maintenance Rule

Move an item from `todo/` to `done/` only when the relevant fixtures, gates,
reports, docs, and tests are updated and green. Keep this directory short; link
to the long-form docs instead of copying full milestone specifications here.
