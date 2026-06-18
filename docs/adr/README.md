# Architecture Decision Records

This directory contains Architecture Decision Records (ADRs) for the pixel-to-vector engine.

ADRs are used to capture durable decisions about goals, architecture, modeling choices, tradeoffs, and implementation direction. Exploratory notes can stay in the working document; once an idea becomes a direction we want to preserve, it should be recorded here as an ADR.

## Rules

- Working language is English.
- Start new ADRs from [0000-template.md](0000-template.md).
- Use one ADR per decision.
- Keep ADRs short and concrete.
- Record status, date, context, decision drivers, decision, consequences, and alternatives considered, not just the final decision.
- Every ADR must include meaningful alternatives that were considered but not chosen, with a concrete reason for each rejection.
- If an obvious alternative was not evaluated in depth, say why it was out of scope rather than omitting it.
- Do not rewrite accepted ADRs for normal evolution. Add a new ADR that supersedes the old one.
- Use status values consistently: `Proposed`, `Accepted`, `Superseded`, or `Rejected`.

## Index

| ADR | Status | Title |
| --- | --- | --- |
| [0001](0001-use-english-as-working-language.md) | Accepted | Use English as the working language |
| [0002](0002-use-segment-level-classification.md) | Accepted | Use segment-level classification instead of global image classification |
| [0003](0003-use-ai-as-assistance-layer.md) | Accepted | Use AI as an assistance layer, not as the final SVG authority |
| [0004](0004-use-renderer-verified-optimization.md) | Accepted | Use renderer-verified optimization as the primary visual gate |
| [0005](0005-use-small-conventional-commits.md) | Accepted | Use small Conventional Commits |
| [0006](0006-use-rust-core-with-python-ai-layer.md) | Accepted | Use a Rust core with a Python AI layer |
| [0007](0007-use-synthetic-first-evaluation-corpus.md) | Accepted | Use a synthetic-first evaluation corpus |
| [0008](0008-use-resvg-as-canonical-evaluation-renderer.md) | Accepted | Use resvg as the canonical evaluation renderer |
| [0009](0009-use-shape-first-mvp-scope.md) | Accepted | Use a shape-first MVP scope |
| [0010](0010-model-negative-space-and-cutouts-explicitly.md) | Accepted | Model negative space and cutouts explicitly |
| [0011](0011-preserve-lines-corners-and-regular-curves.md) | Accepted | Preserve lines, corners, and regular curves |
| [0012](0012-output-layer-mask-bundles-for-review.md) | Accepted | Output layer mask bundles for review |
| [0013](0013-model-raster-sampling-and-antialias-uncertainty.md) | Accepted | Model raster sampling and antialias uncertainty |
| [0014](0014-use-evidence-preserving-preprocessing.md) | Accepted | Use evidence-preserving preprocessing |
| [0015](0015-detect-transformed-primitive-families.md) | Accepted | Detect transformed primitive families |
| [0016](0016-preserve-latent-gaps-between-elements.md) | Accepted | Preserve latent gaps between elements |
| [0017](0017-use-reference-informed-not-reference-driven-design.md) | Accepted | Use reference-informed, not reference-driven design |
| [0018](0018-group-letterforms-without-ocr.md) | Accepted | Group letterforms without OCR |
| [0019](0019-prioritize-high-quality-raster-inputs-first.md) | Accepted | Prioritize high-quality raster inputs first |
| [0020](0020-preserve-centerline-strokes-as-strategic-differentiator.md) | Accepted | Preserve centerline strokes as a strategic differentiator |
| [0021](0021-support-palette-constraints-as-segmentation-evidence.md) | Accepted | Support palette constraints as segmentation evidence |
| [0022](0022-separate-export-profiles-from-scene-reconstruction.md) | Accepted | Separate export profiles from scene reconstruction |
| [0023](0023-treat-segmentation-corrections-as-graph-edits.md) | Accepted | Treat segmentation corrections as graph edits |
| [0024](0024-use-multi-metric-quality-gates.md) | Accepted | Use multi-metric quality gates |
| [0025](0025-evaluate-underdetermined-reconstructions.md) | Accepted | Evaluate under-determined reconstructions |
| [0026](0026-use-explicit-performance-and-compute-budgets.md) | Accepted | Use explicit performance and compute budgets |
| [0027](0027-use-conservative-license-and-dependency-policy.md) | Proposed | Use a conservative license and dependency policy |
| [0028](0028-use-file-subprocess-python-rust-transport.md) | Accepted | Use file/subprocess Python-Rust proposal transport |
| [0029](0029-version-boundary-schemas-and-cli.md) | Accepted | Version boundary schemas and CLI contracts |
| [0030](0030-define-runtime-contracts.md) | Accepted | Define runtime contracts |
| [0031](0031-validate-scene-candidate-metrics.md) | Accepted | Validate scene candidate metrics |
| [0032](0032-validate-ai-proposal-confidence.md) | Accepted | Validate AI proposal confidence |
| [0033](0033-validate-scene-graph-references.md) | Accepted | Validate scene graph references |
| [0034](0034-validate-expected-metric-gate-values.md) | Accepted | Validate expected metric gate values |
| [0035](0035-validate-ground-truth-references.md) | Accepted | Validate ground truth references |
| [0036](0036-validate-fixture-manifest-artifacts.md) | Accepted | Validate fixture manifest artifacts |
| [0037](0037-validate-artifact-reference-extensions.md) | Accepted | Validate artifact reference extensions |
| [0038](0038-reject-duplicate-fixture-ids.md) | Accepted | Reject duplicate fixture IDs |
| [0039](0039-add-ai-proposal-validation-cli.md) | Accepted | Add AI proposal validation CLI |
| [0040](0040-add-empty-python-proposal-provider.md) | Accepted | Add empty Python proposal provider |
| [0041](0041-import-ai-proposals-as-report-evidence.md) | Accepted | Import AI proposals as report evidence |

## ADR Granularity

ADRs 0031-0041 are finer-grained schema, fixture, and AI-boundary validation
records that were produced alongside implementation slices. They are kept for
traceability, but they are more granular than the "use one ADR per decision,
keep ADRs short" rule above intends.

They follow the common ADR template for status, date, decision drivers,
consequences, and alternatives. The legacy caveat is granularity only, not a
template exception.

Going forward, pure implementation-only validations should be captured in code,
tests, and the working document rather than in a dedicated ADR. Reserve ADRs for
genuine architecture, modeling, or direction decisions with real alternatives.

## Milestone Scope Map

This map keeps ambitious accepted decisions tied to delivery phases.

| Milestone | Binding ADRs |
| --- | --- |
| M0 Foundation | 0001, 0005, 0006, 0027, 0028, 0029, 0030 |
| M1 Fixtures and evaluation | 0007, 0008, 0019, 0024, 0026 |
| M2 Raster evidence and bundles | 0012, 0013, 0014, 0021, 0023 |
| M3 Baseline vectorizer | 0004, 0009, 0011, 0015, 0022 |
| M4 Topology and layers | 0010, 0016, 0025 |
| M5 Strokes/repetition/lettering | 0018, 0020 |
| M6 AI proposals | 0002, 0003, 0017, 0028 |
| M7 Robustness/product surface | 0008, 0022, 0030 |
| Cross-cutting hardening (schema/fixture/AI validation) | 0031, 0032, 0033, 0034, 0035, 0036, 0037, 0038, 0039, 0040, 0041 |
