# Competitor Profile: Geometrize

Date: 2026-06-18
URL: https://www.geometrize.co.uk/

## Summary

Geometrize is an open-source desktop app and C++ toolkit for recreating images
as geometric primitives. It is adjacent to Primitive rather than to traditional
contour tracing: both approximate appearance by adding simple shapes, but
Geometrize packages the idea as a cross-platform app and toolkit with SVG/JSON
export.

## Repository

- App repository: https://github.com/Tw1ddle/geometrize
- Library repository: https://github.com/Tw1ddle/geometrize-lib

## License

The repositories contain license files. Review the exact license text before
copying or adapting source code; for now, treat Geometrize as an algorithm and
behavior reference only.

## Core Implementation Idea

Geometrize generates many random primitive shapes, repeatedly mutates them using
a hill-climbing optimization loop, discards weak candidates, and keeps the
best-fitting shapes for the final image. The public project description calls
out rectangles, triangles, ellipses, and related primitives, with exports to SVG,
PNG, JPG, GIF, and JSON.

## Why It Matters

Geometrize is useful because it shows another mature packaging of
Primitive-style approximation:

- user-facing controls for primitive type selection
- scripted algorithm control through ChaiScript
- shape-data export as JSON
- visual comparison across primitive families and shape counts
- an app/toolkit split around the same primitive-approximation idea

## Implementation Details to Extract

- Candidate generation and mutation budgets for primitive search.
- Primitive-family toggles and presets as user controls.
- Shape-data export format ideas for debugging and downstream tools.
- Gallery/comparison workflow for evaluating primitive count versus fidelity.

## Morphea Decision: adapt

Adapt the primitive-search controls, budgeting concepts, and SVG/JSON export
ideas. Reject Geometrize-style many-shape artistic approximation as the main
product objective: Morphea should reconstruct editable scene structure from
segments, topology, primitives, and renderer-verified evidence rather than
covering images with enough unrelated primitives to reduce appearance error.

## Strengths to Learn From

- Clear user controls around primitive families and output counts.
- Practical, inspectable output formats.
- Useful demonstration that simple geometric proposals can approximate many
  raster inputs when tightly optimized.

## Gaps and Risks

- It optimizes visual approximation, not recovery of the authored vector scene.
- Many primitives may be needed for good fidelity.
- It does not solve semantic grouping, hidden layers, strokes, text-like
  structure, or negative-space reconstruction.
- The license must be manually reviewed before any source reuse.

## Benchmark Role

Technical reference for primitive approximation, budget controls, and output
inspection. It is not a direct quality benchmark for faithful logo
reconstruction.

## Sources

- Website: https://www.geometrize.co.uk/
- App repository: https://github.com/Tw1ddle/geometrize
- Library repository: https://github.com/Tw1ddle/geometrize-lib
- Primitive reference: https://github.com/fogleman/primitive
- Main landscape: ../competitors.md
