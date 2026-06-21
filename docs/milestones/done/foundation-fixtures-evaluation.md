# M0-M1 Done

Date: 2026-06-21
Status: Implemented seed, still evolving

## M0 Repository and Runtime Foundation

Implemented:

- Rust workspace and CLI skeleton.
- Shared schemas and report contracts.
- Fixture validation and deterministic fixture drift checks.
- Runtime contracts, tests, and GitHub Actions smoke workflow.

## M1a Fixture Generator and Schemas

Seeded:

- The Golden generator emits 199 committed fixture bundles.
- Covered families include primitives, strokes, repetition, same-color
  ambiguity, export equivalence, lettering/icon-wordmark groups, configured
  backgrounds, materials, cutouts, foreground/background layers, degradation
  cases, occlusion cases, and first synthetic logo/logotype fixtures.

## M1b Evaluation Harness

Seeded:

- `eval` and `eval smoke --baseline-vectorize` render with `resvg`.
- Reports compare raster metrics, emit artifacts, and gate the committed Golden
  set.
- Smoke output includes stable batch reports for CI/API-style consumers.
