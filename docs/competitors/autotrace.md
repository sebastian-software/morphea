# Competitor Profile: AutoTrace

Date: 2026-06-17

## Summary

AutoTrace is a legacy open-source raster-to-vector conversion tool and historical baseline.

## Core Implementation Idea

Traditional automatic tracing of raster images into vector paths.

## Repository and License

The current canonical source/license status still needs validation before any implementation work uses it. Historical AutoTrace distributions are generally treated as GPL-family references in Morphea planning.

Morphea policy: treat AutoTrace as an algorithm and behavior reference only until license and provenance are confirmed. Do not copy source into Morphea under the current interim policy.

## Why It Matters

AutoTrace is less likely to define the frontier, but it is useful for understanding older algorithmic approaches and regression baselines.

## Implementation Details to Extract

Research tasks:

- locate current repository/source distribution
- inspect supported input/output formats
- inspect centerline or outline tracing behavior
- benchmark on simple line art and silhouettes
- record confirmed license/provenance before any deeper source study

## Strengths to Learn From

- Historical baseline.
- Potentially useful for line/outline tracing comparisons.

## Gaps and Risks

- Older algorithmic approach.
- Not focused on semantic grouping or modern editability expectations.

## Benchmark Role

Low-priority legacy baseline.

## Sources

- Comparison reference: https://en.wikipedia.org/wiki/Comparison_of_raster-to-vector_conversion_software
- Main landscape: ../competitors.md
