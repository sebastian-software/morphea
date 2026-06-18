# Implementation Progress

Date: 2026-06-18
Status: Active

This document records implementation progress against [Implementation Milestones](implementation-milestones.md). It captures decisions made during implementation when they are too small for an ADR but important for continuation.

## Current Milestone Status

| Milestone | Status | Evidence |
| --- | --- | --- |
| M0 Repository and Runtime Foundation | Implemented seed, still evolving | Rust workspace, CLI skeleton, shared schemas, fixture validation, empty and populated `EvaluationReport` paths, runtime contracts, and tests exist. |
| M1a Fixture generator and schemas | Active seed | `morphea fixtures generate` creates fifteen Golden fixture bundles with SVG, PNGs, per-shape visible masks where applicable, ground truth, and expected metrics, including centerline-stroke fixtures, topology gates, a two-color mark fixture, a same-color repeated-block fixture, and the first `region_graph_basic` compound-path cutout fixture. |
| M1b Evaluation harness | Active seed | `eval` renders `source.svg` with `resvg`, compares it against fixture rasters, reports pixel/local max/tolerant-edge error, topology actuals, emits gate results, and can emit rendered-source, heatmap, and edge-diff artifacts. `eval smoke` is green on the committed Golden set. `eval --baseline-vectorize` records current vectorizer render/editability/topology metrics and enforces baseline-specific render/editability/topology gates. |
| M2 Raster evidence and LayerMaskBundle baseline | Active seed | `analyze` emits exact palette evidence, dominant color-family segments, antialias/coverage evidence, palette-assignment evidence, segment masks, segment/background/palette-assignment/uncertainty/artifact-risk overlays, reviewable uncertainty correction operations, and visible segment IoU when fixture ground truth is provided. `analyze smoke` runs the pass across every committed Golden fixture input with best-visible-IoU and palette-assignment gates and is green on the current set. |
| M3 Baseline Shape Vectorizer | Active seed, editable smoke green | `vectorize` emits a deterministic faithful contour SVG from visible-alpha masks or per-color masks and reports path/node counts plus render, topology, primitive-recovery, group-recovery, stroke-recovery, and cutout-recovery metrics against the input raster. `--profile editable` currently recovers exact solid axis-aligned rectangles, disconnected same-color rectangle components, per-color rectangles, rounded rectangles, pills, circles, ellipses, concentric ring cutouts, rectangle-with-circle compound cutouts, axis-aligned round-cap strokes, simple symmetric polyline strokes, triangles, upright pentagons, upright stars, and transformed quadrilaterals, and otherwise falls back to faithful contours or color segments. Each vectorize run writes an initial `scene_graph.json` artifact that mirrors the chosen construction, including the first simple repetition group for disconnected same-color rectangles. Editable smoke now gates path/node counts plus full primitive, group, stroke, and cutout recovery for the current Golden seed. |
| M4 Topology, Negative Space, and Layer Reasoning | M4b foundations seeded; M4a occlusion slice pending | Evaluation reports now include actual visible connected-component and hole counts computed from the rendered candidate alpha mask, so ring/cutout fixtures can be checked beyond pixel parity. SceneGraph ring and compound-path nodes record basic cutout metadata, vectorized SceneGraphs expose simple SVG paint-order layer metadata, and `morphea analyze region-graph` now emits a deterministic `RegionGraph` with positive regions, negative holes/cutouts, relationships, and packaging decisions. |
| M5 Strokes, Repetition, and Lettering Groups | Started | Centerline stroke fixtures and editable stroke recovery exist for narrow clean cases. Same-color repeated rectangle groups now carry an initial instance-candidate hypothesis with prototype, count, uniform-size, and uniform-spacing metadata. |
| M6 AI Proposal Layer | Prepared | The shared schema now includes a versioned `AiProposalBundle` with provider metadata, proposal types, provenance source, validated optional confidence, targets, artifacts, and metadata. `morphea ai validate-proposals` validates provider bundle artifacts, `research/python/empty_proposal_provider.py` proves the Python-to-Rust file boundary without model execution, and `morphea eval --ai-proposals` imports proposal bundles as report-only rejected evidence. No AI execution is enabled yet. |

## Implemented Artifacts

- Rust workspace:
  - `crates/morphea-core`
  - `crates/morphea-cli`
- Python research placeholder:
  - `research/python`
- Fixture root:
  - `fixtures/golden`
- CLI commands:
  - `morphea fixtures generate`
  - `morphea eval`
  - `morphea eval smoke`
  - `morphea analyze`
  - `morphea analyze region-graph`
  - `morphea analyze smoke`
  - `morphea vectorize`
  - `morphea vectorize smoke`
  - `morphea version`
- Shared initial data types:
  - `FixtureManifest`
  - `GroundTruth`
  - `ExpectedMetrics`
  - `EvaluationReport`
  - `LayerMaskBundle`
  - `RegionGraph`
  - `SceneGraph`
  - `CorrectionOperation`
  - `ExportProfile`
  - `AiProposalBundle`

## Self-Answered Implementation Questions

### Should M0 include real fixture generation?

Yes, but only minimally. The CLI skeleton alone would satisfy part of M0, but M1 depends on committed Golden fixtures. Implementing a tiny M1a generator immediately reduces drift between schema design and real artifacts.

### Should the first generator live in Python or Rust?

For this first pass, Rust is used. The reason is practical: `resvg` is already pinned for the evaluator, so the generator can render deterministic PNGs without adding a Python dependency stack. Python remains reserved for later research generation and AI proposal experiments.

### Should Golden PNGs be committed now?

Yes. The first committed fixtures are small and directly support regression testing. The current Golden set contains ten primitive fixtures, two centerline-stroke fixtures, one two-color mark fixture, and one same-color repeated-block fixture. Larger generated matrices should remain reproducible but uncommitted until promoted to Golden fixtures.

Current status update: fixture manifests now validate artifact file extensions,
positive raster dimensions, and unique raster sizes before artifact existence
checks.

Current status update: fixture manifests now also validate each `ArtifactRef`
extension against its `ArtifactKind`, so SVG, PNG, and JSON artifacts cannot be
misdeclared silently.

Current status update: fixture discovery now rejects duplicate `fixture_id`
values before smoke commands write per-fixture outputs, preventing ambiguous
reports and accidental artifact overwrite.

Current status update: `layer-cutout-circle-in-square` has been promoted from
old workspace reference material into a valid `region_graph_basic` Golden
fixture. The target fixture uses current `manifest.json`, `ground_truth.json`,
and `expected_metrics.json` files; old `fixture.json` metadata was not imported.

### Should expected metric values be numeric now?

Only for self-render gates. The generated `expected_metrics.json` files use strict `0.0` thresholds for `pixel_error`, `edge_error`, and `local_max_error` because the fixture raster is rendered from `source.svg`. Structural and editability thresholds remain `null` until M1/M3 produce real baseline measurements.

Current status update: fixture loading now validates ExpectedMetrics gate values
and rejects non-finite or negative gate values before evaluation runs.

Current status update: fixture loading now validates GroundTruth references and
rejects duplicate shape IDs, duplicate group IDs, and group children that
reference unknown shapes.

### Should `morphea eval` fail expected metric gates now?

Not yet. M0 validates fixture metadata and emits a schema-valid report. Gate enforcement belongs to M1b once render comparison and metric values exist.

Current status update: render comparison and report-level pass/fail fields exist. Self-render visual gates are enforced. Gates with missing actual or expected values are skipped.

### Should the first LayerMaskBundle segment exact RGBA colors or color families?

Use both, but at different levels. The bundle preserves exact RGBA palette entries as evidence because antialiasing and alpha coverage matter. Segment masks are grouped by dominant color family with a small RGB tolerance so clean high-quality shapes do not fragment into many antialias-only components.

### Should Golden fixtures include visible masks now?

Yes. They are cheap for single-shape primitive fixtures and unlock M2's visible segment IoU acceptance criterion. Amodal masks and stroke centerlines remain deferred until those fixture families exist.

### Should raster analysis have its own smoke command?

Yes. `eval smoke` protects renderer parity, but it does not prove that the raster evidence layer still segments fixtures in a reviewable way. `analyze smoke` runs the LayerMaskBundle pass over every Golden fixture, writes per-fixture masks and overlays, and gates on best visible segment IoU. The first threshold is `0.99`, which leaves room for antialias-boundary mismatch while still catching obvious segmentation regressions.

### Should artifact risk be a separate overlay?

Yes. Artifact risk is not the same thing as a segment. The first version marks partial-alpha coverage and visible pixels that do not fit any dominant color-family seed. That makes antialiasing, palette misses, and potential compression/noise boundaries visible without forcing the vectorizer to treat them as real geometry.

### Should correction operations be typed immediately?

Yes. A string operation name is enough for serialization, but not enough for reproducible graph edits. The initial `CorrectionOperation` schema now has typed operation kinds and typed targets so split, merge, zap-like deletion, palette reassignment, layer reorder, grouping, primitive override, and uncertainty annotation can share one operation log.

### Should the first vectorizer be a contour baseline?

Yes. It is not the target quality bar, but it creates a deterministic lower bound: visible-alpha mask to filled SVG path, with boundary stitching, collinear-point simplification, path/node counting, and renderer verification against the input raster. Later primitive recovery, centerline strokes, cutouts, and editable export profiles can beat this baseline using the same render/eval harness.

### Should the contour baseline expose editability metrics?

Yes. The first contour output is deliberately faithful but node-heavy. Reporting `path_count` and `node_count` immediately gives later primitive recovery a measurable editability target instead of treating visual render parity as enough.

### Should fixture evaluation include the baseline vectorizer now?

Yes, behind an explicit `--baseline-vectorize` flag. The default `eval` path still protects source self-render parity and enforces existing fixture gates except `baseline_vectorize` gates. Baseline mode writes vectorized SVG artifacts, reports render/editability metrics, and enforces only `baseline_vectorize` gates.

### Should multiple traced contours export as separate paths?

No for the first single-fill baseline. Multiple contours from the same visible mask should be emitted as one compound path with `fill-rule="evenodd"`. This preserves holes and cutouts, as shown by `primitive-ring-cutout`, and keeps the baseline faithful enough for later topology tests.

### Should editable primitive recovery start with rectangles?

Yes. Exact solid axis-aligned rectangles are the lowest-risk primitive recovery case: they are easy to prove from a mask bounding box, render exactly for clean fixtures, and establish the faithful-vs-editable profile split without introducing curve fitting yet. Rotated rectangles, rounded rectangles, circles, ellipses, arcs, and stars remain later candidate families.

### Should circle and ellipse recovery follow rectangles?

Yes. Clean circle and ellipse fixtures are high-value editability wins: they replace hundreds of contour nodes with one SVG primitive while preserving render parity on high-quality inputs. The current detector accepts only axis-aligned filled ellipses whose alpha mask matches an ellipse closely enough; ambiguous shapes fall back to faithful contours.

### Should vectorization have its own smoke command?

Yes. `eval smoke --baseline-vectorize` protects the faithful baseline through `EvaluationReport`, while `vectorize smoke` exercises the public vectorization command surface and supports profile-specific checks such as `--profile editable`. This keeps CLI regressions visible separately from core report generation.

### Should polygon recovery accept every low-node approximation?

No. The current editable polygon recovery accepts only simple single-contour masks that simplify to three to five points within the render gate. This recovers the triangle and transformed quadrilateral fixtures, but leaves the current pentagon fixture on the faithful fallback because the first approximation exceeded the pixel-error gate. That is preferable to shipping a cleaner but visibly worse edit primitive.

### Should rounded-rectangle radius inference use edge runs or area?

Use area for the first clean-fixture implementation. Edge-run inference underestimates the radius because antialiasing makes the first visible row wider than the mathematical top edge. Area-based inference uses the missing corner area, keeps rounded rectangle and pill fixtures below the editable smoke pixel gate, and still falls back when the shape is not a convincing rounded rectangle.

### Should rings be represented as compound paths?

Yes. Ring-like cutouts are an early negative-space case, so a single compound path with `fill-rule="evenodd"` is a better editable representation than two unrelated contours or a path explosion. The first implementation is intentionally narrow: two contour loops, near-circular loop bounds, near-identical centers, and a mask-verification gate before emitting a concentric ring primitive.

### Should five- and ten-point polygons be emitted from RDP alone?

No. A quick implementation pass showed that RDP can reduce the pentagon and star fixtures to plausible editable polygons, but those candidates failed the renderer smoke gate (`pixel_error > 0.001`). The current polygon recovery therefore remains limited to the already passing triangle and transformed quadrilateral cases, with a stricter mask-verification guard. Higher-order polygons need line/corner fitting or renderer-verified candidate selection before they become editable outputs.

### Should stroke fixtures be committed before stroke recovery exists?

Yes. Centerline strokes are a strategic differentiator, and the evaluation harness should expose current behavior before the stroke vectorizer exists. The first stroke fixtures intentionally pass visual gates through the existing filled-contour fallback, while ground truth marks them as `centerline_stroke` so future work can measure whether Morphea recovers editable stroke width, caps, joins, and centerlines instead of merely matching pixels.

### Should long capsule shapes become strokes automatically?

Only when the shape is highly elongated and rounded enough to be a stroke-like capsule. The first editable stroke recovery handles axis-aligned round-cap strokes by converting long capsules into `<path fill="none" stroke=... stroke-linecap="round">`. Normal pills stay rounded rectangles because their aspect ratio is too low; ambiguous capsule/logo pills should remain shapes until grouping or user constraints provide better evidence.

### Should faithful vectorization remain alpha-only?

No. Alpha-only tracing is acceptable for single-color fixtures, but it cannot represent even simple logos with multiple flat colors. The faithful baseline now preserves the old alpha-mask path for single-color inputs and switches to per-color masks when more than one opaque palette seed exists. The editable profile uses the same color-segment fallback for multi-color inputs until per-segment primitive fitting and layer reasoning are implemented.

### Should multi-color editable output try primitives per segment?

Yes, but only when a segment can be proven locally. The first multi-color editable pass recovers exact axis-aligned rectangles from individual color masks, so the two-color block mark exports as two `<rect>` elements instead of two generic paths. Non-rectangular or ambiguous color segments still fall back to faithful color paths until the segment-level candidate scorer can verify more primitive families.

### Should multi-shape Golden fixtures have per-shape masks immediately?

Yes. A multi-color fixture without visible masks can prove rendering but not segmentation quality. The generator now renders one `masks/visible_shape_*.png` artifact per simple multi-shape body, and `analyze smoke` verifies the two-color block mark with `max_visible_iou = 1.0`.

### Should vectorize emit a SceneGraph before full layer reasoning exists?

Yes. The first graph is intentionally shallow: it records the construction selected by the current baseline, such as path, rectangle, rounded rectangle, stroke, ring, polygon, circle, ellipse, or color-segment shape nodes. It is still useful because downstream reports, review tooling, and future correction operations can inspect what the vectorizer thought it emitted instead of inferring that only from SVG syntax. Later M4/M5 work should enrich the same artifact with groups, layer order, cutouts, instances, lettering groups, and accepted/rejected candidates.

### Should topology metrics be computed from rendered candidates?

Yes. Pixel parity alone cannot prove that a ring, counter, or cutout survived as the intended topology. The first topology metric pass computes visible connected components and transparent holes from the rendered candidate alpha mask. This deliberately measures the actual evaluated output, not only ground truth, and lets future gates compare `connected_components_actual` and `holes_actual` against fixture topology. It is still a topology smoke check, not full layer reasoning: foreground/background alternatives, same-color ambiguity, latent gaps, and amodal hidden shapes remain later M4 work.

### Should Golden fixtures gate topology immediately?

Yes, for the simple topology values already present in ground truth. The generator now writes blocking `connected_components_actual` and `holes_actual` gates for both normal topology evaluation and `baseline_vectorize`. This turns rings and future counter/cutout fixtures into real regression tests instead of passive report fields.

### Should `vectorize smoke` report primitive recovery now?

Yes. Render and topology gates can pass while the SVG remains too generic. `vectorize smoke` now compares expected primitive kinds from fixture metadata against recovered SceneGraph node kinds and reports a multiset-based `primitive_recovery` score per fixture. The default minimum is `0.0` so current unsupported families remain visible without blocking all progress; `--min-primitive-recovery` can be raised when a fixture subset becomes structurally reliable. `centerline_stroke` ground-truth labels intentionally match `stroke` SceneGraph nodes because the recovered SVG primitive is the editable stroke representation.

### Should four-point polygons become rotated rectangles?

Only when the geometry is convincingly orthogonal. The first transformed-primitive classification keeps the SVG as a polygon for compatibility, but marks a four-point SceneGraph node as `rotated_rectangle` when all adjacent edge pairs are nearly perpendicular. This improves structural reporting for the rotated-rectangle fixture without pretending that arbitrary quadrilaterals are rectangles.

### Should the first polyline stroke recovery be narrow?

Yes. The current polyline stroke detector is deliberately limited to a symmetric V-shaped, round-cap, round-join stroke candidate and verifies the candidate against the alpha mask before accepting it. This moves the `stroke-polyline-round-join` fixture from a 1064-node filled outline fallback to a 3-node editable stroke while keeping broader skeletonization and arbitrary stroke graphs for later M5 work.

### Should upright pentagons have a dedicated candidate?

Yes, but only as a narrow verified primitive family. RDP alone did not recover the clean pentagon fixture within the existing acceptance gate. The current detector proposes an upright regular-ish pentagon from the visible bounding box, then accepts it only if the candidate mask matches the alpha evidence. This moves `primitive-pentagon-solid` from a 708-node fallback path to a 5-node editable polygon with zero render error.

### Should upright stars have a dedicated candidate?

Yes, for the clean Golden family. RDP produced a visually plausible but gate-failing star, so the editable profile now proposes the known upright ten-point star geometry from the visible bounding box and accepts it only after mask verification. This moves `primitive-star-solid` from a 940-node fallback path to a 10-node `star` SceneGraph primitive with zero render error in the editable smoke run.

### Should editable smoke gate primitive recovery by default?

Yes. The current Golden corpus now reaches full primitive recovery in the editable profile, so `vectorize smoke --profile editable` should fail if a fixture silently falls back to a generic path. Faithful smoke remains report-only for primitive recovery because the faithful profile is intentionally allowed to trace pixels without semantic primitives.

### Should vectorize smoke check all committed raster sizes?

Yes. Golden fixtures include both `512x512` and `256x256` inputs, and early quality work should not accidentally validate only the first raster. `vectorize smoke` now runs every declared fixture input and writes separate per-input reports, so the high-quality 512 path and the smaller 256 path can regress independently.

### Should pixel-error gates scale by fixture resolution?

Yes, for smoke-level gates. The default `max_pixel_error` remains a `512x512` reference threshold, but `vectorize smoke` scales it by the longest input side. This keeps the 512 source bar strict while avoiding false failures where an otherwise equivalent 256 render has the same boundary disagreement spread over fewer pixels.

### Should edge error be tolerant to one-pixel boundary shifts?

Yes. Raw gradient-image absolute error is too brittle for antialias and contour-boundary disagreement, while pixel and local-max metrics already catch visible color differences. `edge_error` now uses a symmetric edge-miss score with a one-pixel matching radius: nearby edges match, but missing or extra edge structure remains penalized.

### Should analyze smoke check all committed raster sizes?

Yes. Raster evidence is the first review/debug layer for segmentation, so it needs the same `512x512` and `256x256` smoke coverage as vectorization. `analyze smoke` now runs every declared fixture input and scales committed visible ground-truth masks to the analyzed input size for IoU checks.

### Should analyze IoU gates scale by fixture resolution?

Yes, for smoke-level gates. The default `min_visible_iou` remains the `512x512` reference threshold. Smaller committed inputs report and use a slightly lower per-input threshold so antialias quantization in `256x256` masks is visible in reports without blocking the same bar used for high-quality sources.

### Should same-color repeated blocks become a Golden fixture before grouping exists?

Yes. Same-color disconnected components are an important bridge toward M5 repetition and grouping, but they also expose immediate M2/M3 behavior: raster analysis may naturally produce one palette segment for all blue blocks, while editable vectorization should still recover three separate rectangles instead of one generic contour. The current analyzer compares same-color segment masks against both individual visible masks and their union, so reviewable segmentation can pass without pretending that grouping or symbol-instance recovery is finished.

### Should repeated same-color rectangles create a SceneGraph group immediately?

Yes, narrowly. The SVG export should remain plain rectangles for compatibility, but the SceneGraph can already preserve useful structure by attaching the recovered rectangles to a `same_color_repetition` group. This does not claim full symbol detection, spacing inference, or instancing; it simply keeps a reviewable grouping hypothesis available for later M5 scoring and correction operations.

Current status update: same-color repeated rectangle groups now also record a narrow instance hypothesis when the rectangles share size and uniform spacing. The group metadata includes `instance_candidate`, `prototype_node`, `instance_count`, `uniform_size`, `uniform_spacing`, and `spacing_dx`/`spacing_dy` when applicable. This is still not SVG `<symbol>` emission; it is structured evidence for later symbol/instance export and review.

Current status update: generated SceneGraph artifacts are validated before CLI
write-out. Validation now rejects duplicate node IDs, duplicate group IDs,
unknown group children, and unknown node `parent_group` references.

### Should grouping quality enter smoke reports now?

Yes. Grouping is a core editability goal, and the first repetition fixture has unambiguous group truth. `vectorize smoke` now reports `group_recovery` separately from `primitive_recovery`; editable smoke defaults to requiring full group recovery, while faithful smoke reports the metric without blocking because the faithful profile is allowed to avoid semantic grouping.

### Should stroke recovery have its own smoke metric?

Yes. `primitive_recovery` already treats `centerline_stroke` ground truth as matching recovered `stroke` nodes, but strokes are strategically important enough to deserve a separate report field. `vectorize smoke` now reports `stroke_recovery` from centerline-stroke ground truth against recovered SceneGraph stroke nodes. Editable smoke requires full stroke recovery by default; faithful smoke reports it without blocking because the faithful contour profile may intentionally export filled outlines.

Current status update: editable stroke SceneGraph nodes also record basic stroke metadata where available, including point count, stroke width, and round caps/joins. This is intentionally not yet a full centerline-distance or stroke-width-error metric; it gives later M5 scoring a stable place to read recovered stroke properties.

### Should cutout recovery have its own smoke metric?

Yes. Topology gates can prove that a rendered SVG still has a hole, but they do not prove that Morphea represented the hole as an editable cutout/compound construction. `vectorize smoke` now reports `cutout_recovery` from ground-truth hole count against recovered SceneGraph `cutout_count` metadata. Editable smoke requires full cutout recovery by default; faithful smoke reports it without blocking because a contour profile may preserve visible topology without semantic cutout metadata.

### Should vectorize smoke gate topology directly?

Yes. `eval --baseline-vectorize` already enforces topology gates through `expected_metrics.json`, but `vectorize smoke` is the public vectorization command path and should not silently pass if a candidate loses a component or hole. It now requires rendered connected-component and hole counts to match fixture ground truth for every Golden input, while still reporting separate `cutout_recovery` for editable negative-space construction quality.

### Should editable smoke gate path and node counts directly?

Yes. `path_count` and `node_count` were already reported, but M3 requires clean high-quality inputs to avoid path explosion, not merely describe it. `vectorize smoke --profile editable` now defaults to `max_path_count = 16` and `max_node_count = 64`, while faithful smoke keeps those counts report-only because the faithful contour profile is allowed to preserve pixels with many nodes.

### Should the SceneGraph carry an explicit editability cost now?

Yes, as a simple first scoring hook. Public vectorization outputs now annotate `SceneGraph.metadata` with `path_count`, `node_count`, `editability_cost`, and `editability_cost_model`. The current cost is intentionally simple: `node_count + 4 * path_count`. It is not the final candidate scorer, but it gives later renderer-verified primitive candidates, correction operations, and review tooling a stable machine-readable place to compare faithful but node-heavy constructions against editable ones.

### Should SceneGraph nodes expose layer order before full layer reasoning?

Yes. Full M4 layer reconstruction still requires foreground/background alternatives, occlusion hypotheses, cutouts, and rejected alternatives. The first useful step is simpler: public vectorization outputs now annotate `SceneGraph.metadata.layer_ordering = "svg_paint_order"` and each node with `layer_index` plus `z_order` following emitted SVG order. This gives review tools and later correction operations a stable ordering field without pretending that hidden or amodal layers have been inferred.

### Should LayerMaskBundle expose antialias ratios directly?

Yes. Raw `uncertain_pixels` and `artifact_risk_pixels` are useful, but reviewers and later scorers should not have to infer coverage severity by hand. `ImageEvidence.antialias` now reports opaque visible pixels, partial-alpha pixels, partial-alpha ratio, and artifact-risk ratio against visible pixels. `analyze smoke` also surfaces the ratio fields in its fixture summary so coverage regressions are visible without opening every bundle. This keeps M2's "effective raster evidence" explicit before low-resolution or noisy-input heuristics are added.

### Should the first CorrectionOperation entries be automatic annotations?

Yes. M2 needs a correction-operation log before UI or repair tools exist, but early entries should not mutate segmentation. The analyzer now emits an `annotate_uncertainty` operation when partial-alpha or palette-unassigned artifact-risk pixels are present, and `analyze smoke` reports the operation count per fixture input. This gives review tools and later automated repair a stable operation-log entry for boundary uncertainty without pretending that a split, merge, zap, or palette reassignment has already been chosen.

### Should palette assignment be a separate overlay from segment colors?

Yes. `segments-overlay.png` is a reviewer-friendly index view, while `palette-assignment.png` shows which visible pixels were normalized onto accepted palette seeds and which visible pixels remain unassigned artifact-risk evidence. The same assignment is also recorded in `ImageEvidence.palette_assignment` as assigned/unassigned visible pixel counts plus an assigned-visible ratio, so later gates, palette constraints, and AI proposal scoring do not need to parse review PNGs. Keeping both views prevents palette debugging from depending on arbitrary overlay colors and prepares the M2 path for user-supplied palette constraints.

Current status update: `analyze smoke` now reports `palette_assigned_visible_ratio`, `palette_unassigned_visible_pixels`, and `palette_assignment_passed` per fixture input. The default gate requires at least `0.98` assigned visible pixels, which is strict for high-quality Golden fixtures while allowing small antialias/tolerance misses on slanted and curved edges.

### Should the AI proposal boundary exist before any model provider?

Yes. M6 should not start by adding a model runtime. The first implementation step is a versioned, optional interchange object that Python providers can eventually write and the Rust core can validate. `AiProposalBundle` now records provider identity, proposal type, provenance source, confidence, targets, artifacts, and metadata. This keeps the deterministic core runnable without AI while preventing the Python/Rust boundary from becoming ad hoc later.

Current status update: `morphea ai validate-proposals <bundle.json>` now reads
and validates `AiProposalBundle` artifacts and prints a machine-readable summary.
This gives Python research providers a concrete CLI target without making AI
execution part of deterministic smoke tests.

Current status update: `research/python/empty_proposal_provider.py` now emits a
valid empty proposal bundle that the Rust CLI can validate. This proves the
file-based provider boundary before adding model dependencies.

Current status update: `morphea eval --ai-proposals <bundle.json>` now imports a
validated proposal bundle into `EvaluationReport.ai_proposal_metrics`. Proposals
are counted as rejected report-only evidence until renderer-verified scoring can
accept or reject them for a specific reconstruction.

### Does the salvaged region-graph roadmap replace M0-M7?

No. `docs/region-graph-reconstruction-roadmap.md` is a salvaged reference for
M4/M7-aligned evidence work. The `morphea2` M0-M7 milestone sequence remains the
implementation authority. RegionGraph work should enter through current schemas,
Golden fixtures, `analyze`, and renderer-verified vectorization gates rather
than by porting the old Python CLI or old metadata shape.

## Next Implementation Steps

1. Harden the existing GitHub Actions smoke workflow as the authoritative CI path; add generated-sample or perf tiers only after the current Golden gates stay cheap and stable.
2. M4a early occlusion slice (risk-first): add one circle-behind-rectangle Golden fixture with amodal-mask and layer-order ground truth, and reconstruct it as a full circle plus a rectangle in correct z-order, renderer-verified, with the visible-remainder fallback when amodal confidence is low. Do this before widening M3 primitive families or M5 groups, to de-risk the core amodal bet on one case (region-first lesson: technically green primitives are worthless if the scene does not reconstruct).
3. Integrate RegionGraph evidence into eval/vectorize reports so topology and packaging decisions are visible in normal artifacts before adding a separate benchmark command; this supports M4.
4. Expand the Golden corpus toward the 36-fixture RFC target with safe raw-media promotions (hexagon/polygon, background-ignore, repeated dots, and lettering-like cases) after the occlusion slice proves the layer path.
5. Keep real model integration out of the core until the current `AiProposalBundle` boundary has concrete ablation inputs.
