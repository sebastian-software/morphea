# Defaults for Open Work

Date: 2026-06-22
Status: Planning guardrails

- Keep batches small enough to validate fully before commit.
- Prefer generated or authored fictional test graphics before introducing
  licensed real-world media.
- Do not shell out to image tools in product paths; use Rust-core library code.
- Do not hard-code an eight-color target for logo normalization.
- Do not downscale arbitrary high-resolution logo inputs unless a configured
  performance limit requires it.
- Prefer conservative, gate-backed contour simplification for logo-normalized
  anti-aliased boundaries before adding heavier preprocessing.
- Before adding more generated logo images, inspect `structure_summary` and
  prefer improving path-only, primitive, icon, or lettering coverage on the
  current generated corpus.
- Treat `logo_path_segments` as a structural intermediate only; claim icon or
  lettering recovery only when those candidate groups are emitted and gated, and
  do not claim OCR or font recovery until those capabilities exist.
- Keep original rasters available for diagnostics even when normalized rasters
  drive strict gates.
- Prefer small cohesive fixture/mechanism batches with full drift, smoke, docs,
  and test validation before commit.
- Do not claim OCR, recognized text, font reconstruction, or live SVG text
  output from lettering-like grouping evidence.
- When a slice becomes green, move the durable summary to `done/` and leave only
  the remaining unsolved variation in `todo/`.
