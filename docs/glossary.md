# Glossary

Date: 2026-06-18
Status: Proposed

This glossary defines canonical terms and spelling for Morphea planning documents.

## Boundary Object Casing

Use `TypeName` in backticks for type-like concepts, lower-case phrases in prose, and `snake_case` for JSON fields.

Canonical type-like names:

- `SegmentGraph`
- `MaskProposal`
- `FeatureEmbedding`
- `GroupProposal`
- `ShapeCandidate`
- `LayerHypothesis`
- `LayerMaskBundle`
- `EffectiveResolutionModel`
- `EvaluationReport`
- `SceneGraph`
- `CorrectionOperation`
- `ExportProfile`

## Terms

**Amodal shape**: an inferred complete shape, including parts hidden by occlusion.

**Antialias coverage**: evidence that an edge pixel represents partial coverage between fills rather than a real independent color.

**Construction-only metric**: a metric that can be evaluated only when source construction ground truth exists, such as amodal mask IoU or original layer order.

**Deferred material**: a gradient, shadow, filter, texture, or other material region detected early but not reconstructed in the shape-first MVP.

**Effective resolution**: the estimated reliable geometric detail available from a raster input after accounting for size, antialiasing, blur, compression, and scaling.

**Evidence-preserving preprocessing**: preprocessing that creates named evidence layers and candidate masks without replacing the raw input as the preserved input evidence.

**Latent gap**: an inferred vector-space separation between elements that may not appear as an empty pixel row or column in the raster.

**Layer-mask bundle**: a reviewable artifact containing visible segments, layer hypotheses, cutouts, uncertainty masks, overlays, relationships, and provenance before final vector fitting.

**Render-verifiable metric**: a metric that can be checked from source raster and rendered output, such as pixel error or edge error.

**Shape-first MVP**: the initial implementation scope focused on flat vector-like geometry, primitives, strokes, groups, topology, and layers before photos or full material reconstruction.

**Visible mask**: the pixels currently visible for a segment or shape in the input raster.
