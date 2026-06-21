# Defaults for Open Work

Date: 2026-06-21
Status: Planning guardrails

- Do not shell out to image tools in product paths; use Rust-core library code.
- Do not hard-code an eight-color target for logo normalization.
- Do not downscale arbitrary high-resolution logo inputs unless a configured
  performance limit requires it.
- Keep original rasters available for diagnostics even when normalized rasters
  drive strict gates.
- Prefer small cohesive fixture/mechanism batches with full drift, smoke, docs,
  and test validation before commit.
