# Competitor Profile: SAMVG

Date: 2026-06-17
URL: https://arxiv.org/abs/2311.05276

## Summary

SAMVG is a research method for multi-stage image vectorization using the Segment Anything Model.

## Core Implementation Idea

Segmentation-first vectorization: use SAM to generate dense segmentation, then identify missing components and add detailed components to the SVG.

## Why It Matters

SAMVG directly supports the project's decision to classify and vectorize at segment level rather than globally classifying the whole image.

## Implementation Details to Extract

Research tasks:

- read paper in detail
- identify segmentation filtering method
- inspect how dense segmentation maps are selected
- inspect missing-component recovery stage
- inspect SVG construction process
- extract evaluation datasets and metrics
- check for released code or reproducibility notes

## Strengths to Learn From

- Segmentation-first framing.
- Uses general-purpose segmentation as a vectorization prior.
- Relevant for mixed images and complex artwork.

## Morphea Decision

Adapt the segmentation-first framing, but keep SAM-like masks as proposals. They should compete with deterministic color, edge, topology, and primitive evidence instead of becoming final segments by authority.

## Gaps and Risks

- Research method may not be production-ready.
- Segment quality may depend heavily on SAM behavior.
- Need to evaluate editability, not only visual fidelity.

## Benchmark Role

Research priority for segmentation-guided architecture.

## Sources

- Paper: https://arxiv.org/abs/2311.05276
- Main landscape: ../competitors.md
