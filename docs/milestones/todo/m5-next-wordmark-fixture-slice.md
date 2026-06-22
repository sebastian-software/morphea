# M5 Todo: Next Wordmark Fixture Slice

Date: 2026-06-22
Status: Open next slice

## Target

Add one fictional authored wordmark or compact logo fixture that introduces a
materially new lettering shape family beyond the current seeded cases.

Good first candidates:

- a diamond, notched, or polygonal counter inside a block-like glyph;
- broader stroke-contrast-like glyph geometry that is not just another tapered
  polygon;
- a curved or mixed component arrangement that exposes a new grouping failure
  in the current primitive recovery.

## Scope

- Keep the fixture synthetic and fictional.
- Keep recognition geometric: no OCR, recognized text, font matching, or SVG
  `<text>` output claim.
- Prefer one focused mechanism change over a larger generated batch.
- Reuse the existing smoke/report path; do not create a parallel unchecked
  report.

## Acceptance Bar

- New fixture ground truth documents the expected editable grouping.
- Vectorization emits stable primitive or lettering-like groups for the new
  shape family.
- Reports include the new case without increasing path-only or generic-path
  regressions.
- Relevant targeted tests, fixture drift checks, docs consistency, and Rust
  checks are green before the slice moves to `done/`.
