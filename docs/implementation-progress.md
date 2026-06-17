# Implementation Progress

Date: 2026-06-18
Status: Active

This document records implementation progress against [Implementation Milestones](implementation-milestones.md). It captures decisions made during implementation when they are too small for an ADR but important for continuation.

## Current Milestone Status

| Milestone | Status | Evidence |
| --- | --- | --- |
| M0 Repository and Runtime Foundation | In progress, runnable | Rust workspace, CLI skeleton, shared schemas, fixture validation, empty `EvaluationReport`, and tests exist. |
| M1a Fixture generator and schemas | Started | `morphea fixtures generate` creates five primitive Golden fixture bundles with SVG, PNGs, ground truth, and expected metrics. |
| M1b Evaluation harness | Started | `eval` renders `source.svg` with `resvg`, compares it against the first fixture raster, reports pixel/local max/edge error, emits gate results, and can emit rendered-source, heatmap, and edge-diff artifacts. |

## Implemented Artifacts

- Rust workspace:
  - `crates/morphea-core`
  - `crates/morphea-cli`
- Python research placeholder:
  - `research/python`
- Fixture root:
  - `fixtures/golden`
- CLI commands:
  - `morphea fixtures generate`
  - `morphea eval`
  - `morphea analyze`
  - `morphea vectorize`
  - `morphea version`
- Shared initial data types:
  - `FixtureManifest`
  - `GroundTruth`
  - `ExpectedMetrics`
  - `EvaluationReport`
  - `SceneGraph`
  - `CorrectionOperation`
  - `ExportProfile`

## Self-Answered Implementation Questions

### Should M0 include real fixture generation?

Yes, but only minimally. The CLI skeleton alone would satisfy part of M0, but M1 depends on committed Golden fixtures. Implementing a tiny M1a generator immediately reduces drift between schema design and real artifacts.

### Should the first generator live in Python or Rust?

For this first pass, Rust is used. The reason is practical: `resvg` is already pinned for the evaluator, so the generator can render deterministic PNGs without adding a Python dependency stack. Python remains reserved for later research generation and AI proposal experiments.

### Should Golden PNGs be committed now?

Yes. The first five fixtures are small and directly support regression testing. Larger generated matrices should remain reproducible but uncommitted until promoted to Golden fixtures.

### Should expected metric values be numeric now?

No. The generated `expected_metrics.json` files include metric names, directions, families, and blocking flags, but numeric thresholds are `null` until M1/M3 produce real baseline measurements.

### Should `morphea eval` fail expected metric gates now?

Not yet. M0 validates fixture metadata and emits a schema-valid report. Gate enforcement belongs to M1b once render comparison and metric values exist.

Current status update: render comparison and report-level pass/fail fields exist. Gates with missing actual or expected values are skipped. Meaningful enforcement still waits for numeric thresholds and more metrics.

## Next Implementation Steps

1. Add numeric thresholds for render-self-comparison gates where safe.
2. Add fixture-level report output conventions for CI artifacts.
3. Expand the Golden smoke set from 5 to 10 primitive cases.
4. Add path/node placeholder extraction once a vector output exists.
5. Replace the initial simple edge metric with a more robust edge metric if it fails real fixture review.
