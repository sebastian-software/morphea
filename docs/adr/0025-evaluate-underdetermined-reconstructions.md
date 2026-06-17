# ADR 0025: Evaluate Under-Determined Reconstructions

Status: Accepted
Date: 2026-06-18

## Context

Morphea's core differentiator is reconstructing likely vector structure, including hidden or occluded full shapes. A rendered raster comparison cannot always verify this. A circle behind a rectangle and a visible circle remainder can render identically.

ADR 0004 and ADR 0024 already require renderer-verified and multi-metric evaluation, but they need an explicit rule for cases where multiple constructions are render-equivalent.

## Decision Drivers

- Render error cannot prove every layer or amodal hypothesis.
- Synthetic fixtures can score construction ground truth; real images usually cannot.
- Hidden-shape claims should be inspectable and confidence-scored.
- Low-confidence amodal guesses should not be silently accepted.

## Decision

When render error is tied or effectively equivalent, Morphea should select among candidates using documented non-render evidence:

- primitive simplicity
- continuity behind occluders
- symmetry and repetition support
- topology consistency
- editability cost
- layer plausibility
- local evidence and uncertainty

Reports should separate:

- render-verifiable metrics, such as pixel/edge/color error
- construction-only metrics, such as amodal IoU and true layer order

Every accepted amodal or hidden-shape decision should include confidence and provenance. Low-confidence decisions should be exposed for review rather than treated as proven facts.

## Consequences

Synthetic fixtures remain essential for construction-only metrics.

Real-world reports must not imply that amodal reconstruction is objectively proven when the raster cannot prove it.

Evaluation reports need a place for amodal confidence, accepted/rejected construction alternatives, and review warnings.

## Alternatives Considered

- Let render error decide all candidates.
  Reason not chosen: render-equivalent SVGs can have very different editability and layer intent.
- Always prefer the simplest visible contour.
  Reason not chosen: it discards Morphea's main layer-reconstruction goal.
- Always prefer full hidden primitives.
  Reason not chosen: hidden primitives can be hallucinated when evidence is weak.
