# Region Graph Reconstruction Roadmap

> Salvaged from `/Users/sebastian/Workspace/morphea` on 2026-06-18 as reference
> material. `morphea2` remains authoritative for schema names, CLI shape,
> milestone order, and implementation status; sections that mention old Python
> commands describe prior evidence, not current `morphea2` behavior.

This is the reference roadmap for Morphēa's region-first reconstruction
direction. In `morphea2`, [Implementation Milestones](implementation-milestones.md)
and [Implementation Progress](implementation-progress.md) remain authoritative
for milestone order, command names, schemas, and current status. This roadmap
guides M4/M7-aligned extension work: preserve what the source image visibly
contains, then simplify the preserved result into editable shapes only when that
simplification is safe.

## Summary

Morphēa should first recover a region graph from the raster image:

- visible same-color or near-same-color positive regions;
- negative shapes such as holes, counters, cutouts, and knocked-out strokes;
- containment, overlap, and cut relationships between regions;
- antialias and low-resolution boundary evidence;
- a rendered-output gate against the original image.

Primitive detection remains important, but it moves later in the pipeline. A
circle, rectangle, line, cross, or rounded rectangle is accepted as a primitive
only after the region graph proves that replacing the region with that primitive
does not damage the rendered output.

Logos are only a hard benchmark for this roadmap. The implementation must stay
generic for icons, diagrams, charts, UI graphics, illustrations, badges, and
text-like silhouettes.

## Core Principles

- **Region-first:** infer visual regions before choosing primitive shapes.
- **Visual-first:** the rendered SVG must look right before editability scores
  or semantic group labels can count as progress.
- **Original image is ground truth:** AI upscaling, MLX, and other analysis
  stages may propose cleaner masks, but they do not replace the original input
  as the acceptance target.
- **MLX Proposal Layer:** MLX proposes region masks, positive/negative labels,
  negative shape classes, and relationships; it does not generate final SVG.
- **Deterministic export:** SVG packaging remains inspectable and reproducible.
  The exporter chooses compound path, mask, clipPath, primitive, or grouped path
  output from an audited region graph.
- **No fixture-specific branches:** no fake-logo IDs, generated brand names, or
  benchmark-specific layout assumptions in core reconstruction code.

## Region Graph Model

The first durable artifact should be a `region_graph` audit object. It is not a
public SVG API at first; it is an intermediate evidence layer that explains why
the exported SVG contains each visible shape.

Minimum concepts:

- `positive_region`: visible foreground or midground shape for one palette
  family.
- `negative_region`: invisible or background-colored shape that cuts a visible
  region.
- `hole`: enclosed negative region inside a positive region.
- `cutout`: negative region connected to the outside or to another layer.
- `region_relationship`: contains, cuts, overlaps, touches, or occludes.
- `shape_hint`: optional class such as circle, rectangle, cross, line, ring, or
  freeform.
- `source`: deterministic, MLX proposal, human reviewed, or generated ground
  truth.

## Milestones

### RGR0: Strategy Reset

Goal: make region-first reconstruction the default plan for complex images.

Deliverables:

- This roadmap becomes the canonical M29+ direction.
- Primitive-first and logo-specific repair roadmaps are marked as superseded
  for new complex-image work.
- M25 remains as evidence for the reset: technical green is not enough when
  rendered-output acceptance stays at 0/50.

Acceptance:

- Documentation states that visual reconstruction is the first gate.
- Existing logo work is preserved as benchmark history, not used as a special
  architecture path.

### RGR1: Synthetic Region Ground Truth

Goal: generate small deterministic fixtures where the expected region graph is
known before vectorization.

Fixture families:

- one positive shape with one negative circle hole;
- one positive shape with a negative cross;
- overlapping same-color regions that should remain connected;
- near-same-color antialias ramps that should merge into one region;
- cutout lines that should remain negative shapes, not white strokes by default;
- stacked positive regions with partial occlusion;
- low-resolution inputs with upscaled analysis masks, evaluated against the
  original raster.

Acceptance:

- Every fixture stores input PNG, source SVG or generator manifest, expected
  `region_graph`, and rendered-output thresholds.
- The first suite is small enough to inspect manually and fast enough to run in
  normal tests.

### RGR2: Deterministic Region Graph Baseline

Goal: build the non-ML baseline before adding MLX.

Work:

- palette family extraction with foreground/background separation;
- connected components per palette family;
- same-color region merging with antialias-aware boundaries;
- hole and cutout detection inside positive regions;
- containment and cut relationship extraction;
- region graph manifest output.

Acceptance:

- Synthetic RGR1 fixtures recover expected positive and negative regions.
- No primitive simplification is required for a case to pass this milestone.

### RGR3: Visual-Preserving Vector Packaging

Goal: export the region graph to SVG without losing visible forms.

Packaging order:

1. compound path for positive regions with enclosed holes;
2. mask or clipPath for cut relationships that cannot be represented cleanly as
   one compound path;
3. path groups for complex silhouettes;
4. primitive shapes only when the rendered output stays within threshold.

Acceptance:

- Rendered SVG output is compared against the original raster, not an upscaled
  analysis image.
- The exporter records why it chose compound path, mask, clipPath, primitive,
  or grouped path packaging.

### RGR4: Negative Shape Recognition

Goal: treat holes and cutouts as first-class shapes.

Work:

- classify negative shape hints: circle, ellipse, rectangle, rounded rectangle,
  line, cross, ring, and freeform;
- preserve negative shapes as editable substructure when possible;
- keep negative shape relationships visible in manifests and review artifacts.

Acceptance:

- Synthetic circle holes, cross holes, rectangular counters, and cutout strokes
  are recovered as negative regions with shape hints.
- Replacing a negative region with a primitive is rejected if it damages the
  rendered output.

### RGR5: MLX Proposal Layer

Goal: use MLX for proposals, not final vectors.

MLX may propose:

- clean high-resolution region masks from low-resolution or antialiased input;
- positive versus negative region labels;
- hole/cutout classification;
- region relationship candidates;
- negative shape hints.

MLX may not:

- generate final SVG paths;
- replace the original raster as ground truth;
- bypass deterministic rendering and region-graph acceptance gates.

Acceptance:

- MLX proposals are stored separately from deterministic region graph decisions.
- The deterministic exporter can accept, reject, or ignore proposals.
- A no-ML fallback path remains available for diagnostics.

### RGR6: Safe Simplification

Goal: turn visually correct regions into editable primitives where it is safe.

Work:

- fit circle, rect, rounded rect, line, cross, ring, and stroke primitives to
  positive and negative regions;
- compare primitive replacement against the region-preserving path output;
- keep the path output when simplification changes the visible result.

Acceptance:

- Simplification improves editability without regressing rendered-output
  fidelity.
- Rejected simplifications remain visible in the manifest as attempted but not
  selected.

### RGR7: Benchmark Migration

Goal: run existing benchmark families through the same region-first gates.

Benchmarks:

- fake-logo set;
- generated icons;
- charts and diagrams;
- UI graphics;
- multi-color illustrations.

Acceptance:

- No benchmark family gets a core-code special case.
- Reports lead with rendered-output acceptance and region-graph correctness.
- Primitive editability is reported as a second-stage score.

## Test Strategy

- Add deterministic unit tests for region graph extraction from tiny masks.
- Add fixture tests for positive and negative regions, including negative shape
  circle, cross, rectangle, and line cases.
- Add SVG round-trip tests that compare compound path, mask, and clipPath
  packaging against the original raster.
- Add MLX proposal tests only after deterministic RGR1-RGR3 evidence exists.
- Keep fake-logo tests as regression evidence, but do not let them introduce
  logo-specific reconstruction branches.

## Current Status

`morphea2` has absorbed the useful seed of this roadmap, but not the old Python
command surface.

Implemented in the current Rust workspace:

- `RegionGraph` schema types and validation live in
  `crates/morphea-core/src/schema.rs`.
- `crates/morphea-core/src/region_graph.rs` extracts positive regions,
  negative holes/cutouts, contains/cuts relationships, summary counts, and
  packaging decisions from raster inputs.
- `morphea analyze region-graph <input> --output <graph.json>` writes the
  current RegionGraph artifact.
- `layer-cutout-circle-in-square`,
  `layer-cutout-offset-circle-in-rectangle`,
  `layer-cutout-ellipse-in-rectangle`,
  `layer-cutout-rectangle-in-rectangle`,
  `layer-cutout-rounded-rectangle-in-rectangle`,
  `layer-cutout-line-in-rectangle`,
  `layer-cutout-cross-in-rectangle`,
  `layer-cutout-double-rectangles-in-rectangle`, and
  `layer-cutout-ellipse-and-rectangle-in-rectangle` have been promoted into
  `fixtures/golden/` as the first `region_graph_basic` Golden fixtures with
  current `manifest.json`, `ground_truth.json`, and `expected_metrics.json`.
- Rust tests cover positive-region hole extraction, configured background
  handling, and cutout classification.
- RegionGraph work is treated as an M4/M7-aligned evidence path inside the
  current M0-M7 plan, not as a replacement for that plan.

Not implemented from the old roadmap:

- no `morphea synthetic-corpus --family region_graph_basic` command or
  seven-fixture generated region-graph suite;
- no standalone `morphea region-graph` command, `region-graph-benchmark`
  command, RegionGraph SVG exporter, or RegionGraph rendered-output benchmark;
- no RegionGraph-specific MLX attachment. The current AI boundary is the generic
  `AiProposalBundle` flow, which can validate and import proposal artifacts as
  report-only evidence.

Current verification:

- `cargo test` passes.
- `cargo run -- eval smoke --output target/eval/planning-audit-smoke` passes.
- `cargo run -- analyze smoke --output target/analyze/planning-audit-smoke`
  passes.
- `cargo run -- vectorize smoke --profile editable --output target/vectorize/planning-audit-editable-smoke`
  passes on all committed Golden fixture inputs with full primitive, group,
  stroke, and cutout recovery.
- `cargo run -- analyze region-graph fixtures/golden/layer-cutout-circle-in-square/input-512.png --output target/analyze/planning-audit-region-graph/layer-cutout-circle-in-square.json`
  emits one positive region, one negative region, and one hole.

Optional extension work:

- next, add RegionGraph evidence to vectorization/evaluation reports where it
  helps explain topology and packaging decisions;
- keep expanding `region_graph_basic` beyond the current circle, ellipse,
  single-rectangle, rounded-rectangle, line, cross, multi-rectangle, and mixed
  ellipse/rectangle cutout seed while preserving the stable report artifact
  shape;
- add rendered-output or benchmark reporting only after RegionGraph evidence is
  visible in normal reports and the deterministic analyzer has more than one
  green fixture family;
- train or integrate a real model proposal producer only after deterministic
  RGR evidence shows where proposals would help.
