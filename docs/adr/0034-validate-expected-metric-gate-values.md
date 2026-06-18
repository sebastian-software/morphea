# ADR 0034: Validate Expected Metric Gate Values

Status: Accepted
Date: 2026-06-18

## Context

Golden fixtures use `expected_metrics.json` to define render, topology,
editability, grouping, stroke, cutout, and future AI-ablation gates. These gates
are the regression contract for the milestone implementation.

The old implementation explored stricter expected-metric validation. Morphea2's
schema is different, using a list of `MetricGate` entries, but the same concern
applies: invalid values should fail during fixture loading rather than producing
ambiguous evaluation results.

## Decision Drivers

- Keep Golden fixture gates trustworthy as regression contracts.
- Fail invalid fixture data at load time instead of during metric evaluation.
- Avoid hidden normalization such as skipping or clamping bad values.
- Preserve Morphea2's current gate-list schema while porting the useful
  validation rule.

## Decision

`ExpectedMetrics::validate()` validates the schema version and rejects any gate
whose optional `value` is non-finite or negative.

`FixtureBundle::load()` now calls this validation after reading
`expected_metrics.json`.

## Consequences

Broken fixture expectations are caught at load time. This keeps regression gates
trustworthy as the Golden corpus expands from primitive fixtures into topology,
layering, strokes, grouping, AI proposals, and degraded-input tiers.

## Alternatives Considered

### Let evaluation skip invalid gate values

Rejected. Invalid Golden data should fail early. Skipping makes broken fixtures
look like intentionally missing gates.

### Clamp invalid values to zero

Rejected. Clamping hides authoring mistakes and can turn a bad fixture into a
stricter or looser fixture without any visible explanation.

### Allow negative values for future custom metrics

Rejected for current Golden gates. Existing render, topology, editability,
grouping, stroke, cutout, palette, and ablation metrics are naturally
non-negative. A future signed metric should use an explicitly named field or a
separate validation rule.

### Copy the old expected-metrics schema

Rejected. Morphea2's gate-list representation is better suited to multiple
metric families and per-family blocking behavior. The portable idea is early
validation, not the old data shape.
