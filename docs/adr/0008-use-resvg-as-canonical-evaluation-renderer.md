# ADR 0008: Use resvg as the Canonical Evaluation Renderer

Status: Accepted
Date: 2026-06-17

## Context

Morphea needs a renderer for the render/compare loop. Candidate SVG scenes must be rasterized repeatedly during evaluation, regression testing, and eventually optimization. The renderer should be deterministic, available inside the Rust core, easy to package, and suitable for CI.

The MVP is shape-first: paths, fills, strokes, opacity, transforms, simple groups, and basic primitives matter more than advanced SVG effects. Browser compatibility is important later, but it should not make the core evaluator depend on a browser process.

## Decision Drivers

- Deterministic rendering for metrics and regression tests.
- Rust-native integration with the engine core.
- Good packaging for CLI, CI, server, and future desktop usage.
- Adequate SVG feature coverage for the shape-first MVP.
- Ability to add browser compatibility checks later without making them the core evaluator.

## Decision

Use `resvg` as Morphea's canonical SVG-to-raster renderer for evaluation and internal render/compare loops.

Use browser rendering, if needed, as a separate compatibility check for selected fixtures rather than as the primary evaluator for core metrics.

The initial export feature scope should stay within what `resvg` can render reliably for shape-first evaluation:

- paths
- fills
- strokes
- opacity
- basic transforms
- groups
- simple clipping where needed
- basic gradient rendering only when later phases require it

Gradient rendering support in `resvg` does not mean gradient reconstruction is in MVP scope; ADR 0009 keeps gradient reconstruction deferred. Advanced filters, complex masks, text rendering, and browser-specific SVG behavior are out of MVP scope unless a specific fixture requires them.

## Consequences

The Rust core can evaluate candidates without launching Chromium or depending on system graphics stacks.

Evaluation behavior becomes easier to reproduce in CI and local development.

SVG feature choices must be conservative at first. If the engine exports features that `resvg` does not support well, those features cannot be trusted in core metrics.

A small browser/editor compatibility sample should start during MVP work as an early-warning signal; a broader compatibility suite can compare selected outputs against browser rendering later.

## Alternatives Considered

- Browser/Chromium rendering as the primary evaluator.
  Reason not chosen: it is heavier, slower, less convenient for tight optimization loops, and adds browser-version variability. It remains useful as a later compatibility suite.
- `librsvg` bindings.
  Reason not chosen: mature, but it introduces C/GObject/system dependency complexity that conflicts with a portable Rust-first core.
- `skia-safe`.
  Reason not chosen: powerful but a heavier dependency than needed for the MVP's SVG render/compare loop.
- Direct `tiny-skia` or custom primitive rendering only.
  Reason not chosen: useful for internal primitive tests, but it does not provide a complete enough SVG evaluation path by itself.
