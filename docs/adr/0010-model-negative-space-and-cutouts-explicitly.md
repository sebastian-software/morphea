# ADR 0010: Model Negative Space and Cutouts Explicitly

Status: Accepted
Date: 2026-06-17

## Context

Vector artwork often uses negative space intentionally. A visible white or transparent region is not always background. It can be a cutout, a hole in a compound path, a mask-like subtraction, or the result of a foreground shape covering another shape.

A raster-only interpretation can easily mistake negative space for disconnected background pixels. A naive tracer may produce visually plausible paths while losing the editable construction: compound paths, boolean subtraction, masks, and layer relationships.

Morphea's shape-first MVP needs to preserve this distinction because icons and logos often depend on cutouts, counters, rings, badges, letter-like holes, and overlapping shapes.

## Decision Drivers

- Shape fidelity requires correct topology, including holes and separations.
- Editability improves when negative space remains a compound path, cutout, mask, or layer relationship rather than arbitrary traced outlines.
- Human review needs understandable explanations for negative-space decisions.
- Synthetic fixtures can provide exact ground truth for holes, cutouts, occlusions, and boolean construction.
- The engine must distinguish an actual hole from a same-colored foreground shape or background gap.

## Decision

Model negative space and cutouts as first-class reconstruction candidates.

The engine should distinguish at least these cases:

- background space outside all shapes
- holes/counters inside a compound path
- cutouts created by boolean subtraction
- mask or clip-like negative regions
- foreground shapes that visually create negative space by covering lower layers
- transparent holes caused by alpha rather than color
- ambiguous negative regions requiring human review

Segment and shape data should track negative-space relationships explicitly:

- containment tree
- hole/counter candidates
- cutout candidates
- boolean/subtraction hypotheses
- foreground-over-background alternatives
- visible mask and amodal full-shape mask
- confidence and ambiguity notes

Human-readable review output should explain these choices, for example:

```text
Segment 12 is interpreted as a cutout inside shape 4, not as background.
Alternative: white foreground shape on top of blue circle. Rejected because layer cost is higher and compound topology matches the source.
```

## Consequences

Topology metrics become more important. The evaluator must measure hole count, containment, cutout recovery, and boolean/compound-path recovery, not just pixel similarity.

The synthetic fixture generator must include negative-space scenes: rings, counters, punched badges, same-color foreground/background ambiguity, alpha cutouts, and overlapping-shape alternatives.

The candidate generator must compare visually equivalent structures: compound path vs separate foreground shape vs clipped/masked layer. Visual fidelity alone cannot choose between them; editability and construction cost must decide when render error is similar.

Human review reports should flag ambiguous negative space instead of silently choosing a construction.

## Alternatives Considered

- Treat all negative space as background.
  Reason not chosen: loses counters, cutouts, and compound-path editability in common logo/icon cases.
- Always emit compound paths for holes.
  Reason not chosen: some apparent holes are actually foreground shapes or layer occlusions; forcing compound paths can produce wrong construction.
- Always emit visible geometry only.
  Reason not chosen: visually acceptable output can still be structurally wrong and hard to edit.
- Delay negative-space modeling until after MVP.
  Reason not chosen: holes and cutouts are common in simple shape-based icons and logos, so the shape-first MVP needs at least basic support.
