# Competitor Gap Analysis for Quality Differentiators

Date: 2026-06-17

This document summarizes competitor capabilities and adjacent editor features that Morphea has not yet treated as first-class planning topics. The goal is not to copy existing products. The goal is to identify where Morphea can learn, adapt, or deliberately do better.

## Summary

Several competitors expose features that are easy to dismiss as product surface but actually imply important engine decisions:

- Vectorizer.AI emphasizes whole-shape fitting, curve-type preservation, symmetry, subpixel precision, palette control, export options, pre-crop, API, CLI, SDKs, and batch workflows.
- Vector Magic emphasizes input-type handling, segmentation correction, palette limits, custom colors, background handling, pre-crop, review, and desktop/offline workflows.
- Illustrator Image Trace exposes controls for paths, corners, noise, abutting vs overlapping output, strokes, gradients, transparency, ignore color, info counts, auto grouping, and expansion into editable paths.
- Inkscape's tracing workflows show that centerline tracing is important for handwriting, line drawings, and stroke-like input.

Morphea should treat these as evidence for gaps and benchmark expectations, not as design authority.

## Core Quality Differentiators

### Centerline Strokes

Many tools represent stroked line art as filled outline shapes. Vectorizer.AI explicitly does not support centerline tracing. Inkscape exposes centerline tracing for handwritten text and line drawings.

Morphea opportunity:

- Reconstruct true SVG strokes with centerlines, width, caps, joins, and variable-width metadata where possible.
- Keep filled outline candidates as fallbacks when centerline evidence is weak.
- Make centerline recovery a strategic differentiator for icons, line drawings, technical diagrams, signatures, and CAD/CNC-adjacent workflows.

### Primitive Catalog and Live-Shape Intent

Vectorizer.AI claims whole-shape fitting for circles, ellipses, rounded rectangles, stars, rotated shapes, and multiple curve types. Illustrator's ecosystem distinguishes editable live shapes, symbols, repeats, and path expansion.

Morphea opportunity:

- Preserve constructed primitives and transformed primitive families before falling back to generic paths.
- Expand the primitive catalog deliberately: stars, rings, regular polygons, rounded polygons, arrows, pills, badges, and repeated symbols.
- Score primitives against freeform paths by render error, editability, and topology.

### Curve-Type Preservation

Several tools expose or imply more than cubic Bezier output: straight lines, circular arcs, elliptical arcs, quadratic curves, and cubic curves.

Morphea opportunity:

- Keep internal curve candidates typed where possible.
- Export profile decides whether arcs/typed curves survive or are normalized to SVG-compatible paths.
- Penalize unnecessary cubic approximation when a line, arc, circle, or ellipse is a better explanation.

### Symmetry and Repetition

Vectorizer.AI publicly emphasizes mirror and rotational symmetry. Illustrator exposes symbols and repeat workflows. Morphea already has repetition and symmetry in the plan, but it should be treated as a quality differentiator rather than only a semantic nicety.

Morphea opportunity:

- Use symmetry to stabilize noisy boundaries and fill missing occluded parts.
- Detect repeated transformed instances and preserve them as groups or symbols in semantic/editable modes.
- Include symmetry error and instance reuse in evaluation.

### High-Quality Source Gates

Competitors often advertise broad image support. Morphea should differentiate by being strict on clean high-resolution sources first.

Morphea opportunity:

- Treat poor results on clean `512x512` and `256x256` fixtures as unacceptable.
- Use low-resolution fixtures as later robustness tiers.
- Avoid letting low-quality ambiguity define the architecture.

## Segmentation and Correction

Vector Magic exposes correction actions such as split, merge, edit, and zap. Vectorizer.AI's UI also exposes merge/split/edit language. These are not just UI affordances; they imply that segmentation should be correctable as structured data.

Morphea opportunity:

- Model correction operations as graph edits on segments, groups, masks, and layer hypotheses.
- Use the same operations for automated repair, AI proposals, and future human review.
- Keep correction provenance so the engine can explain whether a segment came from deterministic analysis, AI, or a correction operation.

Candidate operations:

- split segment
- merge segments
- delete or suppress segment
- mark as background or ignored color
- assign palette color
- reclassify region strategy
- promote group to symbol/instance family
- mark gap, cutout, stroke, or raster fallback

## Material and Color Handling

### Palette Constraints

Vectorizer.AI and Vector Magic both expose palette/color controls. Illustrator exposes color limits and ignore-color behavior.

Morphea opportunity:

- Treat user-provided or inferred palette constraints as evidence, not merely export styling.
- Use palette constraints to suppress false colors caused by antialiasing, compression, or scan noise.
- Preserve palette decisions in reports and layer-mask bundles.

### Ignore-Color and Background Handling

Competitors expose transparent-background handling, ignore color, and background removal/cropping workflows.

Morphea opportunity:

- Model background/ignore-color as segmentation evidence.
- Separate transparent background, solid background, and intentionally filled background shapes.
- Support background hints without forcing destructive preprocessing.

### Gradient and Material Detection

Gradients, shadows, transparency, and texture-heavy regions remain later-phase reconstruction. They still need early detection so the shape-first engine does not explode them into many tiny paths.

Morphea opportunity:

- Detect material regions and label them as deferred.
- Allow raster fallback or simplified material candidates in export profiles.
- Evaluate deferred-material classification and path-explosion avoidance.

## Export Compatibility

Vectorizer.AI supports SVG, PDF, EPS, DXF, and cleaned PNG. Illustrator exposes abutting vs overlapping trace methods and expansion into editable paths. Compatibility with downstream editors, CAD, CNC, engraving, print, and web can require different output structures.

Morphea opportunity:

- Keep internal scene reconstruction independent from export format.
- Add export profiles that decide how to draw shapes: stacked, abutting, cutout/compound, stroke-preserving, primitive-preserving, or compatibility-flattened.
- Treat SVG as the first implementation target, but design the internal model so PDF/EPS/DXF/CAD/CNC profiles can be added later without changing reconstruction.

Initial export-profile concerns:

- SVG renderer fidelity
- editor editability
- compound path compatibility
- stroke preservation vs outline expansion
- abutting vs overlapping shapes
- DXF/CAD path constraints
- cleaned PNG as render output, not vector structure

## Productization Signals

Vectorizer.AI has a mature developer surface: API, OpenAPI, SDKs, CLI, retained jobs, test modes, and batch workflows. Vector Magic has desktop/offline and batch-oriented workflows.

Morphea opportunity:

- Keep CLI-first architecture and JSON reports early.
- Treat API/server/batch modes as later wrappers around the same deterministic core.
- Add deterministic test mode and versioned reports before product UI.
- Do not let productization surface distract from the core geometry MVP.

## Decisions (now recorded as ADRs)

The following topics were called out here as core-architecture decisions and are now recorded as ADRs:

- Preserve centerline strokes as a strategic differentiator — [ADR 0020](adr/0020-preserve-centerline-strokes-as-strategic-differentiator.md).
- Support user and palette constraints as segmentation evidence — [ADR 0021](adr/0021-support-palette-constraints-as-segmentation-evidence.md).
- Model export profiles separately from internal scene reconstruction — [ADR 0022](adr/0022-separate-export-profiles-from-scene-reconstruction.md).
- Treat segmentation correction operations as structured graph edits — [ADR 0023](adr/0023-treat-segmentation-corrections-as-graph-edits.md).

Gradient/material reconstruction does not need a new ADR yet. Existing scope keeps full reconstruction later, while this document and the eval plan require early detection and path-explosion avoidance.

## Sources

- [Vectorizer.AI](https://vectorizer.ai/)
- [Vectorizer.AI Developers](https://vectorizer.ai/api)
- [Vector Magic Tutorial](https://vectormagic.com/support/tutorials/how-to-use-vector-magic)
- [Illustrator Image Trace options](https://helpx.adobe.com/illustrator/desktop/manage-objects/traces-mockups-symbols/image-trace-panel-options.html)
- [Inkscape tracing guide](https://inkscape-manuals.readthedocs.io/en/latest/tracing-an-image.html)
