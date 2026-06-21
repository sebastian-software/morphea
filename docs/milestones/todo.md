# Milestone Todo

Date: 2026-06-21
Status: Current planning queue

This file is the compact "todo" view for milestone planning. The detailed
target bars remain in [Implementation Milestones](../implementation-milestones.md).

## Near-Term Todo

| Area | Next work |
| --- | --- |
| M2 logo-raster normalization | Implement a Rust-core normalizer for vector-like logo/icon rasters. Preserve input resolution by default, infer dominant colors dynamically in a perceptual color space, classify antialias/boundary pixels as coverage evidence, denoise small components independent of background, and record provenance in reports. |
| M7a AI-logo robustness | Keep AI-generated logo rasters as experiment/qualitative evidence before promotion to Golden fixtures. Gate normalized output with strict render comparison against the normalized input plus path/node budgets; keep raw-input comparison diagnostic. |
| M3 path/node control | Prevent visually close but uneditable results such as raw AI-logo traces with hundreds of paths or millions of nodes from passing as success. |
| M1 qualitative review gate | Curate approved qualitative samples with clear source/license/permission metadata before making the real-world release gate ready. |
| M5 lettering/logotypes | Expand beyond pseudo-letter groups toward more realistic logotypes while still avoiding OCR/font reconstruction claims until separately justified. |

## Later Todo

| Area | Next work |
| --- | --- |
| M4 topology and layers | Broaden layer reasoning, amodal reconstruction, latent gap handling, and same-color ambiguity policies beyond the seeded fixture families. |
| M6 AI proposals | Add real proposal providers only after deterministic baselines and ablation gates can reject harmful proposals reliably. |
| M7b materials | Continue narrow material reconstruction where renderer-verified evidence supports it; otherwise classify unsupported effects as deferred material or raster fallback. |
| M7c product surface | Expand batch/API-ready reports, review artifacts, demo galleries, and compatibility checks without forking the smoke-gated report path. |
| Generated matrix | Add reproducible generated-matrix tiers once the Golden set and report contracts remain stable under the current smoke gates. |

## Defaults for Open Work

- Do not shell out to image tools in product paths; use Rust-core library code.
- Do not hard-code an eight-color target for logo normalization.
- Do not downscale arbitrary high-resolution logo inputs unless a configured performance limit requires it.
- Keep original rasters available for diagnostics even when normalized rasters drive strict gates.
- Prefer small cohesive fixture/mechanism batches with full drift, smoke, docs, and test validation before commit.
