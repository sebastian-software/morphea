# Implementation Milestones

Date: 2026-06-18
Status: Active plan

This document defines the engineering milestone plan for implementing Morphea. The implementation should start with reproducible fixtures and evaluation before attempting full vectorization.

Current completion state is tracked in [Implementation Progress](implementation-progress.md).
For a shorter sorted working view, see [Milestone Plan](milestones/README.md),
[Milestone Done](milestones/done/README.md), and
[Milestone Todo](milestones/todo/README.md). This document describes the intended
milestone order and acceptance bars, not a claim that every listed item is still
unimplemented.

## Summary

Morphea should be built in phases:

```text
repo/runtime foundation
  -> fixtures and evaluator
  -> raster evidence and LayerMaskBundle
  -> baseline shape vectorizer
  -> early occlusion slice (de-risk amodal reconstruction)
  -> topology, layers, strokes, repetition, lettering (interleaved)
  -> optional AI proposal layer
  -> robustness / deferred materials / product surface
```

The first implementation milestone is not "PNG in, SVG out." It is deterministic evaluation: Golden fixtures, renderer-based comparison, metrics, and reports. This keeps later vectorization work measurable and prevents visually plausible but structurally poor output from becoming the baseline.

Execution cadence should favor small cohesive batches over mini-step serial work. Once a fixture family or construction policy is clear, promote roughly three related fixtures or one narrow mechanism plus its fixtures together, then run the relevant drift, smoke, render, topology, editability, docs, and formatting gates before committing the batch. Split the batch only when it fails or starts mixing unrelated behavior.

The second sequencing rule is risk-first within reconstruction. The load-bearing bet is amodal layer reconstruction (ADR 0025), not breadth of single-shape primitive recovery. Following the region-first lesson in the [region-graph roadmap](region-graph-reconstruction-roadmap.md) — region and topology correctness before primitive breadth, because technically green primitive output is worthless if the overall scene does not reconstruct (the predecessor stalled at "0/50" rendered-output acceptance) — a narrow end-to-end occlusion slice (M4a) should be proven before widening M3 primitive families or M5 groups.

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

Logo raster normalization is part of this milestone, not an external
preprocessing script. The Rust core should provide a library-internal
normalizer for vector-like logo/icon rasters that preserves input resolution by
default, uses an optional configurable max-size limit only for performance, and
does not blindly reduce every input to the committed Golden fixture sizes. It
should infer dominant colors dynamically in a perceptual color space, classify
antialias and near-boundary pixels as coverage evidence rather than new
foreground colors, clean small noise components independent of background
color, and treat border-derived background candidates as evidence rather than a
global rule that removes white or any other color. The normalizer may use a
safety cap for palette candidates, but it must not hard-code a target such as
eight colors.

Acceptance:

- Clean Golden fixtures produce stable masks and overlays.
- Reports include visible segment IoU where ground truth exists.
- Segment and overlay artifacts are deterministic across repeated runs.
- Logo-like rasters with thousands of antialias, shadow, or compression colors produce a compact normalized mask bundle without losing intended small details or treating real white geometry as background.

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

Effort: XL. Risk: High. Type: Load-bearing research bet.

This is the core differentiator and the project's biggest risk. It is split so the bet is validated by a narrow vertical slice (M4a) before broad work (M4b), and before widening M3 primitive families or M5 groups.

### M4a: Early Occlusion Slice (vertical, risk-first)

Goal: prove the amodal layer reconstruction bet end-to-end on one case before investing further in breadth.

Implementation:

- Add one occlusion fixture (circle behind rectangle) with amodal-mask and layer-order ground truth.
- Reconstruct the full hidden circle plus the rectangle as two editable layers, not a remainder contour.
- Infer layer order and verify the stacked construction against the input raster.
- Reuse the existing `RegionGraph` and `SceneGraph` paths; do not add a new subsystem.

Acceptance:

- The fixture exports as a full circle plus a rectangle in correct z-order, render-equivalent to the input raster.
- Amodal-mask IoU and layer-order are reported and gated for this fixture.
- The fallback is exercised: when amodal confidence is low, visible-remainder output with an uncertainty flag is produced instead of a silent hidden-shape guess.

Rationale:

- The region-first lesson (region-graph roadmap, RGR0) is that technically green primitive output is worthless if the scene does not reconstruct. Validate the hidden-shape path on one case before widening primitives or groups.

### M4b: Topology and Layer Reasoning (breadth)

Goal: reconstruct SVG structure, not only visible contours, across the topology families.

Implementation:

- Add holes, counters, cutouts, compound paths, foreground/background alternatives, latent gap hypotheses, and same-color ambiguity handling.
- Add general layer ordering.
- Add amodal/full-shape candidates for occluded primitives beyond the M4a case.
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

M4b and M5 are interleaved, not strictly sequential. The simpler M5 work — centerline strokes and single-layer repetition — is independent of M4 and is already in progress. Repetition, symbol, and instance recovery that spans layers or occlusion depends on M4b layer reasoning, so those parts should follow M4b.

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

This phase bundles three concerns with different priorities and dependencies. They are split so they can be prioritized independently; in particular, deferred materials (M7b) likely matter for real logos earlier than degradation robustness (M7a) and can be pulled forward if real-world samples demand it.

Effort: L. Risk: Medium. Type: Productization and robustness.

### M7a: Robustness and Degradation Tiers

Goal: stay reliable on degraded inputs once high-quality fixtures are stable.

- Add low-resolution, compression, blur/noise, and palette degradation tiers.
- Add AI-generated and real-like small-palette logo raster experiments as robustness evidence before promoting any such images to Golden fixtures.
- Degraded fixtures produce reasonable confidence, fallback, or review behavior, while clean high-quality fixtures remain strict quality gates.
- Gate normalized logo-raster output with strict render comparison against the normalized input plus path/node budgets, while keeping comparison against the raw input as an informative diagnostic.

### M7b: Deferred Materials

Goal: detect material regions without exploding them into path noise.

- Detect gradients, shadows, transparency-heavy regions, and raster-unsuitable islands as material regions or raster fallback.
- Reconstruct only narrow gated material cases; classify and defer unsupported material rather than exploding it into path noise.
- Likely higher real-logo value than M7a, so it may be sequenced earlier than the degradation tiers.

### M7c: Product Surface

Goal: make the engine usable as a product.

- Expand batch mode, deterministic test mode, and API-ready reports.
- Add selected export-profile compatibility checks.
- Add a small browser/editor compatibility sample, a curated input/output demo gallery, and a static review entry point from the MVP fixture set as early-warning/product-through artifacts, then expand selected checks later.
- Expose a product-through demo command that generates the current HTML review/gallery artifact set without forking the smoke-gated report path.
- Batch reports are deterministic and suitable for CI artifacts.

## Public Interfaces and Artifacts

Primary CLI commands:

- `morphea fixtures generate`
- `morphea fixtures qualitative-check`
- `morphea eval`
- `morphea analyze`
- `morphea vectorize`
- `morphea vectorize logo-smoke`
- Optional analyze/vectorize controls for logo-raster normalization, such as `--normalize-raster logo`, should route through the Rust core rather than shelling out to image tools.
- `morphea demo html`
- `morphea test deterministic`

Reports that use raster normalization should record the detected palette
candidates, cluster count, background candidate, denoise statistics,
antialias/boundary coverage, input resolution, and whether any performance
scaling was applied. Normalized rasters and masks are review artifacts under
`target/` or smoke outputs; they do not replace the original input raster in a
fixture bundle.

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
- `RasterNormalizer` or an equivalent core model for normalized raster evidence and provenance.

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
- normalized-logo render parity and path/node budgets
- stroke metrics
- grouping quality
- export-profile render parity

## Implementation Defaults

- Implementation starts with fixtures and evaluation, not immediate vectorization.
- Working language is English for durable artifacts.
- Clean `512x512` and `256x256` synthetic Golden inputs define the early fixture quality bar, but arbitrary high-resolution logo inputs should not be downscaled unless a configured performance limit requires it.
- `resvg` is the canonical renderer for MVP evaluation.
- Low-resolution ambiguity, photos, broad/freeform gradients, broad shadows, and texture-like material effects are later robustness phases.
- Palette reduction is segmentation evidence, not a final export-only step; dynamic palette inference and denoise should happen before mask extraction when the logo-raster normalizer is enabled.
- Commits should remain small and use Conventional Commits.
