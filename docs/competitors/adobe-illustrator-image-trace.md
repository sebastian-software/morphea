# Competitor Profile: Adobe Illustrator Image Trace

Date: 2026-06-17
URL: https://helpx.adobe.com/illustrator/desktop/manage-objects/traces-mockups-symbols/image-trace-panel-options.html

## Summary

Adobe Illustrator Image Trace is the dominant professional baseline because it is built into Illustrator, not because it is necessarily the best automated vectorizer. Designers already use it, understand its presets, and accept its expand/edit workflow.

Adobe now also has an adjacent generative vector feature, Concept to Vector, which should be tracked separately from classic Image Trace.

## Core Implementation Idea

Preset-driven raster-to-vector tracing inside a professional vector editor.

The key workflow is:

```text
place/select raster image
  -> choose preset or custom Image Trace settings
  -> preview and adjust trace settings
  -> inspect path/anchor/color counts
  -> expand into grouped editable vector paths
```

The trace remains adjustable until expansion. After `Expand`, it becomes regular editable vector artwork and cannot be reconfigured as the original trace object.

## Product Controls Worth Benchmarking

Official Image Trace controls include:

- presets such as auto-color, high color, low color, grayscale, black-and-white, and outline
- modes: color, grayscale, black and white
- automatic, limited, and full-tone palette behavior
- threshold for black-and-white tracing
- path tightness
- corner likelihood
- noise ignore area
- fills and strokes options
- abutting versus overlapping paths
- ignore color
- transparency handling
- gradient detection
- shape detection
- preview/source comparison
- path, anchor, and color counts

These controls are directly relevant to Morphea's output diagnostics and advanced mode.

## Product and Workflow Constraints

- Trace quality and speed depend heavily on image resolution.
- Adobe recommends different noise values for high-resolution and low-resolution images.
- Output can become many grouped paths and anchors after expansion.
- Classic Image Trace is a trace configuration workflow, not an explicit semantic layer reconstruction system.

## Adjacent Generative Feature: Concept to Vector

Adobe Illustrator also documents `Concept to Vector`, a generative flow that creates vector artwork from prompts and reference images. This is not the same as Image Trace, but it is strategically relevant because Adobe is pairing deterministic/pro tracing with generative vector creation.

Morphea should track this as a separate threat: users may not only vectorize existing rasters; they may regenerate vector-like alternatives.

## Strengths to Learn From

- Strong professional editor integration.
- Presets make complex tracing approachable.
- Preview and source comparison are first-class.
- Path, anchor, and color counts make complexity visible.
- Trace settings remain adjustable before expansion.
- Expanded output can be edited in the same tool.

## Gaps and Opportunities for Morphea

- Output editability can still be poor when the trace expands into many paths/anchors.
- There is no obvious semantic layer or occluded-shape reconstruction model.
- It is desktop-suite bound rather than API-first.
- Its user controls are strong, but the internal structure is not inspectable at the segment-graph level.

## Morphea Takeaways

- Add complexity diagnostics from the start: path count, anchor/node count, color count, primitive ratio, file size.
- Keep preview/source comparison first-class.
- Preserve a live editable analysis state before final SVG export.
- Offer presets, but make the underlying segment/layer decisions inspectable.
- Track generative vector workflows separately from raster reconstruction.

## Benchmark Role

High-priority professional baseline.

Compare as both a quality baseline and a UX baseline for advanced controls.

## Sources

- Trace images into vector artwork: https://helpx.adobe.com/illustrator/desktop/manage-objects/traces-mockups-symbols/trace-images-to-convert-raster-into-vector-artwork.html
- Image Trace panel options: https://helpx.adobe.com/illustrator/desktop/manage-objects/traces-mockups-symbols/image-trace-panel-options.html
- Edit tracing results: https://helpx.adobe.com/illustrator/desktop/manage-objects/traces-mockups-symbols/edit-image-trace-results.html
- Concept to Vector: https://helpx.adobe.com/illustrator/desktop/use-generative-ai/generate-vector-artwork-from-images.html
- Main landscape: ../competitors.md
