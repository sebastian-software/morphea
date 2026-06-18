# Competitor Profile: DiffVG and Differentiable Rasterizer Methods

Date: 2026-06-17

## Summary

DiffVG represents a class of differentiable vector graphics rasterization methods that optimize vector parameters by comparing rendered output to a target image or objective.

## Core Implementation Idea

Use differentiable rendering to optimize vector primitives, paths, colors, and other parameters against a loss function.

## Why It Matters

The project already plans renderer-verified optimization. Differentiable rasterization may provide ideas for refining candidate shapes after segmentation and primitive fitting.

## Implementation Details to Extract

Research tasks:

- inspect DiffVG papers and implementation if available
- determine which parameters can be optimized reliably
- evaluate convergence cost for icons/logos
- compare differentiable optimization with discrete candidate search
- identify risks around local minima and overfitting with too many primitives

## Strengths to Learn From

- Direct optimization against rendered appearance.
- Potential for curve/control-point refinement.
- Useful for final fitting once topology and primitives are chosen.

## Morphea Decision

Adapt differentiable-rendering ideas as an optional refinement path after deterministic candidate generation. Do not use unconstrained differentiable optimization as the first-stage vectorizer because it can overfit appearance and damage editability.

## Gaps and Risks

- Optimization can be slow.
- It may fit visual appearance while harming editability.
- Without strong priors, it may generate many unintuitive primitives.

## Benchmark Role

Technical reference for renderer-in-the-loop refinement.

## Sources

- Primary paper: Tzu-Mao Li, Michal Lukáč, Michaël Gharbi, Jonathan
  Ragan-Kelley, "Differentiable Vector Graphics Rasterization for Editing and
  Learning", ACM Transactions on Graphics 39(6), Proceedings of ACM SIGGRAPH
  Asia 2020, 193:1-193:15.
- Project page: https://people.csail.mit.edu/tzumao/diffvg/
- Code: https://github.com/BachiLi/diffvg
- Image Vectorization review: https://arxiv.org/abs/2306.06441
- VectorFusion reference: https://arxiv.org/abs/2211.11319
- Main landscape: ../competitors.md
