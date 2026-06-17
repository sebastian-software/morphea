# ADR 0003: Use AI as an Assistance Layer, Not as the Final SVG Authority

Status: Accepted
Date: 2026-06-17

## Context

AI can help interpret raster images by proposing segments, grouping related regions, recognizing repeated structures, identifying text-like or shadow-like areas, and suggesting likely underlying shapes.

However, AI-generated SVG code is often geometrically unreliable. It can be plausible but visually or topologically wrong, especially when exact shape fidelity matters.

## Decision Drivers

- AI is valuable for segmentation, grouping, occlusion, and semantic priors.
- Final SVG output must be inspectable, reproducible, and measurable.
- The deterministic core must remain useful when AI is unavailable or harmful.
- Learned proposals need provenance and rejection paths so plausible but wrong hypotheses do not dominate.

## Decision

Use AI to generate hypotheses and semantic priors, but do not treat AI output as the final SVG authority.

Useful AI roles include:

- segment and mask proposal
- semantic grouping
- vectorization strategy selection
- primitive and occlusion priors
- error-guided repair suggestions

Final decisions should be verified by deterministic geometry, SVG rendering, and measurable comparison against the source image.

## Consequences

The architecture keeps AI useful without making the output opaque or untestable.

The engine must represent AI output as hypotheses with confidence, provenance, and validation metrics.

The implementation should be able to run without AI for baseline cases, even if quality improves when AI is available.

## Alternatives Considered

- Direct AI-to-SVG generation: rejected because it is too difficult to guarantee shape fidelity, topology, and editability.
- No AI usage: rejected because segmentation, grouping, and occlusion hypotheses are valuable places for learned priors.
