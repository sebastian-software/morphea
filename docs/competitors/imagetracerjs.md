# Competitor Profile: ImageTracer.js

Date: 2026-06-18
URL: https://github.com/jankovicsandras/imagetracerjs

## Summary

ImageTracer.js is a public-domain JavaScript raster image tracer and vectorizer. It is a useful compact reference for browser/node color tracing, palette controls, layer separation, edge-node scanning, and line/quadratic-spline fitting.

## Core Implementation Idea

The documented process is:

```text
color quantization
  -> per-color layer separation and edge-node detection
  -> path scanning
  -> 8-direction interpolation
  -> line or quadratic spline fitting
  -> SVG path rendering
```

The process overview describes color quantization with a k-means/k-medians variant, layer arrays per color, a Marching-Squares-like edge-node process, path scanning, interpolation, recursive splitting, and line/quadratic spline fitting.

## Claims or Observed Controls

Public options include:

- straight-line error threshold (`ltres`)
- quadratic spline error threshold (`qtres`)
- path omission threshold (`pathomit`)
- right-angle enhancement
- deterministic or random color sampling
- palette size and custom palette override
- sequential or parallel layering mode
- coordinate rounding
- selective blur preprocessing
- debug visualization of edge-node layers

## Why It Matters

ImageTracer.js is useful because it makes a simple color-tracing pipeline inspectable. It also exposes several controls that map directly to Morphea architecture: palette constraints, layer mode, line-vs-curve fitting, small-path removal, coordinate rounding, and debug layers.

## Implementation Details to Extract

- How palette-controlled tracing behaves on small logos.
- How sequential vs parallel layering affects holes, overlaps, and output editability.
- How right-angle enhancement avoids over-rounding.
- How debug layer visualization can inform `LayerMaskBundle` overlays.
- Which defaults are heuristic rather than mathematically justified.

## Morphea Decision

Adapt the inspectable pipeline structure and debug controls, but do not copy its output model.

Morphea should learn from ImageTracer.js for M1/M2 color-layer evidence and for M3 contour fitting baselines. It should go beyond ImageTracer.js by preserving segment graphs, primitive candidates, stroke candidates, hidden-layer hypotheses, and renderer-verified structural gates.

## Gaps and Risks

- Traditional color tracing does not infer semantic groups or hidden full shapes.
- Quadratic/line fitting alone is not enough for primitive recovery.
- Default parameters are explicitly heuristic.
- It has no AI proposal layer or construction-ground-truth evaluation model.

## Benchmark Role

Open-source color-tracing baseline, especially for browser-style workflows and palette/layer controls.

## Sources

- Repository: https://github.com/jankovicsandras/imagetracerjs
- Process overview: https://github.com/jankovicsandras/imagetracerjs/blob/master/process_overview.md
- Options: https://github.com/jankovicsandras/imagetracerjs/blob/master/options.md
- License: https://github.com/jankovicsandras/imagetracerjs/blob/master/LICENSE
- Main landscape: ../competitors.md
