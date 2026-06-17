# ADR 0001: Use English as the Working Language

Status: Accepted
Date: 2026-06-17

## Context

The project is expected to accumulate architecture notes, implementation plans, code comments, issue descriptions, PR descriptions, and technical discussions over time. A consistent working language reduces ambiguity and makes the material easier to reuse in code, documentation, tests, and collaboration workflows.

## Decision Drivers

- Keep durable artifacts consistent across code, docs, tests, issues, and reviews.
- Avoid switching language conventions between API names, implementation notes, and research references.
- Make collaboration easier for contributors who do not speak German.
- Preserve non-English source material only when the original wording matters.

## Decision

Use English as the working language for the project.

All architecture notes, implementation plans, code comments, issue descriptions, PR descriptions, and technical discussions should use English unless there is a specific reason to quote or preserve non-English source material.

## Consequences

Project documentation and future ADRs will be written in English.

German can still be used in conversation when helpful, but durable project artifacts should be English by default.

## Alternatives Considered

- Mixed German and English: rejected because it would fragment long-lived project documentation.
- German-only documentation: rejected because code, APIs, issues, and broader technical references are more naturally maintained in English.
