# ADR 0019: Prioritize High-Quality Raster Inputs First

Status: Accepted
Date: 2026-06-17

## Context

Low-resolution and heavily antialiased images are important, but they are also ambiguous. At small sizes, gaps, serifs, corners, strokes, and tiny notches can disappear or turn into weak antialias evidence. Users generally tolerate more uncertainty and approximation when the source image is poor.

The opposite is not acceptable: when the source image is clean and high-resolution, bad vectorization results are much harder to justify. High-quality sources should expose whether Morphea can reconstruct shape intent, primitives, layers, groups, strokes, and clean geometry before spending most effort on low-resolution ambiguity.

## Decision Drivers

- High-quality inputs provide clearer evidence for intended geometry.
- Early development should reduce avoidable antialias and sampling ambiguity.
- A strong engine should perform well on good sources before optimizing for poor inputs.
- Users have lower tolerance for bad results on clean logos, icons, and artwork.
- Low-resolution support is still important, but it should be treated as a robustness phase after the core reconstruction works.

## Decision

Morphea should prioritize high-quality raster inputs in the first implementation and evaluation phases.

Initial synthetic and golden fixtures should focus on clean renders at:

- `512x512` for the primary quality gate
- `256x256` for the normal MVP benchmark
- `128x128` as a secondary robustness tier

Lower resolutions such as `64x64` and `32x32` should be included later as ambiguity and degradation tests, not as the first pass/fail standard.

The early quality bar is:

```text
If the input source is clean and high-resolution, poor reconstruction is unacceptable.
```

Low-quality images should produce reasonable approximations, uncertainty, reviewable masks, or fallback behavior, but they should not define the initial architecture.

## Consequences

Evaluation should report tiers separately: high-quality, normal MVP, low-resolution, and degraded.

Synthetic fixture generation should always preserve high-resolution clean variants before producing low-resolution or degraded variants.

Algorithm work should first optimize primitive fitting, layering, grouping, and SVG structure on high-quality images. Antialias uncertainty, low-resolution detail recovery, and compression robustness can be improved once the core geometry is reliable.

This reduces early false negatives caused by ambiguous pixels and makes it easier to debug real reconstruction mistakes.

## Alternatives Considered

- Start with `64x64` or `100x100` fixtures.
  Reason not chosen: these sizes are useful later, but they make early failures harder to interpret because antialiasing and sampling ambiguity dominate.
- Optimize first for bad inputs.
  Reason not chosen: this risks designing around uncertainty instead of proving that the engine can handle clear evidence correctly.
- Use only high-resolution fixtures permanently.
  Reason not chosen: real users also provide poor sources; low-resolution and degraded inputs remain important robustness tiers.
- Mix all resolutions equally from the start.
  Reason not chosen: it hides whether failures come from core reconstruction errors or from poor raster evidence.
