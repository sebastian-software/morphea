# ADR 0005: Use Small Conventional Commits

Status: Accepted
Date: 2026-06-17

## Context

The project is expected to evolve through research notes, ADRs, competitor dossiers, implementation experiments, benchmark assets, and eventually production code. Large mixed commits would make it harder to review intent, revert mistakes, track decisions, and understand how the project evolved.

A consistent commit convention also makes history easier to scan and enables future automation around changelogs, release notes, and issue references.

## Decision Drivers

- Keep research, ADR, documentation, fixture, and implementation changes reviewable.
- Make it possible to revert a mistaken decision without dropping unrelated progress.
- Preserve a useful history for future milestone planning and release notes.
- Avoid hiding architectural changes inside broad documentation or code batches.

## Decision

Use small, logically focused commits with Conventional Commit messages.

Commit messages should follow this shape:

```text
<type>(optional-scope): <description>
```

Preferred types:

- `docs`: documentation, research notes, ADRs, README updates
- `feat`: user-visible functionality or new product capability
- `fix`: bug fixes
- `refactor`: internal code restructuring without behavior change
- `test`: tests, fixtures, benchmark cases
- `build`: build system, dependencies, packaging
- `ci`: continuous integration
- `chore`: repository maintenance that does not fit the above

Commits should be split by intent. Prefer several small commits over one broad commit when changes cover different concerns, such as ADR policy, project positioning, competitor research, AI model research, and implementation code.

## Consequences

Project history will be easier to review and bisect.

Documentation-only work should still be committed carefully rather than batched into one large change.

Some work may require temporary staging discipline, especially when multiple related documents are edited in one session.

## Alternatives Considered

- Large milestone commits: rejected because they obscure why individual decisions were made.
- No commit convention: rejected because the project will likely grow across research, code, tests, and benchmarks.
- Strict one-file-per-commit rule: rejected because it can be too granular when a single logical change touches an index and a document.
