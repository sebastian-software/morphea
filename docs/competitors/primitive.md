# Competitor Profile: Primitive

Date: 2026-06-18
URL: https://github.com/fogleman/primitive

## Summary

Primitive is an open-source Go project that recreates raster images by iteratively adding geometric primitives. It is not a conventional tracing engine and is not designed to recover the original authored SVG. Its relevance is the search strategy: repeatedly choose a simple shape that improves render error.

## Core Implementation Idea

The algorithm starts from a blank or average-color image, proposes one shape, renders it, scores the result against the target with RMSE, mutates the shape with hill climbing, commits the best shape, and repeats.

Supported primitives documented by the project include triangles, axis-aligned rectangles and ellipses, circles, rotated rectangles, and mixed mode. The command-line options also expose Beziers, rotated ellipses, and polygons.

## Why It Matters

Primitive is useful as a cautionary and technical reference for renderer-scored candidate search:

- It shows how far render-error optimization can go with very simple primitives.
- It demonstrates partial-difference scoring and optimal color computation as practical speed techniques.
- It also shows why pure appearance optimization can produce artistic approximations rather than editable reconstruction.

## Implementation Details to Extract

- One-shape-at-a-time candidate scoring.
- Mutation search for primitive parameters.
- Partial image difference for faster scoring.
- Optimal color computation from affected pixels.
- Parallel candidate evaluation.
- SVG export from primitive candidates.

## Morphea Decision

Adapt the scoring and search ideas, not the product objective.

Morphea should use primitive proposals when there is segment, edge, topology, or symmetry evidence. It should not approximate arbitrary images by adding many unrelated primitives just because RMSE improves. Primitive-like search belongs behind strict budgets, editability costs, and ground-truth fixture checks.

## Gaps and Risks

- It reconstructs an approximation, not the authored vector structure.
- It can need many shapes for fidelity.
- It is intentionally artistic for many use cases.
- It does not solve segmentation, grouping, hidden layers, strokes, or negative space.

## Benchmark Role

Technical reference for primitive candidate optimization and performance ideas, not a direct product benchmark for logo reconstruction.

## Sources

- Repository: https://github.com/fogleman/primitive
- License: https://github.com/fogleman/primitive/blob/master/LICENSE.md
- Main landscape: ../competitors.md
