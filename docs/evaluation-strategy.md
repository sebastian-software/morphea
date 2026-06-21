# Evaluation Strategy

Date: 2026-06-17

This document defines how Morphea should evaluate pixel-to-vector quality. The core problem is multi-objective: a result can look correct but be uneditable, or be beautifully structured but visibly wrong. Evaluation must therefore measure fidelity, topology, editability, semantic structure, and robustness separately.

Rendered pixel comparison is required, but it is not sufficient. Morphea uses multi-metric quality gates: visual fidelity must pass, and structurally poor SVGs can still fail even when they render similarly.

## Evaluation Goals

Morphea should answer these questions for every run:

1. Did the rendered SVG match the source raster?
2. Did it preserve topology: holes, counters, cutouts, separations, containment, alpha edges, and occlusions?
3. Did it recover editable structure: primitives, strokes, groups, layers, and repeated symbols?
4. Did it avoid excessive nodes and tiny artifact paths?
5. Did it choose the right local strategy for each region?
6. Did AI proposals help, harm, or do nothing?
7. Is the output stable under resolution, antialiasing, compression, and palette changes?
8. Did it avoid turning sampling artifacts into fake geometry?

Early evaluation should be high-quality first. Clean high-resolution raster inputs are the first quality gate because they expose core reconstruction failures without making antialiasing and low-resolution ambiguity the dominant problem.

Synthetic metrics are required but not sufficient for release confidence. A real-world qualitative regression set should be a blocking release gate once the first vectorizer exists, even when construction ground truth is unavailable.

## Corpus Types

### 1. Synthetic Ground Truth Corpus

Primary benchmark.

Generated SVG scenes are rendered into raster inputs. The generator preserves original scene structure and labels. This makes it possible to evaluate both appearance and intended construction.

Initial priority:

- `512x512`: primary quality gate
- `256x256`: normal MVP benchmark
- `128x128`: secondary robustness tier
- `64x64` and below: later ambiguity and degradation tests

Use for:

- automated regression tests
- training data
- ablation studies
- metric development
- CI-friendly benchmark subsets

### 2. Hand-Curated Golden Fixtures

Small, manually designed SVG/raster pairs that represent important edge cases.

Use for:

- high-signal regression tests
- debugging geometry failures
- documenting expected behavior
- validating specific algorithmic changes

### 3. Real-World Regression Set

Real icons, logos, badges, screenshots, scans, and illustrations with clear licenses or internal permission.

Use for:

- qualitative inspection
- product realism checks
- robustness evaluation
- comparison against baseline tools where legally allowed

These samples usually lack construction ground truth, so they should not be the main source for editability metrics.

Use them as release gates for obvious visual failures, unacceptable path explosion, editor-cleanup burden, confidence/report quality, and synthetic-vs-real metric drift.

The real-world qualitative gate contract lives in
`fixtures/qualitative/manifest.json` and is validated with `morphea fixtures
qualitative-check`. Approved samples must carry source, license, permission, and
artifact metadata; the check remains not release-ready until curated approved
samples exist.

### 4. Competitor Comparison Set

Optional legal-reviewed set for comparing outputs from VTracer, Potrace, Inkscape, Illustrator, Vector Magic, PowerTRACE, Vectorizer.AI, Recraft, Kittl, VectorEZ, and similar tools.

Use carefully:

- respect product terms
- do not use restricted outputs for training
- do not publish benchmark claims without legal review and reproducible methodology
- store metadata about tool version, settings, and date

## Test Families

### Flat Icon Basics

Purpose: verify the deterministic MVP.

Cases:

- single filled circle, ellipse, rectangle, rounded rectangle, polygon
- compound paths with holes, counters, and cutouts
- same-color disconnected components
- nested shapes
- alpha background
- antialiased hard edges

Required metrics:

- pixel error
- edge error
- primitive recovery rate
- straight-edge error
- corner preservation
- node count
- topology match

### Layer and Occlusion

Purpose: test whether Morphea reconstructs complete shapes rather than tracing visible remainders.

Cases:

- circle behind rectangle
- badge ring behind text strip
- overlapping petals
- icon mark with clipped highlight
- hidden parts of repeated motifs

Required metrics:

- layer order accuracy
- amodal mask IoU
- visible mask IoU
- primitive parameter error
- editability score

### Stroke and Centerline

Purpose: test true stroke reconstruction instead of narrow filled outlines.

Cases:

- monoline icons
- variable-width strokes
- rounded caps and joins
- signatures and simple sketches
- technical line drawings

Required metrics:

- centerline distance
- stroke width error
- cap/join classification
- filled-outline false-positive rate
- editable-stroke preservation rate
- render error

### Repetition and Symmetry

Purpose: test symbol/group recovery.

Cases:

- radial stars
- flower petals
- dot grids
- mirrored logo marks
- repeated decorative elements

Required metrics:

- instance detection precision/recall
- transform parameter error
- symbol reuse ratio
- render error after symbolization
- group purity
- useful group hierarchy score

### Deferred Material Regions

Purpose: detect gradients, shadows, and alpha-heavy regions so the shape-first MVP does not explode them into many tiny paths. Simple rectangular linear/radial gradient, uniform-alpha transparency, and radial-alpha ellipse shadow reconstruction are gated vectorize cases; broader highlights, textures, raster islands, and freeform-gradient reconstruction remain later phases.

Cases:

- linear gradients
- radial gradients
- drop shadows
- soft highlights
- semi-transparent overlays

Required metrics:

- deferred-material classification accuracy
- alpha error
- raster fallback or unsupported-region area
- path explosion penalty

### Palette, Background, and Ignore-Color Constraints

Purpose: test whether palette constraints improve segmentation without hiding real details.

Cases:

- clean logos with known small palettes
- compressed logos with false antialias/compression colors
- solid background that should be ignored
- same-color background that should remain a real shape
- custom palette constraints with one intentionally wrong hint

Required metrics:

- palette color count error
- false-color suppression
- palette constraint adherence
- background/ignore-color classification accuracy
- render error against unconstrained and constrained candidates

### Text-Like Regions

Purpose: avoid misrepresenting letters as arbitrary blobs when text strategy is needed.

Cases:

- simple wordmarks
- single letters
- icon labels
- outlined text
- partially occluded glyph-like shapes

Required metrics:

- text-like classification accuracy
- glyph/path topology match
- editability mode behavior
- letterform grouping quality without OCR
- optional recognized-text metadata accuracy only if a later OCR subsystem is enabled

### Raster-Unsuitable Regions

Purpose: ensure photos/textures do not destroy SVG quality.

Cases:

- tiny photographic inset
- noisy scan patch
- texture fill
- detailed raster illustration region

Required metrics:

- raster fallback decision accuracy
- path count avoided
- local render error
- mode-dependent behavior

## Core Metrics

Product-level thresholds are still expected to evolve as the corpus expands, but
the first M1/M3 baseline gates now exist. Golden `expected_metrics.json` files
carry strict self-render gates, topology gates, baseline-vectorize gates, and
expected primitive metadata. Smoke commands add current default gates for raster
evidence and editable vectorization.

| Metric | Direction | Initial value policy |
| --- | --- | --- |
| pixel error | max | self-render gates use `0.0`; current baseline-vectorize gates use fixture values such as `0.001`; editable smoke scales the `0.001` reference by input size |
| edge error | max | self-render gates use `0.0`; current baseline-vectorize gates use fixture values such as `0.04` |
| visible mask IoU | min | `analyze smoke` defaults to `0.99` at `512x512` and scales lower for smaller committed inputs |
| primitive recovery | min | editable smoke defaults to `1.0`; faithful smoke reports without blocking |
| group recovery | min | editable smoke defaults to `1.0`; faithful smoke reports without blocking |
| stroke recovery | min | editable smoke defaults to `1.0`; faithful smoke reports without blocking |
| stroke detail recovery | min | editable smoke defaults to `1.0` for source-size stroke width, caps, joins, point count, and centerline points scaled to each input; faithful smoke reports without blocking |
| symmetry recovery | min | editable smoke defaults to `1.0` for expected vertical-reflection stroke symmetry candidates; faithful smoke reports without blocking |
| cutout recovery | min | editable smoke defaults to `1.0`; faithful smoke reports without blocking |
| node count | max | editable smoke defaults to `64`; baseline-vectorize gates carry per-fixture values |
| path count | max | editable smoke defaults to `16`; baseline-vectorize gates carry per-fixture values |
| centerline distance | max | editable stroke-detail smoke reports max/average pointwise centerline distance and gates it through `stroke_detail_recovery`; richer curve and graph stroke metrics remain later |
| render call count | max | TBD after M1/M3 perf data |
| additional perceptual metric | TBD | research later from concrete Golden or real-world failure cases; do not choose SSIM, LPIPS, or another metric before the current reports show a gap |

### Visual Fidelity

- RGBA pixel error, preferably linearized.
- Perceptual color error in OKLab/Lab.
- Alpha-weighted error.
- Edge-weighted error.
- Artifact-overfit error for unsupported tiny details.
- Unsupported-detail rate below the estimated reliable feature size.
- Local max-error heatmap.

Do not rely on one global pixel score. Logos can fail badly in a tiny region while still scoring well overall.

### Boundary and Geometry Fidelity

- Chamfer distance between source and rendered edges.
- Hausdorff-like outlier distance for sharp failures.
- Straight-edge deviation for boundaries that should be lines.
- Corner preservation score and corner-angle error.
- Arc/circle/ellipse parameter error where ground truth exists.
- Curvature consistency for smooth regular curves.
- False dent/notch rate caused by antialias or compression evidence.
- Boundary normal alignment where available.

### Topology

- connected component count
- hole and counter count
- cutout recovery
- containment tree match
- intersection/overlap relationships
- layer ordering correctness for synthetic data
- compound path vs foreground-shape construction accuracy

### Shape and Primitive Recovery

- primitive type precision/recall
- parameter error for circles, ellipses, rectangles, rounded rectangles, polygons, lines, arcs, and strokes
- transformed primitive recovery
- false curvature on straight edges
- false corner rounding
- boolean/compound path/cutout recovery
- stroke vs filled-outline classification

### Editability

- node count
- path count
- primitive ratio
- centerline stroke ratio
- group purity and useful group hierarchy
- export-profile render parity
- stroke ratio
- group count and group purity
- symbol/instance reuse
- layer count and layer plausibility
- tiny-artifact path count

### Robustness

Run the same source scene through degradations:

- different render sizes
- antialiasing modes
- alpha compositing backgrounds
- JPEG/WebP compression
- blur/noise
- limited palettes
- upscaled/downscaled inputs

Measure metric drift and structural stability.

### Performance

Track compute as part of every report:

- elapsed time
- render-call count
- candidate count
- peak memory where available
- budget settings
- budget-exhausted or truncated-search warnings

Performance thresholds are calibrated after baseline fixture measurements, then enforced in `core` or `nightly` CI tiers.

## Evaluation Report

Every engine run should be able to emit a report. Early shape-understanding runs may emit a `LayerMaskBundle` without final SVG output; full vectorization runs should include both bundle artifacts and SVG/render artifacts.

```text
EvaluationReport {
  input_id
  engine_version
  profile
  source_metadata
  render_metrics
  topology_metrics
  primitive_metrics
  editability_metrics
  ai_proposal_metrics
  timing
  warnings[]
  layer_mask_bundle?
  artifacts[]
}
```

Artifacts should include:

- input raster
- layer-mask bundle directory
- visible segment masks
- layer hypothesis masks
- amodal/full-shape masks
- cutout/hole/counter masks
- uncertainty masks
- segment overlay
- layer overlay
- human review summary
- output SVG when available
- rendered output raster when available
- diff heatmap when available
- edge diff image when available
- JSON scene graph summary when available
- proposal provenance summary

## Layer-Mask Bundle Evaluation

The layer-mask bundle should be evaluable independently from final SVG output.

Metrics:

- visible segment mask IoU
- amodal mask IoU where ground truth exists
- layer hypothesis precision/recall
- cutout/hole/counter mask recovery
- uncertainty calibration
- artifact-vs-geometry flag accuracy
- relationship graph precision/recall
- human-review flag quality

This enables an early implementation milestone: decompose a raster into reviewable masks, overlays, relationships, and a readable explanation before vector fitting is complete.

## Ablations

Ablations should become routine once the first pipeline exists.

Initial ablations:

- deterministic only
- deterministic plus AI masks
- deterministic plus dense features
- deterministic plus primitive fitting
- deterministic plus layer inference
- renderer refinement on/off
- simplification on/off

AI is useful only if it improves measured output or reduces manual correction. The report should track when proposals were accepted, rejected, or harmful.

## CI Strategy

GitHub Actions is the current CI host. The active docs and smoke workflows run:

- `python3 scripts/check_docs_consistency.py`
- `cargo fmt --check`
- `cargo clippy --workspace --all-targets --all-features`
- `cargo test --workspace`
- `cargo run -- fixtures check --generated-output target/fixtures/check-generated --report target/fixtures/check-report.json`
- `cargo run -- fixtures qualitative-check --report target/fixtures/qualitative-check-report.json`
- `cargo run -- eval smoke --baseline-vectorize`
- `cargo run -- analyze smoke`
- `cargo run -- vectorize smoke --profile editable`

The smoke job uploads the fixture drift report, qualitative review manifest
report, smoke `batch_report.json` artifacts, the vectorize compatibility sample,
and vectorize per-case SceneGraph/RegionGraph reports for debugging failed CI
runs.

For local or product-facing deterministic verification, `morphea test
deterministic` runs the same canonical fixture drift, qualitative manifest,
baseline eval, analyze, and editable vectorize gates and writes a single
`deterministic_test_report.json` that records phase timings and links to the
phase reports.

Use tiers:

- `smoke`: the current Golden gates above, runs on every change.
- `core`: larger representative synthetic cases, added only when still cheap enough for CI.
- `perf`: selected fixture timing and render-call budget checks.
- `nightly`: larger synthetic matrix and real regression set.
- `research`: expensive AI/model benchmarks, manual or scheduled.

The next CI work is hardening the existing smoke path and adding generated-sample
or perf tiers only after the current Golden gates stay cheap and stable.

## Initial Eval Milestones

1. Build 50 synthetic flat-icon fixtures.
2. Implement initial layer-mask bundle export.
3. Build 20 occlusion/layer fixtures.
4. Build 20 stroke/centerline fixtures.
5. Implement render-diff and edge-diff reports.
6. Implement node/path/primitive editability metrics.
7. Implement straight-edge, corner-preservation, and arc-recovery metrics.
8. Implement artifact-overfit and unsupported-detail metrics.
9. Add a real-world qualitative set with licensing notes.
10. Add AI ablation reporting once proposals exist.

## Open Questions

Open planning questions are tracked centrally in [Open questions](open-questions.md). This document remains the owner for metric definitions and fixture-family evaluation requirements.
