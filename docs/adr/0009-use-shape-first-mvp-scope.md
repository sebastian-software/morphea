# ADR 0009: Use a Shape-First MVP Scope

Status: Accepted
Date: 2026-06-17

## Context

Morphea's long-term scope includes gradients, shadows, filters, text, raster islands, photos, and complex illustrations. However, the first valuable engine milestone should prove the core reconstruction loop on vector-like shape artwork: icons, logos, badges, and flat illustrations.

Gradients and shadows are important, but they are not the first-order problem. If they enter the MVP too early, they will increase segmentation, rendering, evaluation, and export complexity before the engine can reliably recover basic shapes and layers.

## Decision Drivers

- Build a reliable deterministic core before broad material support.
- Prioritize shape fidelity and editability for icons and logos.
- Keep the initial evaluator and synthetic corpus small enough to implement.
- Avoid path explosion caused by treating gradients and shadows as many flat regions.
- Keep gradients/shadows visible as future scope rather than forgetting them.

## Decision

Make the MVP shape-first.

MVP includes:

- flat filled shapes
- antialiased hard edges
- paths and compound paths
- circles, ellipses, rectangles, rounded rectangles, polygons, stars, rings, and arcs where practical
- strokes and centerline reconstruction after the first flat-fill baseline
- simple layer ordering and occlusion reconstruction
- repeated components, groups, and symbols after the basic candidate system exists
- render/compare metrics and synthetic shape fixtures

MVP excludes or defers:

- gradient reconstruction
- shadow/filter reconstruction
- advanced blend modes
- photo-like vectorization
- complex raster islands beyond explicit fallback labels
- full OCR/font reconstruction

The engine should still classify gradient-like and shadow-like regions as deferred material types so they are not incorrectly exploded into hundreds of shape paths. In shape-first profiles, those regions may be approximated, ignored in specific tests, or marked as unsupported depending on the fixture.

## Consequences

Implementation can focus on segment graphs, contours, primitive fitting, topology, strokes, layer inference, and renderer-verified scoring.

Synthetic fixtures should emphasize shape, topology, occlusion, strokes, repetition, and antialiasing first. Gradient/shadow fixtures stay as later-phase or negative-control fixtures.

Documentation and evaluation should describe gradients and shadows as future phases, not MVP requirements.

## Alternatives Considered

- Full material MVP including gradients and shadows.
  Reason not chosen: it expands the problem before shape reconstruction is proven and risks turning the MVP into a color-posterization project.
- Ignore gradients and shadows entirely.
  Reason not chosen: real logos and illustrations contain them; the engine should at least detect and defer them to avoid bad path explosions.
- Photo-first or broad-image MVP.
  Reason not chosen: it conflicts with the primary goal of high-quality editable vector-like reconstruction.
- Pure path-tracing MVP with no primitive or layer focus.
  Reason not chosen: it would be easier to implement, but it would not validate Morphea's main differentiation: editable shape and layer reconstruction.
