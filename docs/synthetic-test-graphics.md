# Synthetic Test Graphics

Date: 2026-06-17

This document describes how Morphea should efficiently generate its own test graphics for evaluation, training, and debugging. The goal is not to create pretty artwork. The goal is to create controlled SVG scenes whose intended structure is known before they are rasterized.

For corpus scope, commit policy, and the first Golden fixture batch, see [RFC: Synthetic Fixture Corpus](rfc-synthetic-fixture-corpus.md).

## Core Idea

Generate SVG source scenes procedurally, render them under controlled conditions, and preserve a complete ground-truth manifest. Start with high-quality clean raster variants, then add low-resolution and degraded variants as robustness tiers.

```text
Scene template
  -> randomized SVG scene graph
  -> ground-truth labels and masks
  -> rasterization at many settings
  -> degraded raster variants
  -> eval fixture bundle
```

Every generated case should answer:

- What shapes were intended?
- Which visible pixels belong to which original shape?
- Which full shapes are hidden behind occluders?
- Which paths should be primitives, strokes, compound paths, cutouts, groups, symbols, deferred material regions, or raster fallback?
- Which degradation settings produced the input raster?

## Fixture Bundle

Each fixture should be a directory or archive with predictable files:

```text
fixture_id/
  source.svg
  input-512.png
  input-256.png
  input-128.png
  degraded/
    lowres-64.png
    lowres.png
    jpeg-q70.jpg
    webp-q70.webp
    blur-0.75.png
    noisy.png
  ground_truth.json
  masks/
    visible_shape_000.png
    amodal_shape_000.png
    stroke_centerline_000.png
  layer_bundle/
    manifest.json
    review.md
    masks/
      visible_segment_000.png
      layer_hypothesis_000.png
      cutout_000.png
      uncertainty_000.png
    overlays/
      visible_segments.png
      layer_hypotheses.png
      cutouts.png
      uncertainty.png
  previews/
    layers.png
    labels.png
```

`ground_truth.json` should include:

```text
{
  fixture_id,
  generator_version,
  seed,
  scene_family,
  viewport,
  palette,
  rasterization_settings,
  degradation_settings,
  effective_resolution_metadata,
  shapes[],
  groups[],
  symbols[],
  layers[],
  expected_strategies[],
  relationships[]
}
```

## Shape Metadata

Each shape should preserve:

- stable id
- primitive type
- SVG attributes
- transform matrix
- z-index/layer id
- group id
- visible mask id
- amodal mask id
- fill model
- stroke model
- gradient/shadow/filter metadata
- intended vectorization strategy
- acceptable alternative strategies

Example primitive metadata:

```text
ShapeTruth {
  id: "shape_017"
  kind: "circle"
  params: { cx, cy, r }
  fill: "#2f6df6"
  stroke: null
  transform: matrix(...)
  layer: 3
  group: "petal_group"
  visible_mask: "masks/visible_shape_017.png"
  amodal_mask: "masks/amodal_shape_017.png"
  expected_strategy: "primitive-circle"
}
```

## Scene Families

### 1. Primitive Basics

Purpose: validate primitive fitting and path extraction.

Generate:

- circles
- ellipses
- rectangles
- rounded rectangles
- triangles and polygons
- hard-corner polygons with known angles
- stars
- straight-line icons
- arcs and rings
- rounded rectangles with known radii
- compound paths with holes and counters
- boolean-style cutouts
- same-color foreground/background ambiguity

Variations:

- rotation
- non-uniform scale
- near-horizontal and near-vertical straight edges
- very acute and obtuse corners
- real tiny notches above the reliable feature size
- fake tiny dents suggested only by antialiasing
- low-resolution exports where detail is intentionally unrecoverable
- border strokes
- alpha fills
- near-touching shapes
- same-color disconnected shapes
- stars, rings, arrows, pills, and simple symbols as editable primitive candidates
- background or ignored-color variants

### 2. Layer and Occlusion Scenes

Purpose: train and evaluate full-shape reconstruction.

Generate:

- simple shape partially covered by another shape
- multiple overlapping primitives
- badge/ribbon compositions
- clipped highlights
- hidden repeated elements
- foreground text-like blocks over background icons
- same scene authored as stacked, abutting, and cutout/compound alternatives

Ground truth must include visible masks, amodal masks, containment, occlusion, and cutout/foreground alternatives where applicable.

### 3. Stroke Scenes

Purpose: evaluate centerline reconstruction.

Generate:

- monoline icon strokes
- variable-width strokes
- round/square/butt caps
- bevel/round/miter joins
- polylines and Bezier strokes
- sketch-like noisy strokes
- narrow high-resolution strokes that should become editable centerlines, not filled outlines

Ground truth must include centerline geometry, stroke width, caps, joins, and outline mask.

### 4. Repetition and Symmetry Scenes

Purpose: evaluate grouping, symbols, and transforms.

Generate:

- radial petal/star/dot patterns
- mirrored marks
- grid motifs
- repeated icons with small transforms
- repeated symbols with color variants

Ground truth should include symbol ids and transform matrices.

### 5. Deferred Material Scenes

Purpose: detect gradients, shadows, and alpha-heavy regions while keeping full material reconstruction out of the shape-first MVP.

Generate:

- linear gradients
- radial gradients
- soft drop shadows
- transparent overlays
- highlights and glow-like regions
- blur filters
- simple linear-gradient regions that should be labeled deferred material instead of becoming many paths

Ground truth should label these as deferred material regions and define acceptable fallback rules.

### 6. Text-Like Scenes

Purpose: classify text-like regions before full OCR/font recovery exists.

Generate:

- simple geometric pseudo-glyphs
- licensed font-rendered words if licenses permit
- wordmark-like blocks
- outlined text-like shapes
- letters with holes

Ground truth should avoid requiring font reconstruction in the first phase. The first label is `text-like`, not `recognized-text`.

### 7. Raster-Unsuitable Islands

Purpose: test hybrid fallback decisions.

Generate:

- embedded noisy raster patch
- procedural texture fill
- small photo-like gradient field
- scanned pencil-like patch

Ground truth should label regions where raster fallback is acceptable or required.

## Degradation Matrix

Every clean SVG should be rendered first at high-quality sizes, then through a controlled subset of degradations.

Priority tiers:

- primary quality gate: 512 px
- normal MVP benchmark: 256 px
- secondary robustness tier: 128 px
- later low-resolution ambiguity tier: 64 px and 32 px

- resolution: 512, 256, 128 first; 64 and 32 later
- scale: integer and non-integer scaling
- antialiasing: normal, supersampled, aliased where useful
- subpixel offset: varied shape positions relative to the pixel grid
- effective detail size: features above and below the reliable threshold
- background: transparent, white, dark, colored
- compression: PNG, JPEG, WebP
- blur: small Gaussian blur
- noise: low sensor/noise texture
- palette: quantized colors
- alpha: premultiplied and straight-alpha handling tests

Do not apply every degradation to every fixture in the default set. Use matrix sampling so the corpus grows wide without exploding.

## Generator Implementation

The generator can start in Python because procedural SVG generation and raster export are easy to iterate. The output format should be language-independent so Rust tests can consume fixtures directly.

Recommended phases:

1. Python prototype generator.
2. Stable fixture manifest schema.
3. Rust fixture loader and evaluator.
4. Optional Rust generator for deterministic CI fixtures later.

Important implementation rules:

- Every fixture must be reproducible from `generator_version` and `seed`.
- Randomization ranges should be stored.
- Generated SVG should be simple enough to inspect manually.
- Avoid font licensing problems by using pseudo-glyphs first.
- Keep a small fixed corpus checked into git.
- Store large generated corpora outside git or with Git LFS/artifact storage.

## Efficient Generation Strategy

Start with templates rather than arbitrary random SVG.

A template defines:

- scene family
- number of objects
- primitive set
- palette constraints
- placement rules
- occlusion rules
- allowed transforms
- degradation sampling
- expected strategy labels

Examples:

```text
badge_occlusion_v1(seed)
radial_petals_v1(seed)
monoline_icon_v1(seed)
straight_arc_corner_v1(seed)
deferred_material_button_v1(seed)
compound_negative_space_v1(seed)
texture_island_v1(seed)
```

This gives enough variation for tests while keeping failures understandable.

## First 100 Fixtures

Suggested first batch:

- 20 primitive basics
- 20 layer/occlusion scenes, including negative-space variants
- 15 stroke scenes
- 15 repetition/symmetry scenes
- 10 deferred material scenes
- 10 text-like scenes
- 10 raster-unsuitable islands

Each should have a clean PNG and one degraded PNG. Expand the degradation matrix after the evaluator is stable.

## How This Helps Shape Recognition

Synthetic fixtures let Morphea measure exact shape recovery:

- circle recognized as circle
- straight line remains a line rather than a curved Bezier
- fake antialias dents are not preserved as geometry
- real notches above the reliable feature size are preserved
- sharp corner remains sharp unless a radius is intended
- arc represented as an arc/regular curve instead of arbitrary cubic segments
- rectangle recognized as rounded rectangle
- stroke reconstructed as stroke, not outline
- repeated instance represented as symbol/transform
- hidden full shape reconstructed under occluder
- negative space represented as compound path or cutout when that is the intended construction
- gradient or shadow detected as deferred material, not 200 flat paths

Without synthetic ground truth, these errors are hard to score objectively.

## Open Questions

- Should masks be stored as PNG, RLE, or binary arrays?
- Which layer-mask bundle fields are mandatory for the first implementation?
- Should shape ids be embedded into SVG attributes for debugging?
- Which renderer should produce canonical input rasters?
- How much generated fixture data belongs in git?
- Should the generator support intentionally invalid or browser-specific SVG edge cases later?
