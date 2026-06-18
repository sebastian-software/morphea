# Shape Recognition and AI Pipeline Concept

Date: 2026-06-17

This document sketches how Morphea should recognize shapes and how the AI layer should conceptually interact with deterministic geometry. The central rule is unchanged: AI proposes; the Rust core evaluates and decides.

## Target Architecture

```text
Raster input
  -> deterministic observations
  -> proposal bank
  -> layer-mask bundle
  -> candidate generation
  -> candidate scoring
  -> scene graph selection
  -> render verification
  -> SVG export
```

The engine should not choose one segmentation early. It should build a bank of competing observations and hypotheses, emit a reviewable layer-mask bundle, then select the smallest editable scene graph that renders correctly.

## Deterministic Observations

The Rust core should extract stable evidence before asking AI for help.

### Raster Evidence

- dimensions and alpha mode
- background estimate
- color distribution
- antialias bands
- subpixel coverage estimate
- effective resolution and minimum reliable feature size
- artifact risk map
- edge map
- line support map
- corner evidence
- arc/curvature evidence
- local gradients
- noise/compression estimate
- palette candidates

### Region Evidence

- connected components
- color-homogeneous regions
- holes
- contours
- bounding boxes
- containment
- adjacency
- overlap/contact relationships
- small artifact candidates

### Graph Evidence

Build a `SegmentGraph` where nodes are regions and edges encode:

- adjacency
- containment
- similar color
- similar boundary
- likely same layer
- likely occlusion
- repeated shape similarity
- alignment and symmetry

This graph is the stable meeting point between deterministic geometry and AI proposals.

## Shape Candidate Generation

For each segment or segment group, generate multiple candidates.

### Freeform Path Candidate

Use when:

- region boundary is irregular
- primitive, line, arc, or corner fit is poor
- exact visible contour matters

Score with:

- render error
- contour error
- node count
- straight-edge preservation
- corner preservation
- curvature consistency
- smoothness

### Primitive Candidate

Try primitives whenever a region or group approximately matches one:

- circle
- ellipse
- rectangle
- rounded rectangle
- polygon
- star
- ring
- arc
- line

Primitive fitting should use boundary points, edge confidence, straight-line support, corner evidence, curvature estimates, area, moments, and render feedback.

A primitive wins when render error is close to the freeform path and editability is better. Straight lines and supported sharp corners should not be rounded merely to reduce nodes.

### Stroke Candidate

Use when a region looks like a line or outline:

- narrow elongated component
- skeleton has stable centerline
- width is locally consistent
- caps/joins are plausible
- filled outline would be less editable

Candidate fields:

- centerline path
- width model
- cap style
- join style
- variable-width flag
- outline fallback

### Compound and Negative-Space Candidate

Use when a shape contains holes, counters, cutouts, boolean-like subtraction, or nested forms:

- letters or pseudo-letters
- rings
- badges
- cutouts
- icons with negative space
- transparent punched regions
- same-color foreground/background ambiguity

Score topology explicitly: holes, counters, cutouts, containment, and alternative foreground-shape explanations must match.

### Deferred Material Candidate

Use when many adjacent colors are likely a gradient, shadow, blur, opacity overlay, or other material effect that should not be reconstructed in the shape-first MVP:

- linear gradient
- radial gradient
- soft shadow
- opacity overlay
- blur/filter region

Do not let color quantization produce hundreds of flat paths for these regions. In the MVP, classify and defer them; reconstruct the actual material model in a later phase.

### Symbol and Repetition Candidate

Use when multiple groups share shape similarity under transforms:

- repeated petals
- star/dot rings
- mirrored parts
- icon grids

Represent as symbols/groups only when:

- transform fit is strong
- render error stays low
- edits become simpler

### Raster Island Candidate

Use when clean vector reconstruction would be misleading:

- photo-like local content
- texture
- noisy scan detail
- tiny complex raster inset

Raster fallback should be mode-dependent. It is acceptable in `hybrid`, penalized in `faithful`, and likely disallowed in strict vector modes.

## Shape Recognition Procedure

A practical first implementation can follow this order:

1. Extract connected components and contours.
2. Build a segment graph.
3. Detect line, corner, arc, and curvature intervals on contours.
4. Fit simple primitives per component.
5. Fit freeform paths per component only after preserving supported regular geometry.
6. Search component groups for compound shapes, negative-space candidates, and occlusion candidates.
7. Fit strokes for narrow/skeletonizable components.
8. Detect repeated or symmetric groups.
9. Render competing candidates.
10. Emit a layer-mask bundle for review and evaluation.
11. Select candidates with multi-objective scoring.

## Primitive Fitting Signals

### Lines, Corners, and Arcs

Signals:

- boundary interval has low orthogonal distance to a line
- adjacent intervals form a stable corner angle
- corner location is supported by edge and curvature evidence
- arc interval has stable radius or ellipse parameters
- tangent continuity matches the expected primitive
- low render residual without corner rounding

Reject when:

- line support is caused by raster aliasing only
- apparent dent/notch is below the minimum reliable feature size
- a hand-drawn contour is intentionally irregular
- forcing an arc removes visible asymmetric detail
- a sharp corner is actually a rounded corner with measurable radius

### Circle/Ellipse

Signals:

- boundary points near conic
- area close to expected primitive area
- moments match ellipse axes
- contour normal consistency
- low render residual

Reject when:

- only a tiny visible arc is present without occlusion support
- boundary contains intentional irregularities
- fit requires too much hidden geometry without evidence

### Rectangle/Rounded Rectangle

Signals:

- dominant orthogonal or rotated edges
- corner clusters
- stable side lengths
- consistent radius at corners
- low residual after transform

Reject when:

- corners are intentionally asymmetric
- edge evidence is weak
- fit erases important notches or serifs

### Polygon/Star

Signals:

- strong corner count
- straight edge support
- low line-fit residual per edge
- repeated angular pattern
- symmetry support

Reject when:

- antialias/noise creates false corners
- curved shape is forced into too few segments
- true straight edges would be replaced by unnecessary curves

### Stroke

Signals:

- medial axis is stable
- width variance is low or explainable
- endpoints suggest caps
- joins are classifiable

Reject when:

- region is actually a filled ribbon or thick shape
- holes or self-overlaps make stroke semantics ambiguous

## AI Proposal Layer

Python-side AI should produce optional proposals, not final SVG.

### Mask Proposals

Sources:

- SAM-style automatic masks
- promptable masks from boxes/points derived from deterministic regions
- concept masks from text or examples

Use:

- propose missing groups
- split merged regions
- merge fragmented regions
- suggest object-like layers

### Dense Feature Proposals

Sources:

- DINO-style patch/segment embeddings
- Morphea-specific synthetic-data heads later

Use:

- group related segments
- find repeated elements
- detect local material/style classes
- identify out-of-distribution raster islands

### Semantic and Strategy Proposals

Sources:

- VLMs or small trained classifiers
- prompt-based model output
- synthetic-data-trained local heads

Use:

- classify segment strategy: primitive, path, stroke, deferred material, text-like, raster fallback
- suggest occlusion or layer hypotheses
- label repeated motifs

### Repair Proposals

After render comparison, AI can inspect high-error regions and propose:

- missing segment
- wrong merge/split
- wrong primitive choice
- wrong layer order
- deferred-material misclassification
- raster fallback required

## Layer-Mask Bundle

Before final SVG selection, Morphea should be able to emit a reviewable bundle:

```text
LayerMaskBundle {
  visible_segments[]
  layer_hypotheses[]
  amodal_shape_masks[]
  cutout_masks[]
  uncertainty_masks[]
  relationships[]
  overlays[]
  review_summary
}
```

Use cases:

- debug segmentation and layer understanding
- review artifact-vs-geometry uncertainty regions
- compare model proposals against synthetic ground truth
- let humans review ambiguous construction choices
- create training examples from corrected masks and relationships

## Proposal Format

A proposal should carry provenance and confidence:

```text
Proposal {
  id
  kind
  source
  input_refs[]
  mask?
  geometry_hint?
  label?
  confidence
  rationale?
  model_version?
  created_at
}
```

The core should be able to explain whether a proposal was:

- accepted
- partially accepted
- rejected
- superseded by deterministic candidate
- harmful in ablation

## Scoring

Candidate selection should be multi-objective:

```text
score =
  visual_error * W_visual
  + edge_error * W_edge
  + artifact_overfit_error * W_artifact_overfit
  + unsupported_detail_error * W_unsupported_detail
  + topology_error * W_topology
  + alpha_error * W_alpha
  + primitive_cost * W_primitive
  + line_curvature_error * W_line_curvature
  + corner_rounding_error * W_corners
  + node_cost * W_nodes
  + layer_cost * W_layers
  + group_cost * W_groups
  + raster_fallback_cost * W_raster
  + uncertainty_cost * W_uncertainty
```

Fidelity dominates. Editability decides when fidelity is close.

## Conceptual AI Solution

The AI solution should not be a single monolithic model. It should be a staged set of proposal providers.

### Phase 1: Zero-Training AI Assist

- Use existing SAM/DINO/Grounding-style models.
- Produce masks, embeddings, and grouping hints.
- Keep deterministic core fully functional without them.

### Phase 2: Synthetic-Data Classifiers

Train small Morphea-specific models on generated SVG/raster pairs:

- segment strategy classifier
- group proposal classifier
- primitive likelihood model
- line/corner/arc preservation model
- stroke-vs-fill classifier
- raster fallback classifier
- occlusion/layer hint model
- negative-space relationship model

These should be lightweight heads over deterministic features and optional dense embeddings before any large custom model is attempted.

### Phase 3: Learned Proposal Ranker

Train a ranker that chooses between candidate sets:

- path vs primitive
- stroke vs filled outline
- visible remainder vs full hidden shape
- deferred material vs many flat fills
- group/symbol vs independent paths

The ranker should optimize the same report metrics used by the evaluator.

### Phase 4: Interactive Correction Learning

If an editor exists, user corrections become valuable signals:

- split/merge corrections
- layer order corrections
- primitive replacement
- stroke conversion
- raster fallback decisions

These should be stored as training examples only with explicit permission and clear provenance.

## MVP Shape Recognition Scope

Start without AI dependency:

1. Flat-fill connected components.
2. Initial layer-mask bundle export with visible segment masks and overlays.
3. Contour extraction.
4. Freeform path fitting.
5. Line/corner/arc detection.
6. Circle/ellipse/rectangle/polygon fitting.
7. Basic compound paths with holes, counters, and cutouts.
8. Render diff, straight-edge, corner, arc, artifact-overfit, unsupported-detail, and node count metrics.
9. Synthetic eval report.

Then add:

1. Stroke detection.
2. Simple occlusion reconstruction.
3. Repetition/symmetry detection.
4. AI masks as optional proposal source.
5. Dense features for grouping.

## Risks

- Primitive fitting may over-regularize intentional handmade forms.
- AI masks may segment semantic objects rather than vector construction layers.
- Many visually equivalent SVGs can differ structurally; evaluation must allow acceptable alternatives.
- The candidate search can grow combinatorially unless constrained by graph locality and budgets.
- Synthetic training can overfit if generators are too narrow.

## Key Rule

Every AI or geometry idea must enter as a candidate with provenance, compete through metrics, and survive renderer verification. Morphea's intelligence should come from the proposal-and-selection system, not from trusting any single detector.
