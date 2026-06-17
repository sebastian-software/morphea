# ADR 0002: Use Segment-Level Classification Instead of Global Image Classification

Status: Accepted
Date: 2026-06-17

## Context

The engine targets raster sources that often look vector-like, such as logos, icons, and simple illustrations. A single image can still contain very different local regions: hard flat shapes, detailed graphics, text, shadows, raster details, strokes, and photo-like elements.

A global classifier such as "logo", "icon", "drawing", or "photo" would be too coarse. It could force the whole image through the wrong pipeline even when only some regions need a specialized strategy.

## Decision Drivers

- Logos, icons, and illustrations often mix flat shapes, strokes, type, shadows, and raster-like details.
- Classification should preserve local ambiguity instead of locking the whole image into one pipeline.
- Segment graphs are needed for grouping, cutouts, layer reasoning, and later correction operations.
- High-quality sources should not be penalized by a global fallback decision caused by one difficult region.

## Decision

Classify visual material at the segment or segment-group level instead of using a global image-level classification as a hard pipeline switch.

The engine should build a segment graph first, then classify individual segments or segment groups by material and vectorization strategy.

Potential segment classes include:

- `flat-fill-shape`
- `antialiased-flat-shape`
- `stroke-like`
- `gradient-or-shadow`
- `texture-detail`
- `text-like`
- `repeated-pattern`
- `photo-like-local`

## Consequences

The engine can handle mixed images more gracefully. A logo can contain editable hard shapes, text, shadows, and local raster fallback areas in the same output.

The segmentation and grouping layers become core architecture, not preprocessing details.

This increases implementation complexity because the pipeline must preserve ambiguity and support multiple local strategies.

## Alternatives Considered

- Global vector-likeness classifier: rejected because it is too coarse for mixed logos and illustrations.
- Pure color-connected-component tracing: rejected because it does not capture semantic grouping, local material differences, or occluded underlying shapes.
