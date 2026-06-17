# Competitor Profile: StarVector

Date: 2026-06-17
URL: https://arxiv.org/abs/2312.11556

## Summary

StarVector is a multimodal model for generating SVG code from images and text.

## Core Implementation Idea

Use visual/semantic understanding to generate SVG code directly, including primitives beyond generic path curves.

## Why It Matters

StarVector is relevant because it explicitly addresses semantic understanding and primitive use in image-to-SVG generation. It is a useful reference for semantic priors, primitive selection, and evaluation design.

## Implementation Details to Extract

Research tasks:

- read paper in detail
- inspect SVG-Stack dataset construction
- inspect primitive vocabulary and output representation
- inspect SVG-Bench metrics
- compare pixel metrics versus structural metrics
- determine whether code/model are available and usable

## Strengths to Learn From

- Semantic primitive generation.
- Large-scale SVG dataset framing.
- Evaluation beyond raw pixel similarity.
- Directly relevant to text/image-to-SVG tasks.

## Morphea Decision

Watch and mine for primitive vocabulary, hierarchy, and evaluation ideas. Do not use direct SVG code generation as the reconstruction authority for MVP quality gates.

## Gaps and Risks

- Direct SVG code generation may be brittle.
- Validity, exact fidelity, and brand-critical geometry require renderer verification.
- May work better for semantically simple icons/diagrams than exact raster recovery.

## Benchmark Role

Research reference for semantic priors and SVG evaluation.

## Sources

- Paper: https://arxiv.org/abs/2312.11556
- Main landscape: ../competitors.md
