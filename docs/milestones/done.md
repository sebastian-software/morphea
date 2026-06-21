# Milestone Done

Date: 2026-06-21
Status: Current implementation snapshot

This file is the compact "done" view for milestone planning. The authoritative
long-form evidence remains in [Implementation Progress](../implementation-progress.md).

## Done or Seeded

| Milestone | Current state |
| --- | --- |
| M0 Repository and Runtime Foundation | Rust workspace, CLI skeleton, shared schemas, fixture validation, deterministic fixture drift checks, runtime contracts, tests, and GitHub Actions smoke workflow are in place. |
| M1a Fixture generator and schemas | The Golden generator now emits 197 committed fixtures, including primitives, strokes, repetition, same-color ambiguity, export-equivalence, lettering/icon-wordmark groups, configured backgrounds, materials, cutouts, foreground/background layers, degradation cases, occlusion cases, and the first synthetic logo/logotype fixtures. |
| M1b Evaluation harness | `eval` and `eval smoke --baseline-vectorize` render with `resvg`, compare raster metrics, emit reports/artifacts, and gate the committed Golden set. |
| M2 Raster evidence and LayerMaskBundle baseline | `analyze` emits palette evidence, color-family segments, antialias/coverage evidence, background-ignore evidence, material/deferred evidence, overlays, review operations, and visible IoU where ground truth exists. |
| M3 Baseline Shape Vectorizer | `vectorize` writes SVG, SceneGraph, RegionGraph, render metrics, topology metrics, editability metrics, construction decisions, and SVG compatibility results; editable smoke is green on the committed Golden set, and normalized generated-logo smoke now blocks on explicit path/node budgets. |
| M4 Topology, Negative Space, and Layer Reasoning | M4a occlusion is implemented; M4b has seeded cutout, foreground/background, same-color ambiguity, export-equivalence, and layer-order families. |
| M5 Strokes, Repetition, and Lettering Groups | Centerline stroke templates, unsupported stroke fallback, symmetry, repetition/instance candidates, pseudo-lettering groups, counters, and icon/wordmark separation are seeded and gated where supported. |
| M6 AI Proposal Layer | `AiProposalBundle`, provider validation, Python subprocess execution, empty and non-empty proposal providers, and deterministic-vs-AI ablation reporting are seeded with real model execution disabled by default. |
| M7 Robustness, Deferred Materials, and Product Surface | Low-resolution/noise/blur/palette/JPEG degradation fixtures, generated AI-logo robustness fixtures, narrow material reconstruction/deferred paths, deterministic test mode, smoke batch reports, compatibility sample, demo gallery, and product-through demo command are seeded. |

## Recent Validated Slice

- Added conservative perceptual palette clustering for logo normalization: palette candidates still map through stable RGB nearest-seed assignment, but candidate merging now also accepts OKLab-near foreground colors.
- Verified the perceptual merge against generated-logo gates without path/node regression: max path count stayed 13 and max node count stayed 10022 on the 10-logo smoke.
- Extended logo normalization provenance with `color_distance`, remapped-pixel, denoised-pixel, and antialias-boundary ratios so coverage evidence is comparable across input sizes.
- Added `morphea analyze --normalize-raster logo` for single-raster LayerMaskBundle analysis through the same Rust-core logo normalizer used by vectorization.
- Normalized analysis writes `normalized-input.png`, analyzes that effective input without downscaling, and records original input, effective input, and raster-normalization provenance in bundle metadata.
- Added `morphea vectorize logo-smoke`, a repeatable generated-logo robustness smoke over the committed `fixtures/generated/ai-logos` PNG inputs.
- The logo smoke gates normalized render pixel error, normalized edge error, path count, node count, and SVG compatibility, while keeping raw-input render comparison as non-blocking diagnostic evidence.
- Current generated-logo smoke is green on 10 fictional bank/trade/salon logos with max normalized pixel error 0.00055, max edge error 0.00427, max path count 13, and max node count 10022 against gates of 0.001, 0.005, 16, and 12000.
- Added a Rust-core logo raster normalizer exposed through `morphea vectorize --normalize-raster logo`.
- The normalizer preserves input resolution, estimates border background when not configured, dynamically clusters foreground colors, maps antialias/boundary pixels into dominant color families, removes small color components, writes `normalized-input.png`, and reports normalization provenance.
- The 10 AI-generated logo experiments now vectorize from raw 1254x1254 inputs through the native normalizer without external image tools; the worst path count in the measured set dropped to 13 while normalized render error stayed below 0.001.
- Added four synthetic logo/logotype Golden fixtures: two segment logotypes and two icon/wordmark logos.
- Golden fixture count increased from 193 to 197.
- Added the milestone plan requirement for a Rust-core logo-raster normalizer instead of external ImageMagick-style preprocessing.
- Verified before commit with fixture drift, eval/analyze/vectorize smoke, deterministic test mode, `cargo fmt`, `cargo clippy`, `cargo test`, and documentation consistency checks.
