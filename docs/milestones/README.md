# Milestone Plan

Date: 2026-06-21
Status: Current sorted working view

This directory keeps the short milestone inventory split by state. The
long-form milestone definitions remain in
[Implementation Milestones](../implementation-milestones.md), and detailed
implementation evidence remains in
[Implementation Progress](../implementation-progress.md).

## Views

- [Done](done/README.md): implemented or seeded milestone areas with current
  validation evidence.
- [Todo](todo/README.md): open near-term and later milestone work.

## Current Inventory

| State | Scope | Detail |
| --- | --- | --- |
| Done | M0-M1 foundations | Golden fixtures, drift gates, reports, and qualitative gate contract. |
| Done | M2-M3 vectorization | Raster evidence, normalization, deterministic vector output, and generated-logo smoke. |
| Done | M4-M7 seeds | Topology families, lettering groups, AI proposal plumbing, robustness, and product-report seeds. |
| Todo | Near term | Qualitative sample provenance and broader synthetic wordmark/logotype coverage. |
| Todo | Later | Deeper topology/layer policies, real AI providers, materials, and product-surface expansion. |

## Maintenance Rule

Move work from `todo/` to `done/` only after the relevant fixtures, gates,
reports, docs, and tests have been updated and validated. Keep this directory
as the compact planning view; avoid duplicating full milestone specifications
from the canonical docs.
