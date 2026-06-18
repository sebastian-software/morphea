# ADR 0040: Add Empty Python Proposal Provider

Status: Accepted
Date: 2026-06-18

## Context

ADR 0028 chooses a file/subprocess boundary between Python proposal providers
and the Rust core. ADR 0039 adds a Rust CLI command for validating
`AiProposalBundle` artifacts. The next M6 step should prove that Python research
code can emit a bundle that Rust can validate, without introducing model
dependencies or changing deterministic smoke behavior.

## Decision Drivers

- Prove the file/subprocess proposal boundary with a runnable artifact.
- Avoid adding model dependency, environment, or runtime cost to the first M6
  slice.
- Keep Python providers limited to hypotheses and metadata, not final SVG
  output.
- Defer subprocess execution policy until the file contract is stable.

## Decision

Add `research/python/empty_proposal_provider.py`.

The script writes a schema-compatible `AiProposalBundle` with:

- provider identity
- input ID
- no proposals
- no artifacts
- metadata marking it as a boundary smoke artifact

It is intentionally not a model provider and does not perform image analysis.

## Consequences

The M6 boundary is now executable end to end with no AI runtime. Future Python
providers can replace the empty provider while keeping the same validation
surface and optional-AI architecture.

## Alternatives Considered

### Start with SAM, DINO, or another real model provider

Rejected for this step. Model dependencies would make the first boundary test
environment-sensitive and slow. A real provider should target the same artifact
contract after the boundary is proven.

### Keep the Python directory as documentation only

Rejected. A runnable no-op provider is more useful than prose because it can be
used in CI, examples, and future provider tests.

### Generate final SVG from Python

Rejected. Python proposal providers should emit hypotheses and metadata. The
Rust core remains responsible for scoring, renderer verification, and final SVG
selection.

### Make the Rust CLI execute the Python script now

Deferred. Direct subprocess execution introduces path, environment, and timeout
policy questions. For now the file boundary is explicit: Python writes a bundle,
Rust validates it.
