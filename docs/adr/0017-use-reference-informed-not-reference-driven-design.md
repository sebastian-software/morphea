# ADR 0017: Use Reference-Informed, Not Reference-Driven Design

Status: Accepted
Date: 2026-06-17

## Context

Morphea studies existing vectorizers, open-source tracers, commercial products, and research systems because they contain useful lessons. Potrace, VTracer, Vectorizer.AI, Vector Magic, Illustrator Image Trace, SAMVG, AmodalSVG, DiffVG, and related systems can reveal good algorithms, useful controls, common failure modes, and benchmark expectations.

But copying existing tools too closely would reproduce their limitations. The project goal is to build a better 2026-era pixel-to-vector engine, not a clone of older tracing pipelines or current commercial workflows.

References should therefore inform Morphea, not define it.

## Decision Drivers

- Competitor behavior is useful evidence, but it is not proof that an approach is optimal.
- Many existing vectorizers share the same failure modes: over-smoothing, visible-region tracing, poor layer recovery, weak primitive preservation, and limited inspectability.
- Modern AI, synthetic data, renderer verification, and explicit uncertainty models create options that older tools did not have.
- Open-source code can be educational, but licensing, architecture, assumptions, and dated constraints must be reviewed before reuse.
- The project needs a clear standard for when to adopt, adapt, benchmark, or reject an external idea.

## Decision

Morphea should use reference-informed design.

External systems should be evaluated as:

- evidence of known algorithms and product expectations
- benchmarks for quality, speed, and workflow
- sources of reusable ideas when they fit Morphea's goals
- sources of failure cases to avoid
- historical context for why certain tradeoffs exist

No external idea should be adopted blindly. Before using a reference idea, record:

- what problem it solves
- what assumptions it makes
- what failure modes it has
- whether newer 2026-era methods can do better
- how it affects shape fidelity, editability, inspectability, and implementation complexity
- whether it conflicts with Morphea's shape-first, layer-aware direction
- licensing and dependency implications when source code is involved

The default posture is:

```text
learn -> test -> adapt or reject -> verify against Morphea goals
```

Direct reuse is acceptable only when it is technically, legally, and architecturally justified.

## Consequences

Competitor dossiers should avoid treating external behavior as a target to copy. They should identify what to learn, what to benchmark, and what to improve beyond.

Research notes should separate:

- proven ideas to adapt
- open hypotheses to test
- outdated constraints to avoid
- explicit reasons not to follow a known approach

ADRs should continue to include alternatives considered and reasons rejected, especially when the selected approach differs from common vectorizer behavior.

Evaluations should include competitor-style baselines, but success should be measured against Morphea's goals, not only against parity with existing tools.

## Alternatives Considered

- Clone the strongest open-source baseline and improve incrementally.
  Reason not chosen: it would inherit assumptions around visible-region tracing and may block deeper layer, primitive, and uncertainty modeling.
- Copy commercial product behavior from observed outputs.
  Reason not chosen: commercial behavior is often opaque, tuned for product constraints, and not necessarily aligned with inspectable reconstruction.
- Ignore existing tools and research.
  Reason not chosen: this wastes known algorithmic work and misses important benchmarks and failure modes.
- Treat every known algorithm as equally relevant.
  Reason not chosen: some algorithms solve different problems, assume different input classes, or are obsolete under modern AI-assisted and renderer-verified workflows.
