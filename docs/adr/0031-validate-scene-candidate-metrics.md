# ADR 0031: Validate Scene Candidate Metrics

Status: Accepted
Date: 2026-06-18

## Context

Morphea's editable vectorization path emits scene graph nodes with metadata that
describes why a reconstruction was selected. The important early metrics are:

- `candidate_score`: normalized fit quality for a candidate.
- `candidate_confidence`: normalized confidence in a candidate assignment.
- `editability_cost`: non-negative cost used when comparing editable and
  faithful reconstructions.

These metrics are not mandatory for every node yet. The engine still contains
baseline, smoke, and placeholder paths where a meaningful score may not exist.
However, once a metric is emitted, downstream reports and future Golden gates
need a stable scale.

## Decision Drivers

- Keep emitted candidate metrics comparable across artifacts and reports.
- Avoid forcing placeholder scores while the scoring model is still maturing.
- Catch invalid numeric values in the shared schema before reports depend on
  them.
- Keep CLI commands, generated files, and future API usage on the same
  validation contract.

## Decision

`SceneGraph::validate()` accepts candidate metric metadata as optional, but
validates it when present:

- `candidate_score` must be a finite number in `[0, 1]`.
- `candidate_confidence` must be a finite number in `[0, 1]`.
- `editability_cost` must be a finite non-negative number.

The validation lives in the shared schema layer so CLI commands, future API
surfaces, fixture reports, and research tooling share the same contract.

## Consequences

Scene graphs can remain sparse during early milestone work, but emitted
candidate metrics already use the long-term scale. This keeps future primitive
recovery, editability, AI ablation, and export-profile gates interpretable.

## Alternatives Considered

### Require candidate metrics on every node immediately

Rejected for now. That would force fake values into smoke paths and make reports
less trustworthy. Required scores should come after the scoring model is stable.

### Leave metrics as unchecked report metadata

Rejected. Invalid score scales, strings, or negative costs would be accepted into
artifacts and make later regression gates ambiguous.

### Allow arbitrary score ranges

Rejected. Ratio metrics are easier to compare across deterministic candidates,
AI proposals, export profiles, and fixture families. If a future scorer needs a
raw unbounded value, it should use a separate field.

### Validate only in CLI commands

Rejected. Scene graphs are shared artifacts, not CLI-only output. Schema-level
validation keeps generated files and future library/API usage consistent.

### Gate exact score values in Golden fixtures now

Deferred. Exact threshold gates should wait until candidate scoring is mature.
The current decision only hardens the artifact contract.
