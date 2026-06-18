# ADR 0039: Add AI Proposal Validation CLI

Status: Accepted
Date: 2026-06-18

## Context

M6 requires a Python proposal provider interface, but the deterministic Rust core
must remain usable without AI. The shared `AiProposalBundle` schema already
exists, but there was no command-line surface for validating a provider-produced
bundle before importing it into evaluation or vectorization workflows.

The next useful M6 step is therefore not a model runtime. It is a small boundary
command that proves provider artifacts can be read, validated, and summarized by
the Rust CLI.

## Decision Drivers

- Exercise the Python-to-Rust proposal boundary before model runtime work.
- Keep deterministic Morphea usable without AI dependencies.
- Give Python providers and research scripts a public validation target.
- Reject malformed provider artifacts before they enter evaluation or
  vectorization workflows.

## Decision

Add:

```text
morphea ai validate-proposals <bundle.json>
```

The command reads an `AiProposalBundle`, validates the schema and proposal
confidence contract, and prints a JSON summary containing the input ID, provider,
proposal count, and artifact count.

## Consequences

M6 now has a minimal CLI boundary for AI proposal artifacts while keeping AI
disabled by default. Future work can add provider execution, import into
analysis/vectorization, and ablation reports without changing the initial bundle
validation surface.

## Alternatives Considered

### Start by running a Python model provider

Rejected for this slice. That would introduce dependency, environment, and model
selection risk before the interchange contract is exercised.

### Add AI proposal ingestion directly to vectorization

Deferred. Vectorization should eventually consume accepted/rejected proposals,
but validation should be possible independently so provider outputs can be
debugged without changing SVG reconstruction.

### Keep validation as a Rust unit test only

Rejected. Python providers and research scripts need a public command to target,
not only an internal type test.

### Accept arbitrary provider JSON and normalize later

Rejected. Provider outputs should fail early when they do not match the shared
artifact contract. Otherwise ablation reports and proposal scoring become
ambiguous.
