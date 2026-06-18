# Implementation Milestones

Date: 2026-06-18
Status: Active plan

This document defines the engineering milestone plan for implementing Morphea. The implementation should start with reproducible fixtures and evaluation before attempting full vectorization.

Current completion state is tracked in [Implementation Progress](implementation-progress.md). This document describes the intended milestone order and acceptance bars, not a claim that every listed item is still unimplemented.

## Summary

Morphea should be built in phases:

```text
repo/runtime foundation
  -> fixtures and evaluator
  -> raster evidence and LayerMaskBundle
  -> baseline shape vectorizer
  -> topology and layer reasoning
  -> strokes, repetition, and lettering groups
  -> optional AI proposal layer
  -> robustness and product surface
```

The first implementation milestone is not "PNG in, SVG out." It is deterministic evaluation: Golden fixtures, renderer-based comparison, metrics, and reports. This keeps later vectorization work measurable and prevents visually plausible but structurally poor output from becoming the baseline.

## Milestone M0: Repository and Runtime Foundation

Goal: create the runnable project skeleton and stable data contracts.

Effort: M. Risk: Medium. Type: Engineering foundation.

Implementation:

- Create the initial Rust workspace for the deterministic core.
- Create a Python research/generator area for fixture generation and later AI proposal experiments.
- Add a CLI skeleton with commands for fixture generation, evaluation, analysis, and vectorization.
- Add shared data formats for fixture manifests, ground truth, expected metrics, evaluation reports, layer-mask bundles, correction operations, scene graphs, and export profiles.
- Pin the canonical renderer dependency around `resvg`.
- Keep local and CI behavior deterministic.

Initial CLI shape:

```text
morphea fixtures generate
morphea eval
morphea analyze
morphea vectorize
```

Acceptance:

- The CLI can validate fixture metadata.
- The CLI can emit an empty but schema-valid `EvaluationReport`.
- Rust tests cover schema serialization/deserialization for the core report types.

## Milestone M1: Synthetic Fixture Corpus and Evaluation Harness

Goal: make quality measurable before vectorization.

Effort: L. Risk: Medium. Type: Engineering foundation with fixture-design risk.

Split M1 into two tracks:

- M1a fixture generator and schemas: minimal primitive generator, `ground_truth.json`, `expected_metrics.json`, deterministic seeds.
- M1b evaluation harness: `resvg` render comparison, metrics, heatmaps, and report output.

Implementation:

- Implement the first Golden fixture generator for clean high-quality icons, logos, and combination graphics.
- Start with the minimum ground truth needed for the first 10 primitive fixtures: visible mask, primitive parameters, topology, expected strategy, and basic metrics.
- Defer amodal masks, centerline masks, and degradation matrix generation until their fixture families are exercised.
- Generate and commit the first Golden fixtures at `512x512` and `256x256`.
- Produce `source.svg`, `input-512.png`, `input-256.png`, `ground_truth.json`, `expected_metrics.json`, and `preview.png`.
- Implement render comparison using `resvg`.
- Emit pixel diff, edge diff, local max error, and heatmap artifacts.
- Implement initial structural checks from ground truth: primitive expectation, topology count, node/path thresholds as placeholders until vectorization exists.

Acceptance:

- `morphea eval fixtures/golden/...` produces deterministic `EvaluationReport` JSON.
- Evaluation fails when expected metrics are violated.
- A smoke set of 5-10 primitive Golden fixtures runs locally.

Fallback:

- If fixture generation becomes the bottleneck, hand-author the first 5-10 primitive Golden fixtures and keep the generator scoped to reproducing them deterministically.

## Milestone M2: Raster Evidence and LayerMaskBundle Baseline

Goal: understand the raster before vector fitting.

Effort: L. Risk: Medium. Type: Engineering foundation.

Implementation:

- Implement image loading and normalization.
- Add alpha and background handling.
- Add palette candidates and palette constraint provenance.
- Estimate antialias/coverage evidence and effective-resolution metadata.
- Implement connected components per palette/material candidate.
- Emit a `LayerMaskBundle` with visible segments, uncertainty, ignored background, palette assignment, and artifact-risk overlays.
- Add `CorrectionOperation` as an operation log, without UI.

Acceptance:

- Clean Golden fixtures produce stable masks and overlays.
- Reports include visible segment IoU where ground truth exists.
- Segment and overlay artifacts are deterministic across repeated runs.

## Milestone M3: Baseline Shape Vectorizer

Goal: produce useful SVG for simple flat icons and logos.

Effort: L. Risk: Medium. Type: Engineering plus geometry risk.

Implementation:

- Convert flat-fill segment masks into SVG paths using deterministic contour extraction.
- Add candidates for lines, corners, arcs, circles, ellipses, rectangles, rounded rectangles, polygons, rings, stars, and transformed primitives.
- Score candidates with renderer verification and editability costs.
- Build an internal `SceneGraph` before export.
- Export `faithful` and `editable` SVG profiles.

Acceptance:

- Primitive Golden fixtures pass visual gates.
- Primitive and transformed-primitive structural gates pass where ground truth exists.
- Output avoids path explosion on clean high-quality inputs.

## Milestone M4: Topology, Negative Space, and Layer Reasoning

Goal: reconstruct SVG structure, not only visible contours.

Effort: XL. Risk: High. Type: Load-bearing research bet.

Implementation:

- Add holes, counters, cutouts, compound paths, foreground/background alternatives, latent gap hypotheses, and same-color ambiguity handling.
- Add simple layer ordering.
- Add amodal/full-shape candidates for occluded primitives.
- Compare stacked, abutting, and cutout export policies where fixtures define equivalent alternatives.
- Report why a construction won: render error, topology, editability, or fallback.

Acceptance:

- Layer and occlusion Golden fixtures pass topology checks.
- Render gates remain strict for high-quality fixtures.
- Reports include selected construction and rejected alternatives.

Fallback:

- If amodal completion is unreliable, ship visible-remainder output with uncertainty flags and review overlays rather than silently accepting hidden-shape guesses.

## Milestone M5: Strokes, Repetition, and Lettering Groups

Goal: recover editability beyond filled shapes.

Effort: L. Risk: High. Type: Engineering plus research.

Implementation:

- Add centerline stroke candidates with width, caps, joins, and fallback filled outlines.
- Add symmetry and repetition detection.
- Add symbol and instance candidates.
- Add lettering-like grouping without OCR: baselines, counters, spacing, pseudo-word groups, and icon/wordmark separation.

Acceptance:

- Stroke fixtures prefer editable strokes when valid.
- Repeated elements are grouped or represented as instances where supported.
- Lettering-like fixtures are grouped without requiring recognized text.

Fallback:

- If centerline confidence is low, export filled outlines and record a stroke-reconstruction warning.
- If lettering grouping is weak, preserve geometry and expose low-confidence group suggestions only.

## Milestone M6: AI Proposal Layer

Goal: add optional AI assistance without making AI the authority.

Effort: XL. Risk: High. Type: Research integration.

Implementation:

- Add a Python proposal provider interface.
- Support masks, dense features, grouping hints, primitive priors, and repair suggestions.
- Import AI proposals into the Rust core as structured hypotheses.
- Keep deterministic-only execution fully supported.
- Add ablation reporting for deterministic-only versus deterministic-plus-AI runs.

Acceptance:

- AI proposals can improve a result or be rejected by the same scoring pipeline.
- Reports show accepted, rejected, and harmful proposals.
- Core smoke tests pass with AI disabled.

Fallback:

- Keep AI disabled by default until ablations show measurable improvement.

## Milestone M7: Robustness, Deferred Materials, and Product Surface

Goal: broaden reliability after high-quality fixtures are stable.

Effort: L. Risk: Medium. Type: Productization and robustness.

Implementation:

- Add low-resolution, compression, blur/noise, and palette degradation tiers.
- Detect gradients, shadows, transparency-heavy regions, and raster-unsuitable islands as deferred material or raster fallback.
- Expand batch mode, deterministic test mode, and API-ready reports.
- Add selected export-profile compatibility checks.
- Add a small browser/editor compatibility sample from the MVP fixture set as an early-warning check, then expand selected checks later.

Acceptance:

- Degraded fixtures produce reasonable confidence, fallback, or review behavior.
- Clean high-quality fixtures remain strict quality gates.
- Batch reports are deterministic and suitable for CI artifacts.

## Public Interfaces and Artifacts

Primary CLI commands:

- `morphea fixtures generate`
- `morphea eval`
- `morphea analyze`
- `morphea vectorize`

Primary committed fixture layout:

```text
fixtures/golden/<fixture_id>/
  source.svg
  input-512.png
  input-256.png
  ground_truth.json
  expected_metrics.json
  preview.png
```

Primary report and model types:

- `EvaluationReport`
- `LayerMaskBundle`
- `SceneGraph`
- `CorrectionOperation`
- `ExportProfile`

## Test and CI Plan

Start with:

- `smoke`: 5-10 primitive Golden fixtures
- `core`: full Golden set from the fixture RFC
- `nightly`: generated matrix and degradation samples
- `research`: AI/model ablations

Quality gates must include:

- rendered pixel metrics
- edge metrics
- topology metrics
- primitive and transformed-primitive recovery
- node and path limits
- stroke metrics
- grouping quality
- export-profile render parity

## Implementation Defaults

- Implementation starts with fixtures and evaluation, not immediate vectorization.
- Working language is English for durable artifacts.
- Clean `512x512` and `256x256` inputs define the early quality bar.
- `resvg` is the canonical renderer for MVP evaluation.
- Low-resolution ambiguity, photos, gradients, and shadows are later robustness phases.
- Commits should remain small and use Conventional Commits.
