# ADR 0012: Output Layer Mask Bundles for Review

Status: Accepted
Date: 2026-06-17

## Context

Before Morphea can produce high-quality editable SVG, it needs reliable image understanding: visible segments, likely layers, masks, cutouts, occlusions, groups, and uncertainty regions. Debugging that understanding only through a final SVG would hide the most important failures.

A first implementation stage can be valuable even without final vector reconstruction if it decomposes an input image into reviewable masks and layer hypotheses. This gives humans and tests a direct way to inspect whether the engine understands the raster structure before geometry fitting and SVG export.

## Decision Drivers

- Segmentation and layer understanding are foundational for later vector output.
- Mask/layer artifacts are easier to review than internal graph data alone.
- Human review needs visible evidence plus a readable explanation.
- Synthetic fixtures can compare predicted mask bundles against ground truth.
- Early implementation should produce useful debug output before the full SVG engine is complete.

## Decision

Add a layer-mask bundle as an early first-class output artifact.

The bundle should capture the engine's current understanding of an input image:

- visible segment masks
- layer/group mask hypotheses
- amodal/full-shape mask hypotheses where available
- cutout/hole/counter masks
- uncertainty masks
- preview overlays
- a structured manifest
- a human-readable review summary

The bundle is not the final product format. It is an inspectable intermediate output for debugging, evaluation, model training, and human review.

Initial bundle shape:

```text
input_id.layer_bundle/
  input.png
  manifest.json
  review.md
  masks/
    visible_segment_000.png
    layer_hypothesis_000.png
    amodal_shape_000.png
    cutout_000.png
    uncertainty_000.png
  overlays/
    visible_segments.png
    layer_hypotheses.png
    cutouts.png
    uncertainty.png
```

The manifest should include ids, bounding boxes, mask paths, labels, confidence, relationships, provenance, and warnings.

## Consequences

The first usable implementation can focus on producing a good layer-mask bundle before final SVG generation.

Evaluation can score segmentation quality, layer quality, cutout detection, and uncertainty reporting independently from vector fitting.

The AI layer can target a concrete output contract: proposal masks and relationships, not SVG.

Storage volume will grow because mask PNGs and overlays can be numerous. The MVP should keep bundles small, deterministic, and optionally configurable.

The bundle schema should be versioned from the start to avoid breaking generated artifacts silently, following the shared versioning convention in [ADR 0029](0029-version-boundary-schemas-and-cli.md).

## Alternatives Considered

- Only emit final SVG.
  Reason not chosen: it hides segmentation and layer-understanding failures until too late.
- Only emit JSON graph data.
  Reason not chosen: JSON is necessary but not sufficient for visual review and debugging.
- Only emit a single colored segmentation preview.
  Reason not chosen: useful for quick inspection, but it loses per-mask provenance, relationships, and machine-readable evaluation data.
- Wait for the full vector engine before producing debug artifacts.
  Reason not chosen: the mask/layer bundle is useful earlier and reduces risk in the hardest part of the system.
