# Competitor Profile: VFIG

Date: 2026-06-17
URL: https://arxiv.org/abs/2603.24575

## Summary

VFIG is a family of vision-language models for converting complex figures into SVG.

## Core Implementation Idea

Train VLMs on large-scale figure-SVG pairs with a coarse-to-fine curriculum and evaluation focused on structural integrity.

## Why It Matters

VFIG is relevant for complex technical and scientific illustrations, especially because it emphasizes primitives, hierarchy, layout consistency, and topology edge cases.

## Implementation Details to Extract

Research tasks:

- read paper in detail
- inspect VFIG-DATA construction
- inspect coarse-to-fine training curriculum
- inspect reinforcement learning refinement objective
- inspect VFIG-BENCH metrics
- compare structural integrity metrics to our planned evaluation stack

## Strengths to Learn From

- Hierarchical local structure focus.
- Evaluation of complex figures, not only simple icons.
- Structural metrics may inform our benchmark suite.

## Morphea Decision

Watch for structural metrics, hierarchy evaluation, and coarse-to-fine training ideas. Keep the MVP focused on icons/logos and generated fixtures rather than broad figure-to-SVG generation.

## Gaps and Risks

- More figure/diagram oriented than logo/icon reconstruction.
- Model outputs still need deterministic validation.

## Benchmark Role

Research watchlist for structural evaluation and complex SVG reconstruction.

## Sources

- Paper: https://arxiv.org/abs/2603.24575
- Main landscape: ../competitors.md
