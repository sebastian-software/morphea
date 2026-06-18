# ADR 0035: Validate Ground Truth References

## Status

Accepted

## Context

Golden fixtures are the main regression mechanism for Morphea. Their
`ground_truth.json` files describe expected shapes, visible masks, topology, and
groups. Later milestones depend on those groups for repetition, lettering,
layering, stroke, cutout, and AI-proposal evaluation.

The old implementation explored validation for duplicate primitive IDs and
unknown group members. Morphea2 uses different names (`ShapeTruth`,
`GroupTruth`, `children`), but the same contract is needed.

## Decision

`GroundTruth::validate()` now checks:

- duplicate `shape_id` values
- duplicate `group_id` values
- group children that reference unknown shapes

`FixtureBundle::load()` calls this validation after reading `ground_truth.json`.

## Alternatives Considered

### Trust fixture authors and let evaluation discover bad ground truth

Rejected. Evaluation metrics can become misleading when the truth data itself is
inconsistent. Broken truth data should fail before metrics run.

### Validate only groups used by current smoke metrics

Rejected. Ground truth is a durable artifact. It should remain valid even when a
given metric family is not currently enabled.

### Require every shape to belong to a group

Rejected. Many primitive fixtures are intentionally ungrouped. Grouping is a
semantic layer, not a requirement for every shape.

### Copy the old ground-truth schema

Rejected. Morphea2 already has a fixture schema that maps cleanly to its current
generator and evaluation harness. The useful part to port is reference
validation.

## Consequences

Fixture loading now catches inconsistent group truth early. This strengthens the
Golden corpus as Morphea moves from primitive recovery into grouping, lettering,
layer reasoning, and AI proposal evaluation.
