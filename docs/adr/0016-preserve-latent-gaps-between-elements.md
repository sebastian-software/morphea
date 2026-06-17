# ADR 0016: Preserve Latent Gaps Between Elements

Status: Accepted
Date: 2026-06-17

## Context

Some SVG elements are separated by a small geometric gap even when the raster image does not show a clear empty pixel row or column. At low resolution, antialiasing, pixel coverage, compression, scaling, and background blending can make separate shapes appear to touch on the pixel grid.

The opposite also happens: raster artifacts can suggest tiny gaps that were not present in the original vector artwork.

For editable reconstruction, Morphea needs to reason about latent gaps: separations between elements that may exist in vector space even when they are not directly visible as empty pixels.

## Decision Drivers

- Shape reconstruction should recover likely SVG structure, not only visible raster connectivity.
- Low-resolution antialiasing can hide true gaps between adjacent elements.
- Connected-component segmentation can incorrectly merge distinct shapes.
- Latent gaps affect layering, cutouts, strokes, counters, and editability.
- Human review needs to see when a separation is inferred rather than directly observed.

## Decision

Morphea should model latent gaps between elements as explicit hypotheses.

Segmentation and layer reasoning should allow:

- a connected pixel region to split into multiple vector elements
- adjacent elements to have a subpixel or antialias-hidden gap
- a visible contact to be classified as touch, overlap, cutout, or unresolved ambiguity
- a narrow same-color bridge to be treated as either real geometry or raster/antialias artifact
- gap hypotheses to be stored in `LayerMaskBundle` overlays for review

Gap inference should use multiple signals:

- effective resolution and antialias band width
- local edge direction and coverage gradients
- symmetry, repetition, and alignment
- primitive fits on both sides of the possible gap
- color and alpha consistency
- render-error comparison between merged and separated candidates
- editability cost

The default should not be "connected pixels mean one shape." Connectivity is evidence, not final structure.

## Consequences

Connected-component extraction becomes an initial proposal step, not a final segmentation authority.

The engine needs split hypotheses for regions with weak bridges, near-tangent contacts, subpixel separations, and antialias-hidden gaps.

Evaluation should include fixtures where the source SVG has gaps smaller than one output pixel, plus fixtures where apparent gaps are only raster artifacts.

Layer-mask bundles must represent inferred separations and uncertainty, so reviewers can distinguish observed empty pixels from inferred vector-space gaps.

## Alternatives Considered

- Treat pixel connectivity as shape connectivity.
  Reason not chosen: it merges separate vector elements when low-resolution rasterization hides the gap.
- Always split narrow bridges and contacts.
  Reason not chosen: some bridges are real geometry, and false splits can damage icons, text, and logos.
- Rely only on AI segmentation for hidden gaps.
  Reason not chosen: AI can suggest splits, but geometry, coverage, rendering, and editability checks are needed to decide.
- Defer latent gaps until after SVG export.
  Reason not chosen: once merged into one path, later separation is harder and often loses topology and layering information.
