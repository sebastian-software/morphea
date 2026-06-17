# ADR 0011: Preserve Lines, Corners, and Regular Curves

Status: Accepted
Date: 2026-06-17

## Context

Many raster-to-vector engines over-smooth traced contours. The result can be visually close at a glance but structurally wrong: straight edges become slightly curved Beziers, sharp corners become rounded, regular arcs become arbitrary cubic curves, and geometric logos lose their constructed character.

Morphea's goal is not just low pixel error. It should reconstruct editable shape intent. For icons and logos, straight lines, consistent corners, true arcs, circles, ellipses, and smooth regular curves are often more important than generic contour smoothness.

## Decision Drivers

- Shape-first MVP quality depends on preserving hard geometry.
- Editability improves when straight lines, arcs, and primitives remain explicit.
- Brand-critical shapes often rely on exact corners, parallel edges, symmetry, and consistent radii.
- Over-smoothing can lower node count while destroying construction intent.
- Synthetic fixtures can provide ground truth for line segments, corners, arcs, and curve continuity.

## Decision

Morphea should explicitly detect and preserve straight lines, sharp corners, arcs, and regular curves before falling back to generic Bezier smoothing.

Candidate generation should distinguish:

- straight line segments
- polylines and polygons
- sharp corners
- rounded corners with consistent radius
- circular arcs
- elliptical arcs
- circles and ellipses
- smooth freeform curves
- noisy or hand-drawn contours

The scoring model should penalize unnecessary curvature on edges that fit straight lines well, and it should penalize corner rounding when a sharp corner is supported by edge evidence.

Regular curves should be simplified into meaningful primitives or arcs when render error stays comparable to freeform Beziers. Generic cubic Beziers should be used when simpler geometric representations do not explain the boundary.

## Consequences

The contour pipeline needs line/arc/corner segmentation before final curve fitting.

Evaluation must include metrics for straight-edge preservation, corner preservation, arc recovery, and curvature consistency, not only node count and pixel error.

Synthetic fixtures must include hard-edged and regular-curve cases where over-smoothing is clearly wrong.

The engine may sometimes produce more segments than a naive smoothed path, but the result should be more editable and faithful to constructed vector artwork.

## Alternatives Considered

- Smooth every contour into cubic Beziers.
  Reason not chosen: this is a common source of bad vector output; it destroys straight edges, corners, and primitive intent.
- Always polygonize hard-edge shapes.
  Reason not chosen: it preserves straight edges but fails for circles, arcs, rounded rectangles, and smooth curves.
- Rely only on primitive fitting after freeform smoothing.
  Reason not chosen: once corners and straight lines are smoothed away, later primitive detection becomes less reliable.
- Treat line/arc preservation as a later cleanup feature.
  Reason not chosen: shape-first MVP quality depends on this from the beginning.
