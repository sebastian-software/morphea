# ADR 0027: Use a Conservative License and Dependency Policy

Status: Proposed
Date: 2026-06-18

## Context

Morphea studies open-source projects and research code with mixed licenses. Potrace and AutoTrace are GPL-family references, VTracer is MIT, and AI model weights may have research-only or non-commercial restrictions.

The project does not yet have a final repository license. Until the owner chooses one, code reuse must remain conservative.

## Decision Drivers

- License choices can constrain distribution and commercial use.
- Algorithm ideas can be learned without copying incompatible source.
- AI weights often have different terms than code.
- Planning documents should not imply that source reuse is allowed when only algorithm study is intended.

## Decision

Use an interim conservative policy:

- Do not copy GPL source into Morphea unless the project explicitly chooses GPL compatibility.
- Treat GPL projects as algorithm and behavior references only.
- Prefer dependencies with MIT, Apache-2.0, BSD, MPL-2.0, or similarly compatible licenses.
- Track model licenses separately from code licenses.
- Do not use outputs or service content from competitors for training/evaluation when terms forbid it.

Recommended final code license for owner review: dual MIT/Apache-2.0, matching common Rust ecosystem practice. This is not finalized by this ADR.

## Consequences

Competitor and research docs must flag source-inspection tasks with license cautions.

Before implementation imports a dependency or model checkpoint, its license should be recorded.

This ADR remains Proposed until the project owner confirms the final project license.

## Alternatives Considered

- Adopt GPL compatibility now.
  Reason not chosen: it would greatly constrain downstream use before product intent is settled.
- Ignore license checks during research.
  Reason not chosen: it risks contamination and later rework.
- Ban all source inspection.
  Reason not chosen: open-source references remain useful when handled carefully.
