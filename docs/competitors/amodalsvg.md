# Competitor Profile: AmodalSVG

Date: 2026-06-17
URL: https://arxiv.org/abs/2604.10940

## Summary

AmodalSVG is a research framework for amodal image vectorization via semantic layer peeling.

## Core Implementation Idea

Reconstruct semantically complete object layers, including occluded regions, before vectorizing them into editable SVG layers.

## Why It Matters

This is extremely aligned with the project's distinction between `visibleMask` and `inferredFullShape`. It treats occlusion as a first-class vectorization problem rather than tracing only visible pixels.

## Implementation Details to Extract

Research tasks:

- read paper in detail
- study Semantic Layer Peeling
- study hybrid inpainting for completing occluded layers
- study Adaptive Layered Vectorization
- extract primitive budget/error budget strategy
- inspect code if released
- compare definitions of amodal layers with our SceneGraph model

## Strengths to Learn From

- Explicit semantic layer decomposition.
- Full hidden-shape reconstruction.
- Object-level vector editability goal.
- Error-budget-driven vectorization.

## Morphea Decision

Adapt the visible-vs-amodal distinction and layer-hypothesis reporting, but require conservative confidence reporting. Hidden geometry should be accepted when evidence is strong, represented as an alternative when underdetermined, and rejected when it would hallucinate brand-critical structure.

## Gaps and Risks

- Research code may not be available or production-ready.
- Inpainting may hallucinate geometries that are plausible but brand-incorrect.
- Needs strict renderer and topology validation for logos.

## Benchmark Role

Highest-priority research reference for layer inference and occlusion reconstruction.

## Sources

- Paper: https://arxiv.org/abs/2604.10940
- Main landscape: ../competitors.md
