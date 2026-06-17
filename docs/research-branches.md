# Research Branches for Segmentation, Shape Understanding, and Vector Reconstruction

Date: 2026-06-17

This document maps research directions that are useful for Morphea independently of specific products. The focus is on methods that can help reconstruct editable SVG scene structure from raster sources: segments, groups, primitives, strokes, repeated patterns, layers, occlusions, and renderer-verifiable candidates.

## Executive Summary

Morphea should treat pixel-to-vector as a structured reconstruction problem, not as a single segmentation model and not as direct SVG generation.

The most promising research branches are:

1. Region-based vectorization and graph merging for explainable color segmentation.
2. Promptable and open-vocabulary segmentation for mask proposals, not final truth.
3. Dense self-supervised features for grouping regions that belong together despite raster noise.
4. Boundary, edge, and matting models for high-quality contours and alpha transitions.
5. Primitive and line detection for strokes, technical geometry, icons, and logos.
6. Amodal segmentation and layer peeling for recovering complete occluded shapes.
7. Differentiable rendering and vector optimization for renderer-in-the-loop refinement.
8. SVG-specific VLMs and program induction for primitive, hierarchy, and structural priors.
9. Shape analysis, symmetry, grammar, and graph methods for editability and pattern recognition.
10. Synthetic SVG training corpora for supervised Morphea-specific segment/layer/primitive labels.

The practical architecture remains: deterministic segmentation establishes a stable baseline; AI proposes masks, groups, and priors; geometry generates vector candidates; the renderer verifies fidelity; editability metrics decide between visually similar candidates.

## 1. Region-Based Vectorization and Graph Merging

Core idea:

```text
color quantization / initial partition
  -> connected regions
  -> region adjacency graph
  -> merge/split decisions
  -> boundary smoothing
  -> Bezier fitting
  -> layered SVG output
```

This branch is directly relevant because it frames vectorization as segmentation plus boundary reconstruction. Recent work formalizes image vectorization through region merging and graph operations, while layer/depth work models shape ordering and hidden-region completion.

Relevant work:

- A Formalization of Image Vectorization by Region Merging.
- Image Vectorization with Depth: convexified shape layers with depth ordering.
- Traditional graph-cut, normalized-cut, superpixel, and region adjacency graph literature.
- ImageTracer.js as a compact public-domain example of color quantization, color-layer separation, edge-node paths, and line/quadratic fitting.

Why it matters for Morphea:

- It gives a deterministic, inspectable backbone.
- It aligns with the user's segment-level classification point: classify segments and segment groups, not whole images.
- It supports explicit costs: color variance, boundary cost, merge gain, topology change, node count, and render error.
- It naturally produces an intermediate graph that can later absorb AI mask proposals.

Risks:

- Pure region merging can overfit raster artifacts.
- Color quantization can break gradients, shadows, and antialiasing into many poor regions.
- It does not by itself infer semantic full shapes behind occlusion.

Morphea use:

- Build this as the stable baseline.
- Store every merge/split decision with provenance.
- Let AI proposals become graph constraints or candidate merges, not replacements for the graph.

## 2. Promptable and Open-Vocabulary Segmentation

Core idea:

```text
points / boxes / masks / text / examples
  -> mask proposals
  -> proposal bank
  -> graph fusion
  -> verified segment groups
```

Relevant work:

- SAM 2 for promptable image and video segmentation.
- SAM 3 for concept-prompt segmentation over matching instances.
- HQ-SAM for higher-quality masks on intricate structures.
- Grounding DINO for open-set detection from category names or referring expressions.
- Florence-2 and SEEM for broader promptable vision tasks and segmentation interfaces.

Why it matters for Morphea:

- Logos and icons often contain repeated instances: all stars, leaves, letters, dots, border pieces, or ornamental motifs.
- Concept prompts and example prompts can help find repeated structures even when color alone fails.
- User interaction can become natural: select all petals, split the shadow, treat this as text, remove this background.

Risks:

- Foundation masks often follow semantic object boundaries, not vector construction boundaries.
- Abstract logos may not have stable natural-language categories.
- Segment Anything-style masks may merge adjacent design layers that should stay editable.

Morphea use:

- Run promptable segmentation only into a proposal bank.
- Score masks against color homogeneity, edge evidence, topology, primitive fit, and render error.
- Allow multiple granularities to coexist until vector fitting decides.

## 3. Dense Self-Supervised Visual Features

Core idea:

```text
image patches / segments
  -> dense embeddings
  -> similarity graph
  -> group and repetition hypotheses
```

Relevant work:

- DINOv2 for strong all-purpose visual features at image and pixel levels.
- DINOv3 for dense features and mitigation of dense-map degradation during long training.
- CLIP/SigLIP-like image-text embeddings for coarse semantic labels where useful.

Why it matters for Morphea:

- Many vector-like sources are flat but degraded by antialiasing, scaling, JPEG, shadows, or compression.
- Dense features can group visually related segments when raw color is insufficient.
- They can support repetition detection across slightly transformed instances.

Risks:

- Natural-image pretraining can be a poor fit for synthetic vector artwork.
- Dense features may group semantically similar parts that should remain independent editable objects.
- Feature-map resolution may be too coarse for small icons.

Morphea use:

- Add dense embeddings as attributes on segments and segment pairs.
- Train lightweight Morphea-specific heads on top of frozen features using synthetic SVG/raster pairs.
- Keep final grouping renderer-verified.

## 4. Boundary, Edge, and Matting Models

Core idea:

```text
raster boundaries / alpha transitions
  -> edge probability
  -> matte / subpixel boundary estimate
  -> contour confidence
  -> vector-fit constraints
```

Relevant work:

- HQ-SAM for detailed mask refinement.
- Deep edge detectors such as HED, DexiNed, PiDiNet, and newer compact variants.
- Deep image matting and automatic/interactive matting surveys.
- Robust video matting as a useful reference for alpha and temporal consistency, even if Morphea starts with still images.

Why it matters for Morphea:

- Icons and logos are extremely sensitive to corners, small holes, serifs, thin strokes, and antialiased boundaries.
- Alpha-rich PNGs need more than binary masks.
- Subpixel edge placement is a major quality differentiator.

Risks:

- Edge models can preserve noise and JPEG artifacts as false geometry.
- Matting can generate soft transparency where a clean vector edge is better.
- Boundary quality alone does not guarantee editable shapes.

Morphea use:

- Treat edge/matte outputs as measurements, not output geometry.
- Use them to constrain Bezier fitting, corner detection, and antialias modeling.
- Penalize vector candidates that explain texture as unnecessary geometry.

## 5. Primitive and Line Detection

Core idea:

```text
edge points / skeletons / components
  -> lines, arcs, circles, ellipses, rectangles, strokes
  -> primitive candidates
  -> boolean/layer composition
```

Relevant work:

- Hough transform and generalized Hough transform for parameterized shape detection.
- Deep Hough Transform and trainable Hough line priors.
- LETR and later transformer-based line segment detectors.
- Deep Vectorization of Technical Drawings.
- Vectorization of Line Drawings via PolyVector Fields.
- MARVEL for primitive-wise manga/stroke vectorization.

Why it matters for Morphea:

- Editability strongly improves when a circle is a circle, not 30 cubic curves.
- Centerline and stroke reconstruction are strategic gaps in some commercial products.
- Many logos are built from primitives, booleans, repeated motifs, and simple transforms.

Risks:

- Primitive detectors can hallucinate clean geometry over intentionally irregular artwork.
- Hough-like approaches struggle with clutter and many parameters.
- Technical drawing methods may not generalize to colorful illustrations.

Morphea use:

- Generate primitive candidates from both raw edges and segment boundaries.
- Compete primitive candidates against freeform paths using render error plus editability cost.
- Add stroke-specific reconstruction rather than representing every line as a filled outline.

## 6. Amodal Segmentation, Completion, and Layer Peeling

Core idea:

```text
visible regions
  -> object/layer hypotheses
  -> hidden-region completion
  -> independent layer vectorization
```

Relevant work:

- AmodalSVG: amodal image vectorization via semantic layer peeling.
- Amodal segmentation literature for visible-vs-complete object masks.
- VLM-guided inpainting and completion as a hypothesis source.
- Image Vectorization with Depth for depth ordering and convexified hidden shapes.

Why it matters for Morphea:

- This is central to the difference between tracing visible pixels and reconstructing a vector scene.
- Occluded circles, badges, ribbons, shadows, text masks, and overlapping logo marks should become separate editable layers.

Risks:

- Completion can hallucinate hidden geometry that was never intended.
- Natural-image amodal reasoning may not match flat logo construction.
- Incorrect layer order can still render well while being hard to edit.

Morphea use:

- Keep amodal reconstruction as optional hypotheses with confidence and provenance.
- Require visible-boundary evidence, primitive fit, and render-equivalent alternatives.
- Prefer simple complete primitives when they explain visible evidence with fewer nodes.

## 7. Differentiable Rendering and Vector Optimization

Core idea:

```text
candidate SVG
  -> render
  -> loss against source raster
  -> optimize geometry / color / alpha / order
  -> simplify and verify
```

Relevant work:

- DiffVG for differentiable vector graphics rasterization.
- Im2Vec for vector synthesis supervised through raster rendering.
- LIVE for layer-wise image vectorization.
- Primitive for non-differentiable renderer-scored primitive search with hill climbing and partial-difference scoring.
- VectorFusion and CLIP-guided vector graphics generation.
- Bezier Splatting for faster differentiable vector graphics optimization.
- DiffCSG as inspiration for differentiable primitive/boolean optimization.

Why it matters for Morphea:

- Renderer-in-the-loop optimization is the most honest way to resolve visual fidelity.
- It can refine control points, colors, alpha, gradients, and layer order.
- It gives an objective way to choose between similar candidate structures.

Risks:

- Optimization can produce over-parameterized, uneditable SVGs.
- Differentiable losses often miss perceptual or structural quality.
- Local minima are common without strong initialization.

Morphea use:

- Start from deterministic candidates, not random primitives.
- Use Primitive-style candidate search only when segment, edge, topology, or symmetry evidence constrains the primitive family.
- Optimize within strict budgets: primitive count, node count, allowed transforms, color palette, topology.
- Use differentiable rendering as refinement and scoring, not as the whole engine.

## 8. SVG-Specific VLMs and Program Induction

Core idea:

```text
raster / prompt
  -> SVG code or graphics program hypothesis
  -> parse and normalize
  -> render and structurally score
```

Relevant work:

- StarVector for image/text-to-SVG generation using multimodal SVG code modeling.
- VFIG for figure-to-SVG conversion and structural integrity metrics.
- DeepSVG for hierarchical vector representation learning.
- NeuralSVG for layered text-to-vector generation.
- Learning to Infer Graphics Programs from Hand-Drawn Images.
- Recognizing Vector Graphics without Rasterization for graph-based SVG understanding.

Why it matters for Morphea:

- These models can suggest primitives, hierarchy, repetition, and symbolic structure.
- Program induction is especially relevant for diagrams, UI icons, charts, and geometric marks.
- Structural metrics from SVG research are useful even if direct generation is not used.

Risks:

- Direct SVG generation can be invalid, verbose, visually wrong, or hard to edit.
- VLMs may invent semantics not supported by the raster.
- Training data bias can be strong.

Morphea use:

- Use SVG/VLM outputs as candidate generators and repair hints.
- Always parse, normalize, render, and structurally score generated SVG.
- Distill ideas into Morphea-specific primitives and layer classifiers.

## 9. Shape Analysis, Symmetry, Grammar, and Graph Methods

Core idea:

```text
segments / paths / primitives
  -> shape descriptors
  -> symmetry and repetition detection
  -> graph rewrite / grammar candidates
  -> symbols, groups, booleans, transforms
```

Relevant work:

- Shape context and contour descriptors for matching related shapes.
- Medial axis and skeletonization for stroke-like shapes.
- Symmetry detection and repeated-pattern discovery.
- Shape grammars and graph rewriting for structured design families.
- Scene graphs as a representation pattern for relationships between parts.

Why it matters for Morphea:

- Logos often contain rotational symmetry, mirror symmetry, repeated petals, stars, dots, letter-like holes, or constructed boolean shapes.
- Editability improves when repeated elements become cloned symbols or grouped transforms.
- Graph rewriting can simplify a traced mess into a cleaner construction.

Risks:

- Generic shape grammar is too broad for an MVP.
- Symmetry detection can over-regularize hand-drawn or intentionally organic marks.
- Scene-graph research from natural images does not directly map to SVG construction graphs.

Morphea use:

- Start with pragmatic detectors: equal-shape matching, transform fitting, rotational/mirror symmetry, repeated components.
- Emit SVG groups and symbols only when render error stays low and editability improves.
- Later, define small domain grammars for badges, icons, line art, diagrams, and logos.

## 10. Synthetic SVG Training Data

Core idea:

```text
procedural SVG generator
  -> render at many raster degradations
  -> perfect labels for layers, segments, primitives, strokes, occlusion, groups
  -> train Morphea-specific heads
```

Why it matters for Morphea:

- Public natural-image segmentation models are not trained for vector construction intent.
- Synthetic data can provide labels that do not exist in normal datasets: original primitive type, layer order, boolean operations, hidden geometry, stroke centerline, antialias coverage, and intended grouping.
- It avoids legal risk from competitor outputs.

Dataset dimensions to generate:

- flat icons with alpha
- logos and badges
- line art and strokes
- overlapping primitives
- boolean-composed marks
- gradients, shadows, blurs, and transparency
- low-resolution and antialiased exports
- JPEG/WebP compression artifacts
- scanned drawings and thresholded artwork
- text-like glyph regions, but with careful font licensing

Labels to preserve:

- visible segment masks
- amodal full-shape masks
- layer order
- primitive type and parameters
- stroke centerlines and widths
- group membership
- repeated symbols and transforms
- fill/stroke/gradient/shadow/material class
- expected SVG editability profile

Morphea use:

- Train classifiers for local segment strategy: path, primitive, stroke, text-like, gradient, raster fallback.
- Train group predictors over a segment graph.
- Train occlusion/layer candidates.
- Benchmark deterministic and AI-assisted variants with known ground truth.

## Recommended Morphea Research Program

### Near Term

1. Implement a deterministic region graph baseline.
2. Add primitive candidate fitting on top of connected components and boundaries.
3. Add renderer-based metrics: pixel error, edge error, alpha error, topology penalties, node count, primitive ratio, group clarity.
4. Build a synthetic SVG/raster corpus generator before training any Morphea-specific model.
5. Evaluate VTracer, Potrace, Inkscape, Illustrator, Vector Magic, PowerTRACE, Vectorizer.AI, Recraft, Kittl, and VectorEZ only within legal constraints.

### Next

1. Add SAM/HQ-SAM/SAM3/GroundingDINO proposal ingestion.
2. Add DINOv2/DINOv3 dense features to the segment graph.
3. Add stroke/centerline reconstruction as a separate strategy.
4. Add amodal primitive completion for simple occlusion cases.
5. Add differentiable refinement under strict editability budgets.

### Later

1. Train Morphea-specific segmentation/grouping/layer heads on synthetic data.
2. Explore SVG-code VLMs as hypothesis sources.
3. Add domain grammars for badges, logos, diagrams, line art, and UI icons.
4. Build interactive correction tooling around segment graph and layer hypotheses.

## Practical Architecture Implication

The research points to one core design principle:

```text
Do not choose one segmentation.
Build a proposal bank and a scoring system.
```

Every stage should be able to contribute candidates:

- color regions
- connected components
- SAM masks
- grounded masks
- dense-feature clusters
- edge contours
- primitive fits
- stroke skeletons
- amodal completions
- generated SVG/program hypotheses

Then Morphea should select a compact SVG scene graph using multi-objective scoring:

- visual fidelity
- boundary fidelity
- alpha fidelity
- topology consistency
- primitive simplicity
- node count
- layer plausibility
- group/repetition clarity
- export compatibility
- uncertainty/provenance

## Sources

- SAM 2: https://arxiv.org/abs/2408.00714
- SAM 3: https://arxiv.org/abs/2511.16719
- HQ-SAM: https://arxiv.org/abs/2306.01567
- Grounding DINO: https://arxiv.org/abs/2303.05499
- Florence-2: https://arxiv.org/abs/2311.06242
- SEEM: https://arxiv.org/abs/2304.06718
- DINOv2: https://arxiv.org/abs/2304.07193
- DINOv3: https://arxiv.org/abs/2508.10104
- Deep image matting survey: https://arxiv.org/abs/2304.04672
- Robust Video Matting: https://arxiv.org/abs/2108.11515
- SAMVG: https://arxiv.org/abs/2311.05276
- AmodalSVG: https://arxiv.org/abs/2604.10940
- Image Vectorization with Depth: https://arxiv.org/abs/2409.06648
- A Formalization of Image Vectorization by Region Merging: https://arxiv.org/abs/2409.15940
- Deep Vectorization of Technical Drawings: https://arxiv.org/abs/2003.05471
- Vectorization of Line Drawings via PolyVector Fields: https://arxiv.org/abs/1801.01922
- Deep Hough-Transform Line Priors: https://arxiv.org/abs/2007.09493
- Line Segment Detection Using Transformers without Edges: https://arxiv.org/abs/2101.01909
- DiffVG: https://people.csail.mit.edu/tzumao/diffvg/
- Im2Vec: https://arxiv.org/abs/2102.02798
- LIVE: https://arxiv.org/abs/2206.04655
- Bezier Splatting: https://arxiv.org/abs/2503.16424
- DiffCSG: https://arxiv.org/abs/2409.01421
- DeepSVG: https://arxiv.org/abs/2007.11301
- StarVector: https://arxiv.org/abs/2312.11556
- VFIG: https://arxiv.org/abs/2603.24575
- NeuralSVG: https://arxiv.org/abs/2501.03992
- Learning to Infer Graphics Programs from Hand-Drawn Images: https://arxiv.org/abs/1707.09627
- MARVEL: https://arxiv.org/abs/2110.04830
- Shape grammar overview: https://en.wikipedia.org/wiki/Shape_grammar
- Shape context overview: https://en.wikipedia.org/wiki/Shape_context
- Hough transform overview: https://en.wikipedia.org/wiki/Hough_transform
