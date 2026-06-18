# Tracing Algorithms and Preprocessing

Date: 2026-06-17

This note collects useful ideas from Potrace, `mkbitmap`, VTracer, and related contour-tracing procedures for Morphea's shape-first pixel-to-vector engine.

## Summary

Potrace is still one of the most useful algorithm references for binary mask tracing. It is not a complete solution for Morphea because it works on binary regions, does not reason about color layers, and does not infer hidden shapes. Its value is the geometric core: path decomposition, ambiguity policies, despeckling, straightness tests, polygon optimization, corner handling, and Bezier curve optimization.

VTracer is the more relevant open-source color baseline. It adds color clustering, hierarchy, stacked/cutout output modes, path simplification, staircase cleanup, and curve fitting controls. It is closer to an MVP baseline, but it still primarily traces visible color regions rather than reconstructing likely source shapes and occluded layers.

For Morphea, the useful direction is to treat Potrace and VTracer as deterministic candidate generators inside a broader segment/layer pipeline. They should provide masks, contours, polygon candidates, and curve candidates. They should not own final SVG semantics.

Preprocessing should be evidence-preserving. The raw input must remain available, and preprocessing should emit named evidence layers, candidate masks, uncertainty maps, and provenance instead of replacing the image with one "cleaned" raster.

## Potrace Ideas Worth Reusing

### Pixel-Corner Path Decomposition

Potrace decomposes a bitmap into paths on the grid of pixel corners. Paths separate black and white pixels, with black pixels on one side and white pixels on the other. This is a strong foundation for binary masks because it yields explicit boundaries, holes, and orientations.

Morphea use:

- Convert any confident binary mask into oriented boundary paths.
- Preserve holes and cutouts as topology, not just visual gaps.
- Store ambiguous boundary choices as alternatives when masks are uncertain.

### Turn Policies for Ambiguous Boundaries

Potrace exposes turn policies for ambiguous path decomposition: left, right, black, white, minority, majority, and random. The default minority policy tends to choose the less common neighboring color at ambiguous turns.

Morphea use:

- Treat turn policy as a hypothesis dimension for ambiguous masks.
- Use minority/majority behavior as a cheap topology prior.
- Score alternatives through render error, topology sanity, and editability cost.

### Despeckling by Signed Area

Potrace removes small paths using an area threshold (`turdsize`). The idea is simple but valuable: connected regions below a minimum area are often noise.

Morphea should adapt this to the `EffectiveResolutionModel`:

- Remove tiny regions only when they are below the minimum reliable feature size.
- Keep repeated tiny regions if they look like a deliberate motif, text detail, halftone, or icon pattern.
- Mark removed regions in preprocessing provenance so humans can audit the decision.

### Non-Local Straightness

Potrace explicitly notes that tracing should not be purely local. A low-slope straight line should not become a staircase. Its straightness test uses a max-distance metric and accepts a path segment as straight when the path stays within about half a pixel of the candidate line.

Morphea use:

- Prefer globally supported straight lines over locally following every pixel stair.
- Distinguish edge sampling artifacts from real notches.
- Use line support length, residuals, and local antialias evidence before preserving small dents.

### Optimal Polygon Approximation

Potrace builds an intermediate polygon before smoothing. The polygon is optimized over possible segment choices rather than greedily preserving every contour kink.

Morphea use:

- Build polygon candidates before curve fitting.
- Score candidates by visual error, node count, primitive fit, and corner confidence.
- Keep a cheaper Ramer-Douglas-Peucker style simplifier for quick proposals, but reserve dynamic-programming or graph search for high-value segments.

### Corner and Curve Control

Potrace uses an `alphamax` parameter to decide whether a polygon vertex becomes a smooth curve join or a corner. Smaller values preserve more corners; larger values round more aggressively. The curve construction uses the Bezier circle approximation constant:

```text
k = 4/3 * (sqrt(2) - 1) ~= 0.55228475
```

Morphea use:

- Make corner preservation a first-class objective.
- Use angle, support length, color evidence, and antialias geometry before rounding.
- Penalize unjustified rounding, especially for logos, icons, and UI symbols.

### Curve Optimization

Potrace's optional curve optimization replaces sequences of Bezier segments with fewer curves when constraints are satisfied. It uses area preservation, tangency checks, distance limits, and a shortest-path optimization that prefers fewer segments and then lower penalty.

Morphea use:

- Optimize curves after corner detection, not before.
- Do not reduce nodes if the simplification turns straight edges into soft curves.
- Use render verification to decide whether fewer curves are worth the error.

### Quantization

Potrace quantizes output coordinates to a chosen unit by default. This is useful for compactness but can hide subpixel structure.

Morphea use:

- Keep high precision internally.
- Quantize only at export time.
- Make export precision profile-dependent.

## `mkbitmap` Preprocessing Ideas

`mkbitmap` is Potrace's preprocessing utility for greyscale and color sources. Its documented operation order is:

```text
inversion -> highpass filtering -> scaling -> thresholding
```

Useful ideas:

- Highpass filtering can suppress uneven background while preserving foreground line detail.
- Scaling before thresholding can preserve more detail than thresholding first.
- Optional blur can reduce noise after highpass filtering.
- Scaling too little loses detail; scaling too much can invent detail.
- Thresholding is appropriate for scans and line art, not as a universal step for color logos.

Morphea use:

- Treat highpass, blur, scale, and threshold as named evidence variants.
- Do not let thresholded output replace the raw image.
- Prefer scale-before-threshold variants for scanned line art and monochrome drawings.
- Avoid aggressive interpolation as truth; record it as an uncertain hypothesis.

## VTracer Ideas Worth Reusing

### Color Clustering Before Tracing

VTracer first clusters the input image, then traces clusters into vector regions. This is a better baseline for color logos than binary-only tracing.

Morphea use:

- Use edge-aware palette and region candidates before contour tracing.
- Keep antialias colors attached to adjacent fills rather than treating them as real regions.
- Allow several palette candidates when color boundaries are ambiguous.

### Stacked and Cutout Hierarchies

VTracer exposes stacked and cutout output modes. Stacked output layers shapes on top of one another; cutout output subtracts holes from lower layers.

Morphea use:

- Evaluate both visible-region and inferred-layer hypotheses.
- Represent negative space explicitly as holes, masks, or upper-layer shapes.
- Prefer full hidden shapes when they are simpler and visually equivalent.

### Path Walking and Staircase Removal

VTracer path walking combines consecutive steps in the same direction, then simplifies staircases. Its documentation describes using signed triangle area around neighboring points to decide whether stair-step points are inset or outset.

Morphea use:

- Use signed area and orientation to avoid preserving sampling staircases.
- Keep genuine pixel-art stair steps only when the effective resolution model says they are intentional.
- Use local edge coverage to decide whether a diagonal should become a straight vector line.

### Polygon Simplification

VTracer uses a greedy simplification strategy: extend a candidate line segment while intermediate points stay within a penalty threshold. Its docs discuss penalties based on triangle area, height, and base length.

Morphea use:

- Use greedy simplification for fast initial candidates.
- Escalate to global optimization for important or ambiguous segments.
- Tie simplification tolerance to source resolution, antialias width, and output profile.

### Corner-Preserving Smoothing

VTracer uses a modified 4-point subdivision scheme and an angle threshold to avoid smoothing sharp corners away.

Morphea use:

- Preserve corners before applying smoothing.
- Expose corner confidence in debugging overlays.
- Compare smoothed and unsmoothed candidates with renderer verification.

### Splice Points for Curve Fitting

VTracer identifies splice points using inflection points and angle displacement thresholds. This helps split a path into curve-fitting segments.

Morphea use:

- Detect inflection sign changes from signed angle deltas.
- Split paths at corners, inflections, tangent discontinuities, and style changes.
- Prefer regular curves and arcs when they fit as well as free Beziers.

## Useful Formulas and Procedures

### Signed Polygon Area

```text
A = 1/2 * sum_i (x_i * y_{i+1} - x_{i+1} * y_i)
```

Uses:

- region area
- orientation
- hole detection
- despeckle thresholds
- triangle orientation
- inset/outset staircase decisions

### Perpendicular Distance to a Line

```text
d(p, a, b) = abs(cross(p - a, b - a)) / norm(b - a)
```

Uses:

- line fitting residuals
- Ramer-Douglas-Peucker simplification
- straight-edge confidence
- curve fitting error

### Max-Norm Distance

```text
d_inf(p, q) = max(abs(p.x - q.x), abs(p.y - q.y))
```

Uses:

- Potrace-style half-pixel straightness support
- pixel-grid-aware geometry tests

### Triangle Area Penalty

```text
A_triangle = 1/2 * abs(cross(b - a, c - a))
height = 2 * A_triangle / norm(c - a)
```

Uses:

- staircase cleanup
- greedy line simplification
- deciding whether intermediate contour points matter

### Ramer-Douglas-Peucker Simplification

RDP recursively replaces a polyline section with a single segment when the maximum perpendicular error is below a tolerance.

Morphea should use it as a baseline, but not as the only simplifier because it is local and can preserve the wrong points around corners and antialias staircases.

### Least-Squares Line Fit

For a set of points, compute the centroid and covariance matrix. The principal eigenvector gives the dominant line direction; residual variance gives line confidence.

Uses:

- straight line detection
- rectangle and polygon side fitting
- distinguishing real corners from noisy boundary samples

### Signed Angle Delta

```text
delta_theta = atan2(cross(e_i, e_{i+1}), dot(e_i, e_{i+1}))
```

Uses:

- corner detection
- inflection detection
- curve splice points
- regular curve and arc fitting

### Cubic Bezier Circle Approximation

```text
k = 4/3 * (sqrt(2) - 1)
```

This is the standard handle-length factor for approximating a quarter circle with a cubic Bezier.

Uses:

- circle and ellipse candidates
- rounded rectangle reconstruction
- regular arc fitting

### Morphological Filters

Opening, closing, erosion, and dilation are useful as evidence variants:

- opening removes small isolated foreground specks
- closing fills small holes
- dilation/erosion can estimate stroke thickness and edge uncertainty

These should be tied to the effective feature size, not hardcoded globally.

## Recommended Preprocessing Pipeline

Preprocessing should produce evidence, not final truth.

### 1. Decode and Normalize

- Decode image and preserve original pixels.
- Normalize color into linear RGB and a perceptual space such as OKLab/Lab.
- Separate alpha, premultiplied color, and background where possible.
- Record image size, metadata, format, and compression signals.

### 2. Estimate Effective Resolution

Produce an `EffectiveResolutionModel`:

- input size
- estimated source scale
- antialias band width
- blur score
- compression noise score
- local edge confidence
- minimum reliable feature size
- artifact risk regions

This model should influence every later decision about dents, notches, tiny holes, and curve wobble.

### 3. Model Antialias and Coverage

Classify edge pixels as coverage between adjacent fills where possible. Do not treat every antialias color as a real palette color.

Outputs:

- coverage map
- edge confidence map
- neighboring fill-color assignments
- uncertain edge regions

### 4. Generate Palette and Region Candidates

- Use edge-aware color quantization.
- Build connected components per candidate color/material.
- Keep multiple palette hypotheses when the image is ambiguous.
- Detect gradient/shadow-like regions early and defer them from the shape-first MVP where appropriate.

### 5. Branch Evidence Variants

Use multiple preprocessing branches when the input quality suggests them:

| Variant | Use when | Output |
| --- | --- | --- |
| Raw alpha-aware | clean PNGs, icons, logos | baseline masks and edges |
| Light denoise | JPEG/compression damage is detected | denoised evidence image and risk map |
| Highpass scan | uneven paper/background scans | foreground line-art evidence |
| Scale-before-threshold | monochrome scans or drawings | thresholded masks with provenance |
| Adaptive threshold | uneven lighting or scan contrast | alternative binary masks |
| Morphological cleanup | tiny holes/specks below reliable size | cleanup candidates, not destructive edits |

### 6. Emit a Reviewable Layer-Mask Bundle

The first review/debug stage can be a layer decomposition stored as masks and overlays:

- visible segments
- candidate layers
- cutout masks
- uncertainty masks
- preprocessing overlays
- artifact risk overlays
- readable review summary
- provenance for every mask

This is useful before final SVG fitting because it lets us evaluate whether the engine understands the image structure.

## What to Avoid

- Do not globally blur the image before geometry extraction by default.
- Do not use thresholding as the default for color logos.
- Do not upscale aggressively and then treat invented interpolation detail as real.
- Do not remove tiny components without checking repeated motifs, counters, text, and intentional small marks.
- Do not smooth first and detect corners later; this causes the common "everything is rounded" failure mode.
- Do not collapse antialias colors into independent regions.

## Implementation Notes

Initial Rust modules could be organized around:

- `preprocess`: normalization, evidence variants, effective resolution, artifact maps
- `bitmap_trace`: binary mask path decomposition and topology
- `contour`: path walking, orientation, holes, contour cleanup
- `polygon`: simplification, straightness, corner confidence
- `curve_fit`: arcs, cubic Beziers, regular curves, optimization
- `layer_masks`: reviewable segment/layer bundles

Potrace's source is GPL, so its code should not be copied into Morphea unless the project deliberately accepts GPL compatibility. Its paper and behavior are still very useful as algorithm references. VTracer is MIT-licensed, so source-level reuse is more feasible, but architecture fit and output quality should still be evaluated before taking dependencies.

## First Experiments

1. Implement binary mask path decomposition for generated synthetic masks.
2. Add signed area, orientation, hole detection, and area-based despeckling.
3. Add straight-line support tests and compare RDP, greedy simplification, and dynamic-programming candidates.
4. Add antialias coverage and effective-resolution overlays.
5. Run Potrace and VTracer on the synthetic fixture set and compare rendered error, node count, corner preservation, and layer interpretability.
6. Store layer-mask bundles before SVG export so segmentation and preprocessing can be reviewed independently.

## Sources

- [Potrace](https://potrace.sourceforge.net/)
- [Potrace algorithm paper](https://potrace.sourceforge.net/potrace.pdf)
- [`mkbitmap` examples](https://potrace.sourceforge.net/mkbitmap.html)
- [`mkbitmap` man page](https://potrace.sourceforge.net/mkbitmap.1.html)
- [Potrace 1.16 source tarball](https://potrace.sourceforge.net/download/1.16/potrace-1.16.tar.gz)
- [VTracer repository](https://github.com/visioncortex/vtracer)
- [VTracer docs](https://www.visioncortex.org/vtracer-docs/)
- [Vision Cortex Impression docs](https://www.visioncortex.org/impression-docs/)
