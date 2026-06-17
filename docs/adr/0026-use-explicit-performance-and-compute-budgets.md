# ADR 0026: Use Explicit Performance and Compute Budgets

Status: Accepted
Date: 2026-06-18

## Context

Morphea's architecture generates multiple candidates, renders candidates, compares them, and may use AI proposals. This can become combinatorial and slow without explicit budgets.

Performance is part of correctness because budget exhaustion can silently reduce search quality.

## Decision Drivers

- Render-in-the-loop optimization needs bounded work.
- Candidate search must remain inspectable and reproducible.
- CI should detect performance regressions early.
- High-quality `512x512` fixtures are the first target size.

## Decision

Morphea should treat performance and compute budgets as first-class evaluation parameters.

Initial target corridors, to be calibrated after M1/M3 measurements:

- input edge target: `512x512` primary, `256x256` normal MVP
- smoke fixture evaluation: seconds, not minutes
- per-image candidate count: bounded by segment and global budgets
- render evaluations: counted and reported
- peak memory: measured and reported

Every run should log:

- candidate counts
- render-call counts
- elapsed time
- peak memory when available
- budget settings
- budget-exhausted or truncated-search warnings

## Consequences

Evaluation reports need performance fields.

The CI plan should include a `perf` tier or perf metrics inside nightly/core runs.

Search quality must be interpreted together with budget warnings.

## Alternatives Considered

- Ignore performance until the algorithm works.
  Reason not chosen: uncontrolled search can make early results misleading and later optimization expensive.
- Hardcode one global budget.
  Reason not chosen: simple icons, complex logos, and AI-assisted runs need different profiles.
- Optimize only for speed.
  Reason not chosen: quality remains primary; budgets exist to make tradeoffs visible.
