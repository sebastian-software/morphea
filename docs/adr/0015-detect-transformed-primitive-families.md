# ADR 0015: Detect Transformed Primitive Families

Status: Accepted
Date: 2026-06-17

## Context

Many vector-like raster images contain elements that are still based on simple primitives even when they are rotated, skewed, scaled, perspectively distorted, warped, clipped, or partially occluded. Examples include rotated rectangles, skewed badges, ellipses derived from circles, perspective-like panels, transformed icon components, and repeated symbols under different transforms.

Generic contour tracing can match the visible pixels, but it often loses the construction idea. A rotated rectangle becomes four unrelated path segments. A transformed circle becomes an arbitrary Bezier loop. A repeated element under transform becomes separate unrelated geometry.

Morphea should infer primitive families and their transforms when this explains the raster at comparable visual error.

## Decision Drivers

- Editability improves when users can move, resize, rotate, or adjust a transformed primitive instead of editing many path nodes.
- Shape fidelity for logos often depends on preserving constructed geometry under transform.
- Repeated transformed elements can be represented as instances or related groups.
- Occlusion and clipping are easier to reason about when the hidden full primitive is known.
- Synthetic fixtures can provide ground truth for transformed primitives and repeated transformed groups.

## Decision

Morphea should detect transformed primitive families as first-class shape candidates.

Candidate fitting should include:

- translated, rotated, and scaled primitives
- skewed and affine-transformed primitives
- perspective-like quadrilaterals where supported by evidence
- circles represented as ellipses under non-uniform scale
- rounded rectangles under rotation or affine transform
- repeated elements with shared base geometry and per-instance transforms
- clipped or partially visible transformed primitives

The internal shape model should distinguish base geometry from transform where practical:

```text
ShapeCandidate {
  basePrimitive
  transform
  visibleMask
  inferredFullShape
  clippingOrOcclusion?
  renderError
  editCost
}
```

Freeform paths remain valid, but they should lose to transformed primitives when the primitive explains the pixels with comparable error and better editability.

## Consequences

Primitive fitting must not only test axis-aligned shapes. It needs transform-aware fitting and scoring.

The evaluation corpus should include rotated, skewed, non-uniformly scaled, clipped, and repeated primitives.

The renderer-verified optimization loop should compare freeform path candidates against transformed primitive candidates.

The SVG export layer should preserve transforms when that remains editable and renderer-compatible. It may bake transforms into path coordinates only when export profile or compatibility requires it.

## Alternatives Considered

- Trace transformed elements as generic paths.
  Reason not chosen: it can match pixels, but it destroys editability and repeated-structure recovery.
- Normalize every segment to an axis-aligned primitive before fitting.
  Reason not chosen: normalization itself is uncertain and can introduce errors; transform estimation should be part of candidate scoring.
- Only detect axis-aligned primitives in the MVP.
  Reason not chosen: rotated logos, icons, badges, and UI elements are common enough that axis-only primitives would make the MVP feel structurally weak.
- Use AI to label transformed primitives without deterministic fitting.
  Reason not chosen: AI can propose likely structure, but final geometry must still be verified by fitting and rendering.
