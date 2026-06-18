# ADR 0041: Import AI Proposals as Report Evidence

Status: Accepted
Date: 2026-06-18

## Context

M6 requires ablation reporting for deterministic-only versus
deterministic-plus-AI runs. Morphea already has an `AiProposalBundle` schema and
a CLI command that validates provider artifacts, but evaluation reports did not
yet have a path to include proposal artifacts.

The scoring pipeline for accepting AI proposals does not exist yet. Accepting
proposals based only on provider confidence would violate the core rule that AI
proposes and the deterministic renderer-verified core decides.

## Decision Drivers

- Prepare AI ablation reporting before proposal scoring exists.
- Preserve deterministic evaluation behavior while importing proposal evidence.
- Avoid treating provider confidence as acceptance authority.
- Give future providers a stable report integration target.

## Decision

Add an optional `--ai-proposals <bundle.json>` argument to `morphea eval`.

When provided, evaluation:

- reads and validates the `AiProposalBundle`
- records `ai_proposal_metrics.enabled = true`
- records all proposals as `rejected`
- records `accepted = 0` and `harmful = 0`
- attaches the bundle as an `AiProposalBundle` artifact
- records provider metadata in the report metadata

This is explicitly report-only until proposal scoring exists.

## Consequences

AI proposal bundles can now appear in evaluation reports without influencing SVG
output. This preserves deterministic behavior while preparing the report schema
for accepted/rejected/harmful ablation metrics.

## Alternatives Considered

### Accept proposals based on confidence

Rejected. Confidence is not enough to prove visual fidelity, topology,
editability, or grouping correctness.

### Wait until full AI scoring exists

Rejected. Importing proposal artifacts into reports now gives provider work a
stable integration target and prepares ablation accounting incrementally.

### Add AI proposal support only to vectorization

Deferred. Evaluation is the right first integration point because it already owns
reporting, artifacts, and metrics. Vectorization can consume accepted proposals
later.

### Treat unscored proposals as accepted

Rejected. Until Morphea can score proposals against geometry and render parity,
the safe accounting state is rejected/not-used evidence.
