# Competitor Profile: Potrace

Date: 2026-06-17
URL: https://potrace.sourceforge.net/

## Summary

Potrace is a foundational open-source raster-to-vector converter for bitmapped images. It is widely used and integrated into other tools such as Inkscape.

## Core Implementation Idea

Binary bitmap contour tracing followed by polygon/curve optimization.

## Why It Matters

Potrace is one of the best baselines for clean black-and-white shape tracing. Even if the project needs full-color, segment-level reconstruction, each segment mask can still benefit from Potrace-like contour extraction and curve fitting ideas.

## Repository and License

- Project: https://potrace.sourceforge.net/
- License: GPL-2.0-or-later for Potrace; non-GPL commercial licensing exists through Potrace Professional.
- Morphea policy: treat Potrace as an algorithm and behavior reference unless the project explicitly chooses GPL compatibility. Do not copy GPL source into Morphea under the current interim policy.

## Implementation Details to Extract

High-value areas:

- bitmap decomposition into paths
- contour orientation and hole handling
- polygon approximation
- curve fitting
- corner handling
- path simplification parameters
- behavior on noisy masks

## Strengths to Learn From

- Mature and well-studied algorithm.
- Strong binary mask tracing.
- Useful for clean silhouettes and per-segment masks.
- Widely integrated and easy to benchmark.

## Gaps and Risks

- Core model is black-and-white.
- Color requires external decomposition into layers/masks.
- Does not infer semantic groups, hidden shapes, or layers.

## Benchmark Role

Foundational binary tracing baseline and possible implementation reference for mask-to-path conversion.

Implementation reference means concepts, papers, behavior, and tests. Source copying is out of scope unless licensing is revisited.

## Sources

- Project page: https://potrace.sourceforge.net/
- Wikipedia overview: https://en.wikipedia.org/wiki/Potrace
- Main landscape: ../competitors.md
