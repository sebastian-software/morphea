# ADR 0024: Use Multi-Metric Quality Gates

Status: Accepted
Date: 2026-06-17

## Context

Morphea needs to decide automatically whether a vectorization result is good. Rendering the output SVG and comparing it to the source raster is necessary, but it is not sufficient.

A result can have low pixel error while being structurally poor: thousands of tiny paths, rounded straight edges, missing holes, wrong layer construction, filled outlines instead of strokes, or no useful grouping. Conversely, a result can have good structure but fail visually in a small critical area.

Quality therefore needs multiple gates and scores.

## Decision Drivers

- Shape fidelity must remain the first priority.
- Pixel error alone cannot measure editability, topology, primitives, strokes, grouping, or layer intent.
- Synthetic fixtures can provide ground truth for structure, not just rendered appearance.
- Real-world inputs often lack ground truth, so they need confidence scores and review artifacts.
- High-quality inputs should have stricter gates than low-resolution or degraded inputs.

## Decision

Morphea should use multi-metric quality gates instead of relying on pixel diff alone.

Every full vectorization run should evaluate at least:

- visual fidelity through rendered raster comparison
- edge and boundary fidelity
- topology correctness
- primitive and transformed-primitive recovery
- stroke and centerline recovery
- editability cost
- grouping and layer quality
- artifact-overfit and unsupported-detail penalties
- robustness across render sizes or degradations where applicable

Pixel/render comparison is a required gate. A candidate that visibly fails should not pass because it is editable. But a candidate that renders well can still fail quality if it is structurally wrong or uneditable.

The quality model should treat different fixture types differently:

- synthetic fixtures: strict visual, topology, primitive, stroke, grouping, and editability metrics
- hand-curated fixtures: targeted expected-behavior checks
- real-world fixtures: visual score, structural confidence, warnings, and review overlays
- low-quality inputs: lower confidence and more fallback/review tolerance

## Consequences

Evaluation reports must include separate metric groups rather than a single score.

Optimization should use visual error as a dominant signal, but editability and structure should break ties and reject pathological outputs.

Regression tests should fail on structural regressions even when global pixel error remains low.

Human review tools should show why a result failed: visual mismatch, topology error, primitive loss, stroke loss, overfitting, excessive nodes, or low confidence.

## Alternatives Considered

- Use rendered pixel difference as the only quality metric.
  Reason not chosen: it cannot distinguish an editable SVG from an unmaintainable pile of paths when both render similarly.
- Use editability metrics as the primary quality metric.
  Reason not chosen: a clean SVG structure is useless if it visibly fails to match the source.
- Collapse all metrics into one global score.
  Reason not chosen: a single score hides failure causes and makes debugging, optimization, and review harder.
- Rely on human review for quality decisions.
  Reason not chosen: human review is useful, but the engine needs automated gates for regression testing, optimization, and batch workflows.
