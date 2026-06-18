# ADR 0023: Treat Segmentation Corrections as Graph Edits

Status: Accepted
Date: 2026-06-17

## Context

Competitor workflows expose correction operations such as split, merge, edit, zap, palette assignment, and background handling. These can look like UI features, but they represent deeper operations on segmentation and layer structure.

Morphea needs correction concepts even before an interactive UI exists because automated repair, AI proposals, human review, and future editing should all modify the same underlying structures.

## Decision Drivers

- Segmentation errors are inevitable.
- Corrections should be inspectable, repeatable, and testable.
- AI repair and human repair should use the same operation model where possible.
- Provenance matters: reviewers should know whether a region came from deterministic analysis, AI proposal, or correction.
- Structured edits are easier to evaluate than opaque mask replacement.

## Decision

Morphea should model segmentation correction operations as structured graph edits.

Initial operations should include:

- split segment
- merge segments
- delete or suppress segment
- assign palette color
- mark ignored color or background
- reclassify vectorization strategy
- mark gap, cutout, stroke, raster fallback, or deferred material
- group or ungroup segments
- promote repeated elements to symbol/instance candidates

Each correction should record source, target ids, reason, confidence, provenance, and affected masks or relationships.

Initial schema implementation:

- `CorrectionOperation.operation_type` is typed, not free text.
- `CorrectionTarget` stores `target_id` plus target kind, so operations can reference segments, masks, palette entries, layers, groups, primitives, or regions.
- `inputs` and `outputs` are target lists, allowing split, merge, zap-like deletion, palette reassignment, layer reorder, grouping, primitive override, and uncertainty annotation to share one operation-log shape.
- `rationale` records the human-readable reason; confidence and provenance can live in typed fields later or in operation metadata until the first AI proposal provider exists.

## Consequences

The segment graph and layer-mask bundle need stable ids and an operation log. The `CorrectionOperation` schema is versioned under the shared convention in [ADR 0029](0029-version-boundary-schemas-and-cli.md).

Automated repair can be implemented as proposed graph edits before any UI exists.

Future interactive tooling can call the same operations instead of creating a separate correction model.

## Alternatives Considered

- Treat corrections as manual mask edits only.
  Reason not chosen: raw mask replacement is hard to audit, replay, test, or translate into higher-level structure.
- Defer correction modeling until UI work starts.
  Reason not chosen: AI proposals and automated repair already need a structured way to change segmentation.
- Let every subsystem mutate graph state ad hoc.
  Reason not chosen: it makes provenance, debugging, and evaluation much harder.
