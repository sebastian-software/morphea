# M1 Done: Fixtures and Evaluation

Date: 2026-06-22
Status: Seeded and actively growing

## Implemented or Seeded

- Golden fixture generator.
- 213 committed fixture bundles.
- `source.svg`, raster inputs, masks, ground truth, expected metrics, and
  previews for generated fixtures.
- Fixture drift checks.
- `eval` and `eval smoke --baseline-vectorize` report output.
- Stable batch report artifacts for CI/API-style consumers.
- A qualitative gate contract that can summarize release-gate state.

## Covered Fixture Families

- Primitive and transformed primitive shapes.
- Strokes, repetition, and same-color ambiguity.
- Export equivalence, configured backgrounds, cutouts, foreground/background
  layers, and occlusion cases.
- Materials, degradation cases, generated-logo robustness, and first synthetic
  logo/logotype fixtures.

## Still Open Elsewhere

Curated real-world or licensed qualitative samples are intentionally still in
the todo view until source, license, and permission metadata are explicit.
