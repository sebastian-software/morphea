# RFC: Synthetic Fixture Corpus

Date: 2026-06-17
Status: Proposed

## Summary

Morphea should build a deterministic synthetic fixture corpus for icons, logos, and combination graphics before implementing broad photo or low-resolution support. The corpus should include a small committed Golden set for stable regression testing and a larger generated matrix that is reproducible from generator version, fixture id, and seed.

This RFC defines the scope, shape families, file policy, and first fixture set.

Implementation snapshot: the current committed seed contains 221 Golden fixtures.
Continue growing beyond the proposed first-batch target in small reviewable
thematic promotions while M1/M2/M3/M4 gates stabilize. Once policy and
construction family are clear, a promotion may contain a small cohesive batch,
usually around three related fixtures or one narrow mechanism plus its fixtures,
instead of forcing a separate implementation/test/commit cycle for every single
fixture. The seed now includes simple linear-gradient, radial-gradient,
soft-shadow, transparency, linear-gradient-with-foreground-shape, and raster-unsuitable island material fixtures,
including separated same-color foreground-components and non-white foreground-fill cases,
clean horizontal/vertical semicircle and quadrant quarter arc stroke fixtures
plus an expected freeform centerline-stroke fallback fixture,
foreground-over-rectangle layer fixtures including triangle, pentagon, hexagon,
star, and non-axis/symmetric polygon layer cases, foreground-over-ellipse layer
fixtures including circle, ellipse, rectangle, triangle, pentagon, and star
foregrounds,
foreground-over-circle layer fixtures including circle, ellipse, rectangle,
triangle, pentagon, and star foregrounds, narrow
circle/ellipse occlusion fixtures across rectangle, circle, and ellipse
foreground occluders,
same-color overlap ambiguity fixtures including orthogonal polygon unions,
abutting same-color export-equivalence fixtures,
same-color repeated block/dot/ellipse grid instance fixtures,
same-color repeated triangle/hexagon/star grid instance fixtures,
same-color repeated-triangle instance and non-instance fixtures, vertical
same-color repeated hexagon, pentagon, and star instance fixtures, nonuniform
same-color repeated hexagon, pentagon, and star non-instance fixtures, a
synthetic multicolor icon/wordmark logo, synthetic icon/curved-wordmark logo,
synthetic multicolor wordmark, synthetic tricolor wordmark, synthetic accent
wordmark, synthetic multi-accent wordmark, synthetic mixed-accent wordmark,
synthetic variable-spacing wordmark, synthetic rounded-counter wordmark, synthetic
polygon-counter wordmark, synthetic ellipse-counter wordmark, synthetic mixed-counter wordmark, synthetic cross-counter wordmark, synthetic star-counter wordmark, synthetic lobe-bridge wordmark, synthetic slot-counter
wordmark, a real-white-shape
background distinction fixture, and narrow low-resolution,
palette-reduced, JPEG-compressed, noisy, and blurred circle, ellipse, rectangle,
and polygon degradation fixtures.

## Goals

- Provide stable regression tests for high-quality raster inputs.
- Generate images where intended SVG structure is known.
- Test visual fidelity, topology, primitives, strokes, grouping, layering, palette handling, and editability.
- Keep the repository reviewable by committing only a curated subset of generated artifacts.
- Make larger fixture matrices deterministic and reproducible without committing every generated PNG and mask.

## Primary Scope

The first corpus targets vector-like raster sources:

- icons
- logos
- logo marks
- badges
- labels
- simple illustrations
- UI symbols
- icon-plus-wordmark combinations
- logo-plus-badge combinations
- geometric compositions with a small palette

The corpus should start with clean high-quality renders:

- `512x512` as the primary quality gate
- `256x256` as the normal MVP benchmark
- `128x128` as a secondary robustness tier

Low-resolution, noisy, compressed, scanned, and photo-like cases are later robustness tiers, not the first quality gate.

## Out of Scope for the First Corpus

- arbitrary photographs
- detailed natural images
- broad/freeform gradient reconstruction
- exact font recognition
- OCR requirements
- large real-world scraped datasets
- competitor output snapshots
- exhaustive degradation matrices committed to git

## Corpus Structure

Use two fixture classes.

### Golden Fixtures

Golden fixtures are committed to git and used for stable regression tests.

They should be small, curated, human-reviewable, and intentionally boring enough that failures are easy to diagnose.

Recommended committed files:

```text
fixtures/golden/<fixture_id>/
  source.svg
  input-512.png
  input-256.png
  ground_truth.json
  expected_metrics.json
  preview.png
```

Optional committed files for selected cases:

```text
  masks/
    visible_shape_000.png
    amodal_shape_000.png
    stroke_centerline_000.png
  overlays/
    structure.png
    labels.png
```

Start with 30-80 Golden fixtures. Keep the first batch closer to 30 so changes are easy to review.

### Generated Matrix

The generated matrix is not committed as full artifact output. It is regenerated locally or in CI from specs and seeds.

Committed files:

```text
fixtures/generated/
  manifest.json
  seeds.json
  generator_version.txt
```

Generated files:

```text
target/fixtures/generated/<fixture_id>/
  source.svg
  input-512.png
  input-256.png
  input-128.png
  degraded/
  masks/
  ground_truth.json
  expected_metrics.json
```

Large generated corpora should live in build artifacts, local cache, or future artifact storage. They should not become normal git churn.

## Regression Policy

Regression safety comes from committed Golden fixtures plus deterministic generated fixtures.

Golden fixtures catch:

- visual regressions in stable examples
- broken primitive fitting
- lost holes/cutouts
- wrong stroke strategy
- path explosion
- unexpected node count increases
- broken export profiles

Generated matrix catches:

- broad randomized failures
- sensitivity to transforms, palette, and layout
- degradation robustness
- rare interactions across features

Expected metrics should be committed for Golden fixtures. Do not rely on committed images alone.

Example expected metric policy:

```text
expected_metrics.json {
  fixture_id,
  profile,
  max_pixel_error,
  max_edge_error,
  expected_primitives[],
  expected_topology,
  max_path_count,
  max_node_count,
  min_primitive_ratio,
  required_groups[],
  allowed_alternatives[]
}
```

## Shape Families

The generator must track distribution coverage so synthetic success does not become self-overfitting. Each fixture family should record which known real-world construction pattern it covers, and the corpus should periodically compare synthetic failures against real-world qualitative failures.

Coverage dimensions:

- boolean marks and cutouts
- rotational and mirror symmetry families
- repeated symbol families
- stroke topologies and caps/joins
- counters and hole motifs
- latent gaps and near-touching shapes
- same-color overlap ambiguity
- palette-constrained logos
- icon-plus-wordmark layouts
- deferred material regions

### 1. Primitive Icons

Purpose: prove that clean primitives do not degrade into noisy paths.

Fixtures:

- circle
- ellipse
- rectangle
- rounded rectangle
- pill
- triangle
- regular polygon
- star
- ring
- arc
- arrow
- simple icon made from 2-5 primitives

Must test:

- primitive recovery
- straight lines
- arcs and curves
- corner preservation
- transformed primitives
- node count limits

### 2. Logo Marks

Purpose: test constructed geometric marks with real logo-like structure.

Fixtures:

- monogram-like mark without OCR requirement
- geometric leaf/drop mark
- shield or badge mark
- symmetric mark
- repeated petal or radial mark
- same-color overlapping shape ambiguity
- negative-space mark

Must test:

- grouping
- symmetry
- latent gaps
- negative space
- shape completion behind occluders
- same-color ambiguity

### 3. Icon and Wordmark Combinations

Purpose: test layout and grouping without OCR.

Fixtures:

- icon left plus wordmark-like pseudo letters
- icon above label block
- badge plus initials
- outlined lettering-like group
- serif-like pseudo letterforms
- letter holes/counters

Must test:

- lettering-like grouping
- word-like grouping
- counters and holes
- baseline alignment
- icon/wordmark group separation
- no OCR dependency

### 4. Layering and Occlusion

Purpose: test reconstruction of full hidden shapes.

Fixtures:

- circle behind rectangle
- ring behind banner
- petal behind central disk
- clipped highlight over base shape
- foreground same-color bridge that may hide a gap
- cutout versus foreground-background construction

Must test:

- visible and amodal masks
- layer order
- cutout recovery
- full-shape inference
- topology match

### 5. Strokes and Centerlines

Purpose: make centerline recovery a regression-tested differentiator.

Fixtures:

- monoline checkmark
- stroked icon with round caps
- stroked icon with square caps
- stroked polyline with miter joins
- simple signature-like curve
- variable-width stroke
- stroke overlapping a filled icon

Must test:

- centerline distance
- stroke width error
- cap/join classification
- stroke preservation versus filled outline

### 6. Palette and Background Constraints

Purpose: test color evidence and background handling.

Fixtures:

- clean two-color logo
- three-color logo with antialias colors
- solid background to ignore
- transparent background
- same-color background that is a real shape
- noisy/compressed palette-constrained logo

Must test:

- palette recovery
- false-color suppression
- ignore-color handling
- background versus shape distinction
- alpha handling

### 7. Export Profile Equivalence

Purpose: test that internal reconstruction can support multiple SVG outputs.

Fixtures:

- same icon as stacked shapes
- same icon as abutting regions
- same icon as cutout/compound paths
- stroke-preserving versus outline-expanded export
- primitive-preserving versus path-normalized export

Must test:

- render parity
- editability differences
- topology stability
- profile-specific node/path counts

### 8. Deferred Materials

Purpose: ensure the shape-first MVP detects material regions without path explosion.

Fixtures:

- simple linear gradient region
- simple radial gradient region
- soft shadow behind badge
- transparent highlight
- texture-like island inside otherwise flat icon

Must test:

- deferred-material labeling
- path explosion avoidance
- raster fallback eligibility
- no false palette explosion

## First Golden Batch

Start with 36 committed Golden fixtures:

The current seed covers 15 of the intended direction and intentionally stops
short of the full list. Do not rename the current fixtures to match these
example IDs just for taxonomy; promote additional cases when they have current
`manifest.json`, `ground_truth.json`, `expected_metrics.json`, and useful smoke
coverage.

```text
primitive-circle-001
primitive-ellipse-001
primitive-rect-001
primitive-rounded-rect-001
primitive-pill-001
primitive-polygon-001
primitive-star-001
primitive-ring-001
primitive-arc-001
primitive-arrow-001
transform-rotated-rect-001
transform-skewed-badge-001
logo-negative-space-001
logo-radial-petals-001
logo-symmetric-mark-001
logo-same-color-overlap-001
combo-icon-wordmark-001
combo-badge-initials-001
lettering-serif-like-001
lettering-counters-001
layer-circle-behind-rect-001
layer-ring-behind-banner-001
layer-clipped-highlight-001
gap-latent-subpixel-001
cutout-foreground-equivalence-001
stroke-checkmark-round-001
stroke-polyline-miter-001
stroke-variable-width-001
stroke-signature-curve-001
palette-two-color-001
palette-antialias-colors-001
background-ignore-color-001
background-real-shape-001
export-stacked-vs-abutting-001
export-stroke-vs-outline-001
material-linear-gradient-deferred-001
```

## Fixture Manifest Requirements

Every fixture should include:

- stable `fixture_id`
- `scene_family`
- `generator_version`
- `seed`
- intended viewport
- committed render sizes
- palette
- shapes and groups
- expected topology
- expected strategies
- acceptable alternatives
- artifact/degradation metadata
- license/source note

## Commit Policy

Commit:

- RFC and fixture plan
- generator code
- schema files
- seeds and manifests
- the current 221-fixture Golden seed and small thematic promotions beyond the first batch
- expected metrics for Golden fixtures
- small preview images for review

Do not commit by default:

- full generated matrices
- every degraded PNG
- large mask bundles for every generated fixture
- competitor outputs
- generated caches
- Git LFS pointers for the current small Golden seed

Allow exceptions when a generated artifact is needed to debug or lock a critical
regression. Revisit Git LFS only before adding substantially larger PNG, mask,
real-world, or degraded corpus artifacts.

## Implementation Phases

1. Define schema for `ground_truth.json` and `expected_metrics.json`.
2. Build minimal generator for the first 10 primitive Golden fixtures.
3. Add render step for `512x512` and `256x256`.
4. Add expected metrics and a basic fixture loader.
5. Expand beyond the first 36-fixture Golden batch with narrow green thematic batches.
6. Add generated matrix manifest and seeds.
7. Add CI tiers: smoke Golden set, full Golden set, generated sample.
8. Add degradation tiers only after clean high-quality fixtures are stable.

## Open Questions

Open planning questions are tracked centrally in [Open questions](open-questions.md). This RFC owns fixture-corpus scope and commit policy; project-level decisions should be mirrored in the central tracker.
