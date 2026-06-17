# Pixel-to-Vector Engine: Working Document

Date: 2026-06-17

Working language: English. All architecture notes, implementation plans, code comments, issue descriptions, PR descriptions, and technical discussions for this project should use English unless there is a specific reason to quote or preserve non-English source material.

## Target

The engine should convert raster images into meaningful, editable SVG structures. The primary focus is on sources that already look vector-like but exist only as pixel images: icons, logos, simple illustrations, UI graphics, marks, badges, and flat graphics with a manageable number of colors.

Priorities:

1. Shape fidelity: the rendered SVG should match the original as closely as possible.
2. Editability: the SVG structure should remain editable, with a manageable number of nodes, sensible primitives, and understandable layering.
3. Broader image support: drawings and photos should be supported, but not at the cost of quality for the vector-like core use cases.

The engine should not be a pure tracing pipeline. The goal is not to mechanically trace visible pixel contours, but to reconstruct the likely intended vector structure.

## Core Principle

The engine should not rely on a global classification of the entire image. Logos and illustrations can contain very different local regions: hard shapes, detailed graphics, text, shadows, raster details, line drawings, and photo-like elements. Classification should therefore happen at the segment or segment-group level.

Pipeline:

```text
Raster Image
  -> normalization
  -> low-level segmentation
  -> segment graph
  -> AI-assisted segment/group proposals
  -> per-segment style/material classification
  -> per-segment vectorization strategy
  -> cross-segment shape and layer inference
  -> render/compare optimization loop
  -> simplification and SVG export
```

The renderer remains the source of truth: candidate SVG scenes are rasterized and compared against the original. The canonical internal evaluator should use `resvg`; browser rendering can be added later as a compatibility check. AI provides hypotheses, groupings, and semantic priors, but it does not produce final SVG code without verification.

## Technical Architecture Direction

The implementation should use a Rust core with a Python AI/research layer. Rust owns the deterministic engine: raster normalization, palette and alpha analysis, connected components, Segment Graph construction, contour extraction, primitive fitting, layer inference, SVG scene modeling, rendering, metrics, CLI behavior, and stable tests.

Python owns model-driven proposal generation and research iteration: SAM/DINO/Grounding-style models, embeddings, experimental grouping, synthetic-data training, notebooks, and optional proposal services. Python output should cross into the Rust core as structured proposals, not as final SVG.

Initial boundary objects:

- `SegmentGraph`
- `MaskProposal`
- `FeatureEmbedding`
- `GroupProposal`
- `ShapeCandidate`
- `LayerHypothesis`
- `LayerMaskBundle`
- `EffectiveResolutionModel`
- `EvaluationReport`
- `CorrectionOperation`
- `ExportProfile`

The boundary should be versioned and inspectable. JSON is suitable for metadata and debugging; masks and embeddings can use compact binary formats once needed. The core engine must still run without AI so that baseline tracing, testing, and packaging stay deterministic.

Correction operations should be modeled as structured graph edits rather than opaque mask replacement. The same operation model should support automated repair, AI proposals, future human review, and interactive correction.

## Segment-Based View

Instead of asking, "What is this image?", the engine asks:

- What is this segment?
- Which other segments does it belong with?
- Is it a visible partial shape or the remainder of a larger occluded shape?
- Is this empty-looking region true background, a hole, a cutout, a mask, or a foreground-over-background construction?
- Should it be represented as a fill, stroke, primitive, compound path, cutout, pattern, text-like group, deferred material region, or raster island?

Possible segment classes:

- `flat-fill-shape`: hard edge, uniform color, ideal for primitives, straight lines, arcs, corners, or free paths.
- `antialiased-flat-shape`: semantically hard shape with soft boundary pixels.
- `stroke-like`: line drawing, outline, icon stroke, or hand-drawn mark.
- `gradient-or-shadow`: deferred material region; detect early to avoid path explosion, but reconstruct in a later phase.
- `texture-detail`: locally unsuitable for clean SVG reconstruction; candidate for a raster island or aggressive simplification.
- `lettering-like`: glyph-like, word-like, or logotype-like region; group by typographic geometry without requiring OCR.
- `repeated-pattern`: instances, symbols, patterns, or reusable groups.
- `photo-like-local`: locally photo-like; vectorization should be stylized or posterized, not overly literal.

## AI Role

AI should be used as an assistance layer, not as the sole SVG generator.

Useful AI tasks:

1. Segment Proposal
   - Generate object or mask proposals.
   - Allow multiple possible mask layers instead of forcing one hard partition.
   - Especially useful for overlapping logos and illustrations.

2. Semantic Grouping
   - Combine separate segments into semantic groups.
   - Examples: icon element, wordmark, highlight, shadow, decoration, repeated element.

3. Strategy Selection
   - Suggest a suitable vectorization strategy for each segment group.
   - Examples: primitive fitting, free path, stroke reconstruction, pattern, deferred material, raster fallback.

4. Prior Injection
   - Provide hypotheses such as: "probably a circle behind a leaf", "these forms are rotated repeats", "this region is a shadow", "this region is lettering-like".

5. Error-Guided Repair
   - Analyze areas with high render difference.
   - Suggest new hypotheses for missing layers, incorrect occlusion, curve errors, or faulty segmentation.

Less suitable uses:

- Letting AI directly write final SVG code.
- Using a global image class as a hard pipeline switch.
- Prioritizing semantics over pixel and render error.

## Internal Data Models

### Segment

```text
Segment {
  id
  mask
  visibleBounds
  colorModel
  alphaModel
  edgeModel
  neighbors
  containment
  holes
  occlusionCandidates
  styleClass
  semanticGroupId?
  vectorizationStrategy?
  confidence
}
```

A segment is initially a visible pixel or mask region. It does not need to be identical to the final SVG shape.

### Group

```text
Group {
  id
  segments[]
  inferredObjectType?
  styleMix
  candidateShapes[]
  layerCandidates[]
  renderError
  editCost
  confidence
}
```

A group is a semantically or geometrically related unit. Groups can contain multiple segments and do not need to be connected.

### ShapeCandidate

```text
ShapeCandidate {
  id
  sourceSegments[]
  visibleMask
  inferredFullShape
  basePrimitive?
  primitiveType
  fill
  stroke
  transform
  clippingOrOcclusion?
  zOrderCandidates[]
  renderError
  editCost
  confidence
}
```

The distinction between `visibleMask` and `inferredFullShape` is critical. Many high-quality results only become possible when hidden or clipped forms are reconstructed as complete vector shapes.

Shape candidates should preserve base geometry and transform separately when practical. A rotated rectangle, affine-transformed rounded rectangle, or ellipse derived from a transformed circle should not be degraded into unrelated freeform path nodes when a transformed primitive explains the pixels with comparable render error.

### LayerMaskBundle

```text
LayerMaskBundle {
  inputId
  schemaVersion
  visibleSegments[]
  layerHypotheses[]
  amodalShapeMasks[]
  cutoutMasks[]
  uncertaintyMasks[]
  overlays[]
  relationships[]
  reviewSummary
}
```

The LayerMaskBundle is the first reviewable output stage. It stores the engine's current understanding as pixel masks, overlays, relationships, confidences, and a readable summary before final vector fitting.

### EffectiveResolutionModel

```text
EffectiveResolutionModel {
  inputSize
  estimatedSourceScale
  antialiasBandWidth
  subpixelCoverageModel
  alphaMode
  compressionNoiseScore
  blurScore
  localEdgeConfidence
  minimumReliableFeatureSize
  artifactRiskRegions[]
}
```

The EffectiveResolutionModel estimates how much geometric detail the raster can actually support. It helps decide whether a tiny dent, bump, notch, or corner is real geometry, antialias smoothing, compression noise, or an uncertain detail that needs review.

### SceneGraph

```text
SceneGraph {
  viewport
  palette
  defs
  layers[]
  groups[]
  shapes[]
  embeddedRasters[]
  metrics
}
```

The SceneGraph is the SVG-adjacent intermediate representation. Different export variants are generated from it.

## Low-Level Pipeline

### 1. Normalization

- Convert colors to OKLab/Lab or linear RGB.
- Separate alpha and background cleanly.
- Treat antialiasing as an edge and coverage model, not as true object color.
- Estimate effective source resolution and minimum reliable feature size before preserving tiny details.
- Track artifact risk for dents, bumps, notches, and false corners suggested only by antialias or compression pixels.
- Apply denoising only for poor-quality sources.
- Apply upscaling only when contours cannot otherwise be extracted reliably.
- Keep preprocessing evidence-preserving: raw input remains available, and filters, thresholding, denoising, scaling, and morphology emit named evidence layers or candidate masks rather than replacing the source image.

### 2. Palette and Color Model

- Use edge-aware color quantization instead of purely global quantization.
- Model dominant colors, local colors, and transparency separately.
- Assign antialias colors to adjacent main colors.
- Do not misinterpret gradients and shadows as huge palettes.
- Treat palette limits, user palette hints, ignored colors, and background hints as segmentation evidence with provenance.

### 3. Initial Segmentation

- Build connected components per color/material model.
- Combine color-based, edge-based, and mask-based segmentation.
- Classify small segments as detail, noise, antialiasing, or relevant symbol parts.
- Preserve ambiguous regions instead of merging them irreversibly too early.
- Treat pixel connectivity as evidence, not authority. A connected raster region may still represent multiple vector elements separated by a subpixel or antialias-hidden gap.

### 4. Segment Graph

- Capture adjacency, contact, overlap, containment, holes, counters, and cutout candidates.
- Capture straight-edge, corner, arc, tangent, and curvature evidence before smoothing.
- Weight geometric evidence by local edge confidence and minimum reliable feature size.
- Generate candidates for occlusion, layering, compound paths, masks/clips, and boolean subtraction.
- Generate split candidates for weak bridges, near-tangent contacts, and latent gaps that are not visible as empty pixels.
- Search for symmetry, repetition, alignment, parallel edges, and consistent radii.

## Shape Reconstruction

For each segment or group, the engine generates multiple vector hypotheses:

- free Bezier contour
- straight line or polyline
- circular or elliptical arc
- circle or ellipse
- rectangle or rounded rectangle
- transformed primitive, such as rotated, scaled, skewed, or clipped base geometry
- polygon
- stroke with width, caps, and joins
- compound path with holes or counters
- boolean/cutout construction
- centerline stroke with width, caps, joins, and optional width profile
- deferred gradient or shadow region
- pattern, symbol, or instance
- raster fallback for locally unsuitable regions

Primitives and regular geometry should be preferred when the render error remains comparable. A real circle is more editable than a circle approximated by many Bezier or polygon points; a straight edge should remain straight rather than becoming a slightly curved cubic segment.

## Layer Inference

Layering is a core problem, not just an export detail.

The engine should not merely turn visible pixel islands into paths. It should reconstruct possible underlying shapes. For example, if a circle is partly covered by a rectangle, the desired result is usually a circle plus a rectangle, not a complex remainder contour of the circle.

Heuristics:

- Larger simple shapes tend to sit lower.
- Small details, highlights, and strokes tend to sit higher.
- Prefer continuity behind occluding shapes.
- Same-color and similar-contour shapes may be instances or groups.
- Actively search for symmetries and repetitions.
- Render error overrules hypotheses that are semantically plausible but visually wrong.

## Optimization Loop

Each candidate is rendered as an SVG-like scene and compared against the original.

Objective function:

```text
score =
  visualError * highWeight
  + topologyError * highWeight
  + colorError * mediumWeight
  + edgeError * mediumWeight
  + artifactOverfitPenalty * mediumWeight
  + unsupportedDetailPenalty * mediumWeight
  + nodeCost * lowToMediumWeight
  + primitivePenalty * lowWeight
  + layerComplexity * lowWeight
  + rasterFallbackPenalty * modeDependentWeight
```

Priorities:

1. Low visual error.
2. Correct topology, such as holes, counters, cutouts, separations, containment, and occlusions.
3. Fewer nodes and editable primitives.
4. Clean grouping and layer structure.

Node costs must not destroy shape fidelity too early. Only when two variants are visually close should the more editable one win.

## Export Modes

The engine should support multiple output profiles:

- `faithful`: maximum shape fidelity; more nodes allowed.
- `editable`: fewer nodes, more primitives, better groups and layers.
- `semantic`: named groups, symbols, patterns, and reused instances.
- `tiny`: minified SVG code; structure is less important.
- `hybrid`: SVG plus embedded raster islands for locally unsuitable areas.

Default for the core goal: `faithful-editable`.

Export profiles are policy layers over the internal scene graph. Reconstruction should keep the richest known structure; export decides whether to preserve strokes or expand outlines, stack shapes or emit abutting/cutout geometry, keep primitives or normalize to paths, and target future compatibility formats such as PDF, EPS, DXF, CAD, or CNC.

## Drawings and Photos

Drawings and photos should not be forced through the same hard pipeline.

Drawings:

- Prioritize stroke reconstruction.
- Estimate line widths, caps, joins, and variable stroke widths.
- Prefer editable centerlines when they fit as well as filled outlines.
- Preserve or smooth small irregularities depending on the selected mode.

Photos:

- Detect local photo-like segments.
- Offer posterization, flat color groups, or raster fallback.
- Avoid false precision from thousands of tiny paths.

The core rule remains: decide locally which representation makes sense.

## Technical Risks

- Segmentation can make incorrect decisions too early.
- Occlusion and hidden shapes are difficult to reconstruct unambiguously.
- AI hypotheses can be plausible but geometrically wrong.
- Render comparison can miss perceptual local errors if it only uses pixel difference.
- Over-aggressive simplification can visibly alter brand-critical shapes.
- Text and fonts are a substantial problem space of their own.

## Related Planning Documents

- [Evaluation strategy](docs/evaluation-strategy.md) defines how output quality should be measured.
- [Synthetic test graphics](docs/synthetic-test-graphics.md) defines how to generate controlled fixtures with ground truth.
- [Shape recognition and AI pipeline](docs/shape-recognition-and-ai-pipeline.md) defines the candidate/proposal/scoring architecture.
- [Research branches](docs/research-branches.md) maps broader external research directions.

## Open Decisions

1. Which sources should be used as the gold-standard test set?
2. Should raster fallback be allowed in the output, or only in explicit modes?
3. How strict should the maximum node count be per shape or per image?
4. Should primitives remain semantically preserved in SVG, or may they be normalized to paths in the final export?
5. Which AI component should be used: local vision model, API model, SAM-like model, or a combination?
6. Should the engine become interactive, allowing users to correct segment groups and layers?

## MVP Proposal

A useful MVP should not start with photo support or gradient/shadow reconstruction. It should start with a strong shape-first pipeline for flat icons and logos using segment-level classification.

MVP scope:

- PNG input and SVG-rendered-raster input with alpha.
- Layer-mask bundle output for review/debug before final SVG.
- Palette extraction with an antialias model.
- Connected components and Segment Graph.
- Path extraction for flat-fill segments.
- Primitive fitting for circles, ellipses, rectangles, polygons, straight segments, arcs, and corners.
- Basic compound paths, holes, counters, and cutout candidates.
- Simple layer ordering.
- Render/compare loop using `resvg` as the canonical evaluator.
- SVG export with `faithful` and `editable` profiles after the layer-mask stage is useful.
- Metrics: pixel difference, edge difference, straight-edge error, corner preservation, arc recovery, artifact overfit, unsupported-detail rate, node count, primitive ratio.

Next steps after MVP:

- AI-assisted grouping.
- Occlusion reconstruction.
- Stroke reconstruction and centerline export profiles.
- Gradients and shadows as later material-reconstruction phases.
- Text handling.
- Hybrid raster/vector export.

## Summary

The engine should be built as a segment-based, renderer-verified shape and layer solver. AI helps with recognition, grouping, and proposals, but final decisions come from geometric candidates, SVG rendering, and measurable error. The critical distinction is between the visible pixel region and the reconstructed SVG form. That distinction is what separates simple tracing from a genuinely editable, intelligent vectorizer.
