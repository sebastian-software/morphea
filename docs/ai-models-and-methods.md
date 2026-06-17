# AI Models and Methods for Segmentation and Structure Understanding

Date: 2026-06-17

This document analyzes AI models and procedures that could help Morphea reconstruct editable SVG structure from raster images. The focus is not generic image understanding. The focus is whether a method helps produce better segment graphs, semantic groups, inferred layers, primitives, strokes, text-like regions, repeated elements, and renderer-verifiable vector candidates.

## Executive Summary

The most useful direction is not a single end-to-end AI vectorizer. The best architecture is a proposal-and-verification stack:

```text
Raster image
  -> deterministic low-level regions
  -> AI mask proposals
  -> dense feature embeddings
  -> open-vocabulary grounding when useful
  -> segment graph fusion
  -> semantic grouping and style/material classification
  -> primitive/layer/occlusion hypotheses
  -> deterministic vector fitting
  -> renderer-verified selection
```

Recommended near-term stack:

1. Use deterministic color/edge segmentation as the stable baseline.
2. Add SAM-family mask proposals for object/part candidates, not as final truth.
3. Use dense vision features such as DINOv2/DINOv3-style embeddings for clustering and grouping.
4. Use GroundingDINO/Grounded-SAM/SAM 3-style concept grounding only when semantic prompts help.
5. Use HQ-SAM-like boundary refinement where mask boundaries are too soft or imprecise.
6. Use SVG-specific research ideas from SAMVG, AmodalSVG, StarVector, and VFIG as architecture references.
7. Train Morphea-specific models from synthetic rendered SVG corpora once the deterministic pipeline exists.

The main rule: AI proposes; the renderer disposes. AI output should become hypotheses with confidence and provenance, then compete against geometry, topology, editability, and render-error metrics.

## What Morphea Needs from AI

Morphea needs help with these problems:

- identifying candidate segments at multiple granularities
- deciding which visible regions belong together
- distinguishing fill, stroke, text, shadow, gradient, texture, and photo-like local regions
- detecting repeated structures and symmetry
- inferring likely full shapes behind occlusion
- suggesting whether a region should become a primitive, free path, stroke, gradient, symbol, text, or raster fallback
- producing repair hypotheses when render difference remains high

Morphea does not need AI to directly output the final SVG. Direct SVG generation is interesting as a research signal, but the core engine should remain verifiable.

## Model Families

### 1. Promptable Mask Proposal Models

Relevant models:

- SAM 2 / SAM 2.1
- SAM 3
- SAM-HQ / HQ-SAM 2
- EfficientSAM / MobileSAM / FastSAM variants as speed tradeoffs

Use in Morphea:

- Generate mask candidates for objects, parts, holes, local regions, and potential semantic groups.
- Run automatic mask generation to build a proposal bank.
- Use point/box/mask prompts from deterministic regions to refine ambiguous segments.
- Use multiple granularities rather than a single final segmentation.

Why this matters:

SAM 2 is useful because it supports image and video segmentation, automatic mask generation, and multiple checkpoint sizes. Its image predictor can act as a mask proposal service. SAM 3 is especially interesting because it adds concept prompts, returning masks and identities for all matching object instances. For Morphea, concept prompts could help identify "all leaves", "all stars", "all letters", "all shadows", or "all repeated icon elements".

Risks:

- SAM-style masks often follow semantic object boundaries, not necessarily the vector construction boundaries.
- For flat icons, SAM may merge distinct design layers that touch or overlap.
- For logos, concept labels may be wrong or irrelevant.
- Mask boundaries can be too coarse for brand-critical vector reconstruction.

Recommendation:

Use SAM-family models as a proposal generator, not a segmentation oracle. Every mask should be scored against boundary alignment, color homogeneity, topology, primitive fit, and render error.

### 2. High-Quality Boundary Refinement

Relevant models:

- HQ-SAM / SAM-HQ
- PA-SAM-like prompt adapters
- deep edge detectors such as HED, DexiNed, PiDiNet, or modern tiny edge detectors
- matting models for alpha-heavy raster sources

Use in Morphea:

- Improve boundaries after rough segmentation.
- Recover fine holes, thin strokes, sharp corners, and delicate local shape details.
- Estimate antialias and alpha transition regions.
- Separate contour evidence from fill evidence.

Why this matters:

HQ-SAM specifically targets SAM's weakness on intricate structures by adding a high-quality output token and fusing early/final ViT features for better details. This is directly relevant for logos and icons where a small notch, serif, or corner radius matters.

Risks:

- Better masks are not automatically better vector shapes.
- Boundary refinement can preserve raster noise unless paired with simplification and primitive fitting.
- Learned edge maps can over-detect internal texture and JPEG artifacts.

Recommendation:

Use high-quality boundary models as one input to the edge model. Combine them with deterministic antialias analysis and vector-fit residuals.

### 3. Open-Vocabulary Grounding and Referring Segmentation

Relevant models and procedures:

- Grounding DINO
- Grounded SAM / Grounded SAM 2
- SAM 3 concept prompting
- Florence-2-style prompt-based detection/grounding/segmentation
- Qwen2.5-VL-style visual grounding and document/diagram understanding

Use in Morphea:

- Convert text or VLM-generated labels into boxes/masks.
- Locate semantic elements such as "wordmark", "icon", "leaf", "star", "shadow", "badge border", or "letter O".
- Provide group-level priors for repeated structures.
- Help build interactive tooling: user says "split the shadow", "select all petals", "treat this as text".

Why this matters:

Grounding DINO detects arbitrary objects from category names or referring expressions. Grounded SAM combines a detector with SAM to produce text-driven masks. SAM 3 goes further by unifying detection, segmentation, and tracking around concept prompts.

Risks:

- Natural-language categories are a bad fit for many abstract logos.
- Labels such as "leaf" or "bird" can bias the engine into hallucinated semantics.
- Text prompts are brittle for arbitrary brand marks.

Recommendation:

Use grounding as an optional semantic assist layer. For the core pipeline, prefer visual evidence and render metrics. Grounding is strongest for mixed illustrations, clip art, diagrams, and user-directed correction.

### 4. Dense Feature Embeddings for Segment Grouping

Relevant models:

- DINOv2
- DINOv3
- CLIP/SigLIP-style image-text embeddings for coarse semantics
- Florence/Qwen-style VLM embeddings where accessible

Use in Morphea:

- Cluster pixels, patches, or segments by visual similarity beyond raw color.
- Identify repeated elements that differ slightly because of antialiasing, compression, gradient, or scale.
- Build segment graph features for group inference.
- Detect local material/style classes: flat fill, stroke, text-like, shadow-like, texture-like.

Why this matters:

DINOv2 demonstrated strong all-purpose visual features at image and pixel levels. DINOv3 is especially relevant because it targets high-quality dense features and addresses degradation of dense feature maps during long training. These embeddings can help Morphea group regions even when color alone fails.

Risks:

- Dense features are usually trained on natural images, not flat vector artwork.
- Feature maps may be low-resolution relative to icon geometry.
- Embedding similarity can group semantically similar but geometrically separate elements that should remain separate editable shapes.

Recommendation:

Use dense features as graph attributes, not direct segmentation. The segment graph should combine color, geometry, edge, containment, DINO-like features, and render feedback.

### 5. SVG-Specific Vision-Language Models

Relevant models/papers:

- StarVector
- VFIG
- SAMVG

Use in Morphea:

- Learn how VLMs represent SVG primitives and hierarchy.
- Extract evaluation ideas for structural SVG quality.
- Use direct SVG generation as a repair/hypothesis source for simple cases.
- Use generated SVGs to propose primitives or groups, then validate through rendering.

Why this matters:

StarVector argues that traditional curve-based vectorization lacks semantic understanding and struggles with SVG primitives beyond paths. It trains directly in SVG code space and emphasizes compact primitive use. VFIG focuses on complex figure-to-SVG conversion, hierarchical local structures, coarse-to-fine training, and structural integrity metrics. SAMVG is directly relevant because it uses SAM segmentation to guide multi-stage vectorization.

Risks:

- Direct SVG-code models may produce invalid, hard-to-edit, or visually wrong output.
- Training data can bias output toward diagram styles rather than logos.
- Pixel-level fidelity may be lower than deterministic tracing plus optimization.

Recommendation:

Do not use VLMs as the main SVG generator. Use them to propose primitives, hierarchy, semantic labels, and evaluation metrics. Keep deterministic vector fitting and renderer verification as the final gate.

### 6. Amodal and Layer-Reconstruction Methods

Relevant models/papers:

- AmodalSVG
- amodal segmentation / amodal completion literature
- VLM-guided inpainting for hidden-layer hypotheses

Use in Morphea:

- Infer full shapes behind occlusion.
- Separate visible masks from inferred full shapes.
- Propose semantic layers before vectorization.
- Decide when a partial visible contour should become a full primitive under another layer.

Why this matters:

AmodalSVG is the closest research match to Morphea's layer-inference goal. It explicitly criticizes modal tracing for producing semantically entangled and geometrically incomplete SVGs, then reconstructs complete object geometries into independent vector layers.

Risks:

- Amodal completion can hallucinate. That is dangerous for logos and brand assets.
- Natural-image inpainting priors may not respect geometric exactness.
- Hidden regions are often underdetermined; multiple SVG scenes can render identically.

Recommendation:

Use amodal methods to generate layer hypotheses, not facts. Accept hidden geometry only when shape priors, symmetry, continuity, and render-equivalent simplification strongly support it.

### 7. Depth and 3D Priors

Relevant models:

- Depth Anything V2
- monocular depth foundation models
- SAM 3D / 3D reconstruction systems for natural images

Use in Morphea:

- Mostly for photos, complex illustrations, and shadow/occlusion reasoning.
- Distinguish foreground/background in natural-image regions.
- Help classify local `photo-like` or `shadow-like` segments.

Why this matters:

Depth Anything V2 produces fine-grained and robust relative depth maps and has multiple model sizes. This could help with non-core photo-like segments or realistic illustrations.

Risks:

- Depth is mostly irrelevant for flat logos and icons.
- Depth priors can actively mislead on abstract vector art.
- Depth models infer physical scenes, while logos often use symbolic layering.

Recommendation:

Do not include depth in the MVP. Keep it as an optional later module for photos and complex illustrations.

### 8. Text, OCR, and Font Understanding

Relevant models:

- PaddleOCR-style OCR pipelines
- TrOCR and transformer OCR models
- VLMs with document/diagram grounding
- font matching and glyph outline retrieval systems

Use in Morphea:

- Detect text-like regions.
- Decide whether to output text, glyph paths, or generic shapes.
- Recover wordmarks and labels when possible.
- Avoid treating text as random contours too early.

Risks:

- Logos often use custom lettering and modified glyphs.
- Font matching is a separate hard problem.
- Outputting live SVG text can be wrong if the exact font is unavailable.

Recommendation:

Classify text-like regions early, but defer exact text reconstruction. MVP should output paths for text-like regions while preserving group labels and OCR guesses as metadata. Later, add optional font matching.

## Proposed Morphea AI Architecture

### Proposal Bank

Create a proposal bank from multiple sources:

- deterministic color connected components
- deterministic edge/contour maps
- SAM automatic masks
- SAM prompt masks from component boxes/points
- GroundingDINO/SAM 3 concept masks when labels are available
- DINO feature clusters
- OCR/text detector boxes
- saliency/matting masks for photo-like regions

Each proposal should be stored with:

```text
Proposal {
  id
  source
  mask
  bbox
  confidence
  prompt?
  label?
  featureEmbedding?
  boundaryScore
  colorHomogeneityScore
  topologyEvidence
  overlaps[]
  conflicts[]
}
```

### Mask Fusion and Ranking

Do not pick one model's segmentation. Fuse proposals into a segment graph.

Score proposals by:

- boundary alignment with image gradients and antialias edges
- color/material homogeneity
- geometric simplicity
- primitive fit potential
- consistency with neighboring proposals
- containment/hole correctness
- render-error reduction when vectorized
- editability impact

### Segment Graph Features

Each segment node should carry:

- color model
- alpha model
- edge model
- local texture statistics
- DINO-like dense embedding summary
- OCR/text-likeness score
- stroke-likeness score
- shadow/gradient score
- repetition/symmetry candidates
- containment and adjacency relations

### Semantic Grouping

Group segments using a hybrid of:

- graph clustering
- repeated-shape detection
- DINO feature similarity
- color/material compatibility
- symmetry/alignment evidence
- VLM or grounding labels as soft priors
- render-driven validation

### Layer and Occlusion Hypotheses

Generate hypotheses such as:

- full primitive behind occluder
- stroke above fill
- shadow under object
- highlight above base shape
- repeated symbol instances
- text group above/beside icon

Only accept hypotheses that improve or preserve render fidelity and reduce structural complexity.

## Training Strategy for Morphea-Specific AI

The most promising long-term path is to create a synthetic training corpus from SVGs.

### Synthetic Data Engine

Generate pairs:

```text
source SVG scene graph
  -> render to raster at multiple resolutions
  -> apply antialiasing, scaling, blur, compression, noise, alpha compositing
  -> train/evaluate inverse reconstruction targets
```

Targets can include:

- segment masks
- semantic groups
- layer order
- primitive class
- stroke/fill classification
- occlusion labels
- visible mask vs inferred full shape
- editability cost
- render-error maps

### Model Components to Train

Start with smaller specialized models:

1. Segment style classifier: fill, stroke, text-like, shadow, gradient, raster-detail, photo-like.
2. Primitive classifier: circle, ellipse, rect, rounded rect, polygon, free path, stroke.
3. Grouping model: which segments belong together.
4. Layer relation model: above/below/occludes/same-object.
5. Repair model: given render-error heatmap, propose missing or wrong structure.

Do not start by training an end-to-end raster-to-SVG model. The deterministic engine should define the training targets and quality metrics first.

## Recommended Roadmap

### Phase 1: Deterministic + Proposal Research

- Implement deterministic region and segment graph extraction.
- Run SAM 2/SAM 3/HQ-SAM/VTracer-style outputs on the same benchmark images.
- Store all masks as proposals, not decisions.
- Compare proposals with boundary, color, and render metrics.

### Phase 2: Feature and Grouping Layer

- Add DINOv2/DINOv3 dense feature extraction.
- Add segment-level embedding summaries.
- Build repeated-element and semantic-group candidates.
- Add text-like and stroke-like classifiers.

### Phase 3: Open-Vocabulary Assist

- Add GroundingDINO/Grounded-SAM or SAM 3 concept prompts for interactive and semi-automatic workflows.
- Use VLMs to label segment groups and propose repair hypotheses.
- Keep all semantic outputs as soft priors.

### Phase 4: Morphea-Specific Training

- Build synthetic SVG-to-raster corpus.
- Train segment style and primitive classifiers.
- Train grouping/layer-relation models.
- Evaluate against deterministic baselines and external competitors.

### Phase 5: Amodal Reconstruction

- Prototype AmodalSVG-like layer peeling for selected cases.
- Use inpainting only as a hypothesis generator.
- Accept hidden geometry only with strong geometric and render-equivalence evidence.

## Ranking by Immediate Practical Value

| Rank | Model / method | Role | Why |
| --- | --- | --- | --- |
| 1 | Deterministic color/edge segmentation plus proposal graph | Baseline | Required for stable, inspectable decisions. |
| 2 | SAM 2 / SAM 3 automatic and prompted masks | Mask proposal | Strong general segmentation; useful multi-granularity candidates. |
| 3 | VTracer/Potrace-style vector baselines | Geometry reference | Provides practical vectorization baselines and mask-to-path behavior. |
| 4 | DINOv2/DINOv3 dense features | Grouping and similarity | Helps beyond raw color, especially repeated elements and material classes. |
| 5 | HQ-SAM / edge refinement | Boundary quality | Useful for fine details and antialias boundary evidence. |
| 6 | GroundingDINO / Grounded SAM / SAM 3 concepts | Semantic assist | Useful for user-guided or illustration-heavy cases. |
| 7 | SAMVG / AmodalSVG | Architecture inspiration | Very aligned with segmentation-first and layer-reconstruction goals. |
| 8 | StarVector / VFIG | SVG semantic priors | Useful for primitives, hierarchy, and evaluation ideas. |
| 9 | Depth Anything V2 | Photo/illustration assist | Useful later, not for MVP logos/icons. |
| 10 | Optional OCR/font models | Lettering-like regions | Useful later as metadata/review aid, but grouping must not require OCR. |

## Main Risks

1. AI over-segmentation: too many proposals can make the graph expensive and noisy.
2. AI under-segmentation: semantic object masks can merge separate vector layers.
3. Hallucinated semantics: VLM labels can be plausible but wrong.
4. Boundary mismatch: natural-image segmentation boundaries may not align with vector construction edges.
5. Brand-critical geometry: even tiny errors in logos can be unacceptable.
6. License constraints: model licenses vary and must be checked before embedding or training.
7. Compute cost: SAM/VLM stacks can be heavy; the MVP should remain usable without requiring a giant model.

## Architectural Decision Candidates

Potential ADRs:

1. AI outputs are proposal hypotheses, not final decisions.
2. The segment graph is the integration point for deterministic and AI signals.
3. Use synthetic rendered SVGs as the primary supervised training source for Morphea-specific models.
4. Keep semantic grounding optional and user-correctable.
5. Do not use amodal completion without renderer/topology/geometric validation.

## Source Inventory

Segmentation and grounding:

- SAM 2 paper: https://arxiv.org/abs/2408.00714
- SAM 2 repository: https://github.com/facebookresearch/sam2
- SAM 3 paper: https://arxiv.org/abs/2511.16719
- Grounding DINO paper: https://arxiv.org/abs/2303.05499
- Grounding DINO repository: https://github.com/IDEA-Research/GroundingDINO
- Grounded Segment Anything repository: https://github.com/IDEA-Research/Grounded-Segment-Anything
- HQ-SAM paper: https://arxiv.org/abs/2306.01567
- HQ-SAM repository: https://github.com/SysCV/sam-hq
- Semantic-SAM paper: https://arxiv.org/abs/2307.04767
- SEEM paper: https://arxiv.org/abs/2304.06718

Dense features and structure:

- DINOv2 paper: https://arxiv.org/abs/2304.07193
- DINOv3 paper: https://arxiv.org/abs/2508.10104
- Florence-2 paper: https://arxiv.org/abs/2311.06242
- Qwen2.5-VL technical report: https://arxiv.org/abs/2502.13923

Vector-specific research:

- SAMVG paper: https://arxiv.org/abs/2311.05276
- StarVector paper: https://arxiv.org/abs/2312.11556
- VFIG paper: https://arxiv.org/abs/2603.24575
- AmodalSVG paper: https://arxiv.org/abs/2604.10940

Depth, matting, and edge support:

- Depth Anything V2 paper: https://arxiv.org/abs/2406.09414
- Depth Anything V2 repository: https://github.com/DepthAnything/Depth-Anything-V2
- Matte Anything paper: https://arxiv.org/abs/2306.04121
- BiRefNet paper: https://arxiv.org/abs/2401.03407
- HED paper: https://arxiv.org/abs/1504.06375
- DexiNed paper: https://arxiv.org/abs/2112.02250

Text/OCR:

- TrOCR paper: https://arxiv.org/abs/2109.10282
