# ADR 0020: Preserve Centerline Strokes as a Strategic Differentiator

Status: Accepted
Date: 2026-06-17

## Context

Many vectorizers trace stroke-like artwork as filled outline shapes. This can match pixels, but it produces output that is harder to edit and less useful for icons, sketches, signatures, technical drawings, CAD/CNC workflows, and line art.

Centerline tracing is a known capability in some tools, while Vectorizer.AI publicly states that it does not support centerline tracing. This makes true stroke reconstruction a meaningful differentiation area for Morphea.

## Decision Drivers

- Stroke-like inputs are common in icons, line drawings, diagrams, and lettering.
- Centerline strokes are more editable than narrow filled outlines.
- Caps, joins, stroke width, and variable-width information are semantically important.
- Filled outlines should remain available when centerline evidence is weak.
- Synthetic fixtures can provide ground-truth centerlines and stroke attributes.

## Decision

Morphea should treat centerline stroke reconstruction as a first-class candidate strategy.

The engine should generate stroke candidates with:

- centerline path
- stroke width or width profile
- cap style
- join style
- stroke color and alpha
- confidence and fallback outline shape

Stroke candidates should compete against filled outline candidates through render error, editability cost, topology, and stroke-likeness evidence.

## Consequences

The segment graph needs stroke-likeness evidence and skeleton/medial-axis style candidates.

Evaluation must include centerline distance, stroke width error, cap/join classification, and filled-outline false-positive rate.

The SVG exporter should preserve strokes in editable profiles and allow outline expansion only in compatibility profiles.

## Alternatives Considered

- Always trace stroke-like regions as filled outlines.
  Reason not chosen: visual fidelity can be acceptable, but editability and downstream utility are poor.
- Defer stroke reconstruction until after generic path tracing.
  Reason not chosen: once a stroke is treated as a filled region, centerline intent becomes harder to recover.
- Use centerline tracing for every narrow region.
  Reason not chosen: some narrow regions are real filled shapes; stroke candidates must compete with fill candidates.
