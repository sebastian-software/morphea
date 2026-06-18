# ADR 0032: Validate AI Proposal Confidence

Status: Accepted
Date: 2026-06-18

## Context

Morphea treats AI output as proposals, not decisions. Proposal confidence is
therefore useful for ranking, reporting, rejection, and later ablation analysis,
but it must not become an opaque or provider-specific scale.

The initial `AiProposalBundle` schema already records proposal type, provenance,
targets, artifacts, and optional confidence. Without validation, a provider could
emit strings, negative values, unbounded scores, or non-finite values that make
reports and gates hard to compare.

## Decision Drivers

- Keep AI proposal confidence comparable across providers and reports.
- Preserve the rule that AI confidence is evidence, not output authority.
- Avoid forcing placeholder confidence onto proposals that are not probabilistic
  model outputs.
- Make provider boundary artifacts strict before real model integrations depend
  on them.

## Decision

`AiProposalBundle::validate()` keeps `confidence` optional, but validates it when
present:

- confidence must be finite
- confidence must be a ratio in `[0, 1]`

This is a schema contract only. It does not mean AI proposals are accepted by
confidence alone. The deterministic core must still score proposals through
geometry, topology, render parity, editability, and fixture-specific gates.

## Consequences

Future AI providers can remain optional and heterogeneous while sharing a simple
comparison contract. Reports can safely aggregate proposal confidence once
accepted, rejected, and harmful proposal accounting exists.

## Alternatives Considered

### Require confidence on every AI proposal

Rejected for now. Some deterministic or human-authored proposals may be
structured facts rather than probabilistic model outputs. Forcing a score would
encourage placeholder values.

### Allow provider-specific confidence scales

Rejected. Provider-specific scales make ablations and mixed proposal banks hard
to compare. If a provider needs raw logits or costs, those values should live in
provider metadata with explicit names.

### Ignore invalid confidence until M6 execution exists

Rejected. Boundary artifacts should become strict before providers depend on
them. Catching invalid confidence now keeps Python providers and future model
experiments aligned with Rust-side validation.

### Accept AI proposals based on confidence alone

Rejected. Confidence is evidence, not authority. Proposals still need renderer
and structure verification before they influence output.
