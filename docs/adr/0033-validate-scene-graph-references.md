# ADR 0033: Validate Scene Graph References

Status: Accepted
Date: 2026-06-18

## Context

Morphea's vectorizer now emits `SceneGraph` artifacts with nodes and groups.
Groups are already used for same-color repetition hypotheses and will become
more important for lettering, symbols, layer reasoning, AI proposals, and future
correction operations.

The old implementation explored stricter scene graph validation around duplicate
IDs and group membership. That idea fits Morphea2's current architecture, but it
needs to be implemented against the typed `SceneGraph`, `SceneNode`, and
`SceneGroup` structs instead of copying the old file structure.

## Decision Drivers

- Keep scene graph grouping references reliable for future editor and AI work.
- Reject broken artifacts before they are written by the vectorizer.
- Preserve compatibility with typed Morphea2 schema structures.
- Avoid over-constraining group membership before multi-group hypotheses are
  designed.

## Decision

`SceneGraph::validate()` now checks:

- duplicate node IDs
- duplicate group IDs
- group children that reference unknown nodes
- node `parent_group` values that reference unknown groups
- optional candidate metric validity from ADR 0031

The CLI validates the generated scene graph before writing `scene_graph.json`.

## Consequences

Scene graph artifacts fail earlier when grouping structure is inconsistent. This
keeps repetition, lettering, layer, and AI-proposal work on top of a stricter
shared artifact contract without changing the SVG export format.

## Alternatives Considered

### Treat group references as report-only metadata

Rejected. Broken group references would make grouping, correction operations,
AI proposal targets, and future editor review unreliable.

### Validate only after reading scene graph artifacts

Rejected. The vectorizer should not write invalid artifacts when it can detect
the error locally.

### Require every grouped child to also set `parent_group`

Deferred. A group child list is enough to express membership, while
`parent_group` is a useful convenience for producers. Requiring perfect
bidirectional symmetry too early could make future multi-group hypotheses harder
to represent.

### Copy the old schema validation wholesale

Rejected. The old folder uses different schema shapes and file organization.
The portable idea is reference validation, not the exact implementation.
