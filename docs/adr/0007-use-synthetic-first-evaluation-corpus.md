# ADR 0007: Use a Synthetic-First Evaluation Corpus

Status: Accepted
Date: 2026-06-17

## Context

Morphea needs objective evaluation before implementation choices can be trusted. Real-world icons, logos, scans, and product examples are useful, but they usually lack ground-truth SVG construction data: intended primitives, layer order, strokes, groups, hidden shapes, and antialias coverage.

Commercial competitor outputs are also legally and methodologically risky as training or benchmark material. They can be useful for private product comparison when allowed, but they should not be the foundation of the evaluation corpus.

The engine needs tests that can answer not only "does the output look similar?" but also "did it recover the intended editable structure?"

## Decision Drivers

- Evaluate editable structure with known construction ground truth.
- Avoid relying on competitor outputs as training or benchmark foundations.
- Generate enough controlled variation to drive implementation from measured failures.
- Keep real-world samples as complementary qualitative regression evidence.

## Decision

Use a synthetic-first evaluation corpus as the primary benchmark and training source.

Generate source SVG scenes from controlled procedural templates, render them to raster under many degradation settings, and preserve full ground truth for evaluation.

Synthetic fixtures should preserve at least:

- original SVG scene graph
- primitive types and parameters
- fill, stroke, gradient, opacity, and blur attributes
- layer order
- group membership
- repeated symbols and transforms
- visible masks
- amodal full-shape masks
- stroke centerlines and widths
- occlusion relationships
- rasterization settings and degradation parameters

Real-world samples should still be collected, but they should be labeled as qualitative, regression, or legal-reviewed benchmark material unless ground truth is available.

## Consequences

Morphea can evaluate shape fidelity, editability, structure recovery, and layer inference with known answers.

The first benchmark can be built before the full engine exists. This lets implementation work be driven by measurable failures instead of visual anecdotes.

Synthetic data will not cover all real-world messiness. The corpus must intentionally include degradations such as low resolution, antialiasing, alpha compositing, JPEG/WebP artifacts, blur, noise, scan thresholding, and imperfect palette reduction.

The project must avoid overfitting to generator templates. The corpus should include several scene families and randomization ranges, and it should be complemented by real-world regression sets.

## Alternatives Considered

- Real-world-only evaluation: rejected because it lacks reliable construction ground truth and makes editability hard to measure.
- Competitor-output evaluation as the main corpus: rejected because of legal constraints and because black-box outputs do not reveal intended structure.
- Manual golden SVG fixtures only: useful but insufficient; procedural generation is needed for scale, coverage, and controlled variation.
