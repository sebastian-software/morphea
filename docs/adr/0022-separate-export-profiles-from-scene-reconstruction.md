# ADR 0022: Separate Export Profiles from Scene Reconstruction

Status: Accepted
Date: 2026-06-17

## Context

Competitors support different output formats and compatibility needs, including SVG, PDF, EPS, DXF, cleaned PNG, print, web, CAD, CNC, engraving, and editor workflows. Illustrator-like workflows also distinguish abutting vs overlapping regions, expanded paths, strokes, compound paths, masks, and grouped objects.

These choices should not dictate Morphea's internal understanding of the image.

## Decision Drivers

- The same reconstructed scene can have several useful exports.
- Editability, file size, compatibility, and visual fidelity can require different SVG structures.
- CAD/CNC and print workflows may need flattened or stroke-expanded outputs.
- Internal shape and layer inference should remain richer than any one export format.
- Export changes should not force reimplementation of reconstruction logic.

## Decision

Morphea should separate internal scene reconstruction from export profiles.

The internal scene graph should preserve the richest supported interpretation: primitives, strokes, groups, symbols, layers, cutouts, masks, deferred materials, and raster fallback candidates.

Export profiles should decide how to serialize that scene:

- faithful SVG
- editable SVG
- semantic SVG
- tiny SVG
- hybrid SVG/raster
- compatibility-flattened SVG
- future PDF/EPS/DXF/CAD/CNC profiles

Profiles may choose stacked, abutting, cutout/compound, stroke-preserving, outline-expanded, or primitive-preserving representations.

## Consequences

Evaluation should include render parity across export profiles where relevant.

The exporter must be treated as a policy layer over the scene graph, not as the owner of shape decisions.

Future non-SVG formats can be added without changing the core reconstruction model.

## Alternatives Considered

- Build directly to one SVG structure.
  Reason not chosen: it would conflate reconstruction with export compatibility and make later profiles expensive.
- Optimize only for editable SVG.
  Reason not chosen: faithful, tiny, CAD/CNC, and compatibility outputs can have different valid tradeoffs.
- Normalize everything to paths internally.
  Reason not chosen: it destroys primitive, stroke, symbol, and layer intent before export policy can use it.
