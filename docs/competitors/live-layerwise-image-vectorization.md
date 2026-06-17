# Competitor Profile: LIVE Layer-wise Image Vectorization

Date: 2026-06-18
URL: https://github.com/Picsart-AI-Research/LIVE-Layerwise-Image-Vectorization

## Summary

LIVE is a CVPR 2022 research system for layer-wise image vectorization. It progressively generates an SVG by adding optimizable closed Bezier paths and optimizing them against the input image. The project is especially relevant to Morphea's layer reasoning, compact-path budgets, and renderer-optimization strategy.

## Core Implementation Idea

LIVE uses a differentiable/vector-optimization workflow rather than direct contour tracing:

```text
raster target
  -> add a small number of closed Bezier paths
  -> optimize path geometry and colors
  -> repeat layer-wise
  -> produce compact SVG layers
```

The public README contrasts LIVE with DiffVG on examples where LIVE uses fewer paths for a compact layered representation.

## Why It Matters

LIVE supports several Morphea assumptions:

- Layer-wise reconstruction can be more compact than optimizing many independent paths.
- Closed paths and layer ordering are useful reconstruction primitives.
- Differentiable rendering can refine geometry after candidate construction.
- Path-count budgets matter as much as pixel error.

## Implementation Details to Extract

- Layer-wise path addition strategy.
- How closed Bezier paths are initialized.
- Loss terms and stopping criteria.
- Primitive/path count budgets.
- Relationship to DiffVG and differentiable rendering.
- Failure modes on icons/logos with exact straight lines, corners, and primitives.

## Morphea Decision

Adapt the layer-wise and compact-budget framing, but do not make differentiable path generation the MVP core.

Morphea should first build deterministic segment/layer evidence, contour extraction, primitive candidates, and renderer metrics. LIVE-style optimization is a later refinement option for candidate polishing or research ablations, especially if deterministic candidates are close but need geometric tuning.

## Gaps and Risks

- It optimizes closed Bezier paths, not necessarily editable SVG primitives.
- It may still converge to visually plausible but structurally wrong geometry.
- The public implementation has older Python/CUDA constraints.
- It does not by itself solve user-facing grouping, strokes, lettering groups, or conservative hidden-shape inference.

## Benchmark Role

Research reference for layer-wise compact vectorization and differentiable refinement, not a direct commercial benchmark.

## Sources

- Repository: https://github.com/Picsart-AI-Research/LIVE-Layerwise-Image-Vectorization
- Paper: https://arxiv.org/abs/2206.04655
- Main landscape: ../competitors.md
