# Competitor Research Index

Date: 2026-06-17

This directory contains competitor and baseline dossiers for the pixel-to-vector engine. For a deeper technical analysis of AI models and procedures that can support segmentation, grounding, grouping, and layer inference, see [AI models and methods](../ai-models-and-methods.md). For contour tracing, Potrace, VTracer, and preprocessing procedures, see [Tracing algorithms and preprocessing](../tracing-algorithms-and-preprocessing.md). For a quality-focused gap map across competitor capabilities, see [Competitor gap analysis](../competitor-gap-analysis.md). For a broader independent method map, see [Research branches](../research-branches.md). For public founder, academic, and research lineage behind competitors, see [People and research lineage](../people-and-research-lineage.md).

The main sorting principle is implementation idea, not company size. The goal is to understand which techniques are worth learning from, benchmarking, adapting, or deliberately avoiding. Competitor behavior is evidence, not a design authority.

## Research Template

Each dossier should converge toward this structure:

- Summary
- Core implementation idea
- Why it matters
- Claims or observed behavior
- Implementation details to extract
- Strengths to learn from
- Gaps and risks
- Benchmark role
- Source inventory
- Open questions

For open-source projects, add:

- Repository
- License
- Code entry points
- Algorithm notes
- Test cases or example assets
- Reusable implementation ideas

For closed-source products, add:

- Public claims
- Product workflow notes
- Export behavior
- Terms and usage constraints
- Benchmark observations from real outputs

## Groups by Core Implementation Idea

### 1. AI + Computational Geometry Hybrid

These are the closest conceptual matches to the intended product direction: learned priors plus deterministic geometry and vector cleanup.

| Dossier | Status | Notes |
| --- | --- | --- |
| [Vectorizer.AI](vectorizer-ai.md) | Primary benchmark | Public claims mention AI, proprietary vector graph, whole-shape fitting, symmetry modeling, sub-pixel precision, alpha support, and configurable exports. |

### 2. Traditional Full-Color Auto-Tracing

These tools generally turn color regions into vector paths, often with palette controls, smoothing, and object cleanup. They are important baselines but may not reconstruct semantic layers.

| Dossier | Status | Notes |
| --- | --- | --- |
| [Vector Magic](vector-magic.md) | High-priority commercial baseline | Mature full-color auto-tracer for logos, artwork, print, cut, and embroidery workflows. |
| [Adobe Illustrator Image Trace](adobe-illustrator-image-trace.md) | High-priority professional baseline | Editor-integrated tracing with presets and manual adjustment options. |
| [CorelDRAW PowerTRACE](coreldraw-powertrace.md) | Professional production baseline | Relevant for print, signmaking, cutting, and engraving workflows. |
| [VectorEZ](vectorez.md) | Validated narrow commercial baseline | Low-cost desktop single-color/channel tracing product with tolerance, precision, contour/node metrics, and SVG export. |
| [AutoTrace](autotrace.md) | Legacy/open baseline | Useful as a historical algorithm baseline. |

### 3. Binary Contour Tracing and Layered Decomposition

These projects are especially useful for understanding path extraction, contour simplification, and how color tracing is built from simpler binary passes.

| Dossier | Status | Notes |
| --- | --- | --- |
| [Potrace](potrace.md) | Foundational open-source baseline | Excellent for black-and-white bitmap tracing; color support requires decomposition outside the core model. |
| [Inkscape Trace Bitmap](inkscape-trace-bitmap.md) | Open editor workflow | Integrates Potrace-like tracing modes and exposes practical UX tradeoffs. |
| [SVGcode](svgcode.md) | Browser/PWA baseline | Lightweight web workflow built around Potrace-style vectorization. |

### 4. Color Clustering, Stacking, and Open-Source Color Vectorization

These are the most immediately useful open-source implementation references for a practical MVP.

| Dossier | Status | Notes |
| --- | --- | --- |
| [VTracer](vtracer.md) | High-priority open-source baseline | Rust implementation with color clustering, stacked/cutout hierarchy, curve fitting modes, CLI, web app, and Python bindings. |
| [ImageTracer.js](imagetracerjs.md) | Open-source/public-domain baseline | JavaScript color tracing with quantization, layer separation, edge-node scanning, line/quadratic fitting, palette controls, and debug layers. |
| [Primitive](primitive.md) | Open-source optimization reference | Go project that approximates images by iteratively adding renderer-scored primitives; useful for search/scoring ideas, not reconstruction authority. |
| [Geometrize](geometrize.md) | Open-source optimization reference | Desktop app and C++ toolkit for recreating images as primitive shapes; useful for primitive-search controls and SVG/JSON output ideas, not reconstruction authority. |

### 5. Design-Platform Conversion and Generation

These products compete for users through workflow integration rather than specialist vectorization depth.

| Dossier | Status | Notes |
| --- | --- | --- |
| [Adobe Express SVG Converter](adobe-express-svg-converter.md) | Consumer/prosumer baseline | Fast upload-to-SVG workflow backed by Adobe ecosystem. |
| [Canva SVG Converter](canva-svg-converter.md) | Consumer/prosumer baseline | Convenient image-to-SVG conversion inside a broader design platform. |
| [Kittl](kittl.md) | Needs direct validation | AI design platform with reported vectorization features. |
| [Recraft](recraft.md) | Needs direct validation | AI-native design platform/API with raster and vector generation/conversion claims. |

### 6. Segmentation-First Research

These are especially relevant to the project direction because they use segmentation to guide vector reconstruction.

| Dossier | Status | Notes |
| --- | --- | --- |
| [SAMVG](samvg.md) | Research priority | Uses Segment Anything in a multi-stage image vectorization model. |
| [AmodalSVG](amodalsvg.md) | Research priority | Reconstructs semantically complete layers, including occluded geometry. |

### 7. Vision-Language or Code-Generation SVG Models

These approaches are useful for semantic priors, primitive selection, and evaluation ideas, but direct SVG generation still needs renderer verification.

| Dossier | Status | Notes |
| --- | --- | --- |
| [StarVector](starvector.md) | Research priority | Image/text-to-SVG model using semantic understanding and SVG code generation. |
| [VFIG](vfig.md) | Research watchlist | Figure-to-SVG conversion focused on structural integrity. |

### 8. Differentiable Rendering and Optimization

These are relevant to renderer-in-the-loop optimization and candidate refinement.

| Dossier | Status | Notes |
| --- | --- | --- |
| [DiffVG](diffvg.md) | Technical reference | Differentiable vector graphics rasterization family of methods. |
| [LIVE Layer-wise Image Vectorization](live-layerwise-image-vectorization.md) | Research reference | Layer-wise closed-Bezier path generation and optimization for compact SVG. |
| [VectorFusion](vectorfusion.md) | Research reference | Uses differentiable rendering and diffusion priors for SVG generation. |

## Reference Ideas to Evaluate

Initial candidates to test, adapt, or reject:

1. From Vectorizer.AI: vector graph, whole-shape fitting, symmetry modeling, sub-pixel antialias handling, adaptive simplification.
2. From VTracer: color clustering, stacked hierarchy, compact color vector output, Rust/WASM architecture, CLI-first library design.
3. From ImageTracer.js: palette controls, color-layer separation, right-angle enhancement, and debug layer visualization.
4. From Primitive: constrained primitive search, partial-difference scoring, and optimal color computation.
5. From Geometrize: primitive-family controls, shape-count budgets, and inspectable SVG/JSON approximation output.
6. From Potrace: mature contour tracing and curve optimization for binary masks.
7. From Inkscape: explicit tracing modes and user-facing controls for common cases.
8. From SAMVG: segmentation-first vectorization instead of global image classification.
9. From AmodalSVG: reconstruct complete occluded shapes as separate editable layers.
10. From StarVector/VFIG: semantic primitive priors and structural evaluation metrics.
11. From DiffVG/LIVE-like methods: render-error-driven optimization and compact layer-wise vector candidates.

Current quality-differentiator gaps are tracked in [Competitor gap analysis](../competitor-gap-analysis.md). The main open themes are centerline strokes, palette/ignore-color constraints, graph-edit correction operations, export profiles, and deferred material detection.

## Immediate Research Queue

1. Clone and inspect VTracer and ImageTracer.js source code beyond the public docs.
2. Prototype Potrace/ImageTracer-style binary and color-layer mask decomposition and compare against baseline outputs.
3. Build a benchmark corpus and run Vectorizer.AI, VTracer, Inkscape, Illustrator, Vector Magic, ImageTracer.js, and VectorEZ if obtainable.
4. Extract evaluation metrics from StarVector/VFIG/AmodalSVG/LIVE papers.
5. Turn strong technical decisions into ADRs when they become project direction.
