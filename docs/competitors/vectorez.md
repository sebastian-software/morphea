# Competitor Profile: VectorEZ

Date: 2026-06-17
URL: https://vectorez.com/

## Summary

VectorEZ is a low-cost proprietary desktop raster-to-vector application from Asteride Software. It is no longer only a comparison-table entry: the official product site, help pages, FAQ, pricing, news, and company pages were found in this research pass.

VectorEZ is not a full-color semantic vectorizer. It is a focused single-channel / one-color tracing tool for logos, silhouettes, and similar raster sources.

## Core Implementation Idea

Public FAQ and help material describe a compact classic pipeline:

```text
image load
  -> select segmentation color/channel
  -> tolerance adjustment
  -> edge detection
  -> closed contour detection
  -> contour discretization
  -> Bezier curve fitting
  -> SVG preview/export
```

The tool emphasizes real-time preview, contour/node metrics, and precise control over tolerance and precision.

## Product Claims

Official claims include:

- desktop app for macOS and Windows
- converts logos, silhouettes, and raster images to SVG
- supported inputs: BMP, JPEG, PNG, TGA, TIFF
- output: SVG 1.1
- free demo without save
- paid version at 18 EUR / about $21, one-time purchase
- 1.x updates included
- no subscription
- selectable segmentation color/channel
- tolerance and precision controls
- real-time preview
- Bezier node inspection
- contour and node metrics
- filled and outlined path options
- silhouette-only output
- color selection window
- invert selection
- accurate stroke-thickness preview matching final SVG

As of this research pass, the official site shows VectorEZ 1.0.12 news dated June 3, 2026.

## Company and Creator Context

Asteride Software presents itself as a small French software company. Its public about page says VectorEZ is its first product.

Public company/legal details found:

- operator: ASTERIDE SOFTWARE SAS
- address in public terms: 8 rue Sainte-Lucie, 75015 Paris
- French public company API lists SIREN `942036674`
- creation date: 2025-03-13
- active status
- activity code: `62.01Z`
- president listed by the French public company API: Pierre Robert Claude Dejoue

Confidence: High for public company registry and official site claims.

## Implementation Details to Extract

VectorEZ is useful because it is more technically transparent than many commercial products.

Interesting disclosed techniques and product choices:

- edge detection as the first algorithmic step
- closed contour identification
- contour discretization before curve fitting
- Bezier fitting as final vectorization step
- precision slider that recomputes later vectorization stages without recomputing the whole pipeline
- low-resolution input handling via 2x upscaling
- default upscaling for images under 1k pixels
- live preview of final SVG-like stroke thickness
- explicit metrics for contours and nodes
- single-color/channel workflow for predictable results

## Strengths to Learn From

- Excellent low-complexity baseline for single-channel tracing.
- Clear interactive controls: tolerance, precision, channel/color selection.
- Useful metrics-first UX: contours and Bezier nodes are visible to users.
- Fast feedback loop through partial recomputation.
- Practical handling of pixelated low-resolution inputs.
- Simple licensing and price model.

## Gaps and Risks

- Not a full-color vectorizer.
- No semantic grouping, layer inference, or AI-assisted segmentation was found.
- No centerline/stroke reconstruction beyond path/stroke display controls was confirmed.
- Public terms reference an EULA, but a full public EULA was not found without account/download flow.
- It is a young product; quality, stability, and market adoption need validation.

## Morphea Takeaways

VectorEZ is a strong baseline for Morphea's deterministic mask-to-path subsystem, especially for logos and silhouettes.

Directly useful ideas:

- expose tolerance and precision as understandable controls
- show contour and node counts during preview
- support single-channel tracing as a focused mode
- use upscaling selectively for low-resolution raster logos
- keep preview fidelity aligned with final SVG export
- split expensive early segmentation from cheaper late curve-fitting updates

## Benchmark Role

Low-cost desktop baseline for single-channel tracing.

VectorEZ should be included in manual product comparisons if the app can be obtained. It is less strategically important than Vectorizer.AI or VTracer, but more transparent than many closed-source competitors.

## Sources

- Product site: https://vectorez.com/
- Help: https://vectorez.com/vectorizer/help
- FAQ: https://vectorez.com/vectorizer/faq
- Pricing: https://vectorez.com/vectorizer/pricing
- News index: https://vectorez.com/news
- Pixelated image tracing release note: https://vectorez.com/news/entry/2026010400
- VectorEZ 1.0.4 release note: https://vectorez.com/news/entry/2025101600
- VectorEZ 1.0.12 release note: https://vectorez.com/news/entry/2026060300
- Asteride about: https://vectorez.com/about
- Terms: https://vectorez.com/terms/en
- French public company API search: https://recherche-entreprises.api.gouv.fr/search?q=ASTERIDE%20SOFTWARE
- Main competitor landscape: ../competitors.md
