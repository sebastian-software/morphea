# ADR 0029: Version Boundary Schemas and CLI Contracts

Status: Accepted
Date: 2026-06-18

## Context

Multiple ADRs require versioned boundary objects: `LayerMaskBundle` ([ADR 0012](0012-output-layer-mask-bundles-for-review.md)), `CorrectionOperation` ([ADR 0023](0023-treat-segmentation-corrections-as-graph-edits.md)), `SceneGraph` and `ExportProfile` ([ADR 0022](0022-separate-export-profiles-from-scene-reconstruction.md)), the Rust/Python boundary objects ([ADR 0006](0006-use-rust-core-with-python-ai-layer.md)), and AI proposal artifacts. This ADR is the shared versioning umbrella for all of them. Without one convention, these schemas will drift.

## Decision Drivers

- Rust/Python boundaries must be stable enough for replay and regression testing.
- CLI output may become a public contract.
- Unknown fields and older artifacts should fail predictably.
- Breaking changes must be explicit.

## Decision

Use a shared `schema_version` convention for durable JSON artifacts.

Rules:

- use semantic version strings, such as `"1.0.0"`
- reject unknown major versions
- tolerate unknown minor fields where safe
- preserve unknown fields only when pass-through semantics are explicitly supported
- include producer name and version in reports
- document breaking changes in the relevant schema changelog once schemas exist

CLI commands should also expose a machine-readable version and should not silently change JSON output shape across major versions.

## Consequences

All durable artifacts need `schema_version`.

Schema validation becomes part of M0/M1.

The Rust core can reject incompatible Python proposal artifacts early.

## Alternatives Considered

- Version each schema independently with unrelated conventions.
  Reason not chosen: it increases integration drift.
- Skip versioning until public API work.
  Reason not chosen: fixtures and AI proposal artifacts are already public-enough contracts for the project.
