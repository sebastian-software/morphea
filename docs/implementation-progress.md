# Implementation Progress

Date: 2026-06-22
Status: Active

This document records implementation progress against [Implementation Milestones](implementation-milestones.md). It captures decisions made during implementation when they are too small for an ADR but important for continuation.

## Current Milestone Status

| Milestone | Status | Evidence |
| --- | --- | --- |
| M0 Repository and Runtime Foundation | Implemented seed, still evolving | Rust workspace, CLI skeleton, shared schemas, fixture validation, deterministic fixture drift checks, empty and populated `EvaluationReport` paths, runtime contracts, tests, and the GitHub Actions smoke workflow exist. |
| M1a Fixture generator and schemas | Active seed | `morphea fixtures generate` creates 221 Golden fixture bundles with SVG, PNGs, per-shape visible masks where applicable, ground truth, and expected metrics, including forty-six centerline-stroke fixtures across horizontal, vertical, short, wide, diagonal, upward, offset, horizontal and vertical semicircle arc, quadrant quarter arc, round-join polyline, miter-join polyline, mirrored step/C polyline, checkmark variants, and one expected freeform fallback case, topology gates, a two-color mark fixture, horizontal, vertical, and grid same-color repeated block, dot, and ellipse fixtures, horizontal, vertical, and grid repeated triangle, hexagon, and star fixtures, horizontal and vertical repeated pentagon fixtures, nonuniform repeated-block, repeated-ellipse, repeated-triangle, repeated-hexagon, repeated-pentagon, and repeated-star fixtures, symmetric, offset, three-shape, circle-overlap, ellipse-overlap, T-overlap, and L/step/zigzag/U/C/stair orthogonal polygon-overlap ambiguity fixtures, horizontal, vertical, uneven-split, three-source, four-source, vertical-three-source, tiled, and grid abutting export-equivalence fixtures, lettering-like pseudo-word, lettering-counter, icon/wordmark, synthetic segment-logotype, synthetic icon/wordmark logo, synthetic mixed icon/wordmark logo, synthetic counter-rich icon/wordmark logo, synthetic multicolor icon/wordmark logo, synthetic icon/curved-wordmark logo, synthetic multicolor wordmark, synthetic tricolor wordmark, synthetic contrast wordmark, synthetic variable-spacing wordmark, synthetic rounded-counter wordmark, synthetic polygon-counter wordmark, synthetic ellipse-counter wordmark, synthetic mixed-counter wordmark, synthetic cross-counter wordmark, synthetic star-counter wordmark, synthetic lobe-bridge wordmark, synthetic slot-counter wordmark, synthetic stacked wordmark, synthetic accent wordmark, synthetic multi-accent wordmark, synthetic mixed-accent wordmark, curved synthetic wordmark, mixed-component synthetic wordmark, slanted synthetic wordmark, and tapered synthetic wordmark fixtures, white and dark configured-background ignore fixtures, a real-white-shape background distinction fixture, simple linear/radial-gradient, linear-gradient-with-foreground-shape, soft-shadow, transparency, and raster-unsuitable island material fixtures, centered/offset circle plus centered ellipse, single-rectangle/rounded-rectangle/line/cross/double-rectangle, and mixed ellipse/rectangle `region_graph_basic` compound-path cutout fixtures, centered/offset/small foreground-circle-over-rectangle, centered/offset foreground-ellipse-over-rectangle, foreground/offset/rotated foreground-rectangle-over-rectangle, foreground-diamond-over-rectangle, foreground/offset-foreground-triangle-over-rectangle, foreground/offset-foreground-pentagon-over-rectangle, foreground/offset-foreground-hexagon-over-rectangle, foreground/offset-foreground-star-over-rectangle, scalene/left-scalene/right-scalene/skew/trapezoid/narrow-quadrilateral/irregular/wide-irregular/notched foreground-polygon-over-rectangle layer fixtures, foreground-circle/ellipse/rectangle/triangle/pentagon/star-over-ellipse, and foreground-circle/ellipse/rectangle/triangle/pentagon/star-over-circle layer fixtures, circle, ellipse, rectangle, and polygon low-resolution/noisy/blurred/palette-reduced/JPEG-compressed degradation fixtures with extra `64x64` and `128x128` inputs, a hexagon polygon fixture, and six circle/ellipse occlusion fixtures with amodal mask ground truth. |
| M1b Evaluation harness | Active seed | `eval` renders `source.svg` with `resvg`, compares it against fixture rasters, reports pixel/local max/tolerant-edge error, topology actuals, emits gate results, includes deterministic `RegionGraph` summary metadata, and can emit rendered-source, heatmap, edge-diff, and `region_graph.json` artifacts. `eval smoke` is green on the committed Golden set and writes a stable `batch_report.json` beside per-fixture reports. `eval --baseline-vectorize` records current vectorizer render/editability/topology metrics and enforces baseline-specific render/editability/topology gates. |
| M2 Raster evidence and LayerMaskBundle baseline | Active seed | `analyze` emits exact palette evidence, dominant color-family segments, antialias/coverage evidence, palette-assignment evidence, configured-background ignore evidence, simple deferred-material evidence for smooth gradient-like, soft-shadow-like, transparency-heavy, and raster-unsuitable island regions, segment/background/palette-assignment/ignored-background/uncertainty/artifact-risk/deferred-material overlays, reviewable uncertainty correction operations, and visible segment IoU when fixture ground truth is provided. Single-input analysis supports `--normalize-raster logo`, which runs the Rust-core logo normalizer, writes `normalized-input.png`, analyzes the effective input without downscaling, and records input/effective-input/normalizer provenance in LayerMaskBundle metadata. Logo-normalization uses stable RGB nearest-seed assignment plus conservative OKLab-near palette-candidate merging, and reports remapped-pixel, denoised-pixel, and antialias-boundary ratios in addition to counts, palette candidates, background evidence, and color-distance provenance. Configured white/dark backgrounds are ignored only when the fixture manifest supplies a background hint; the real-white-shape fixture keeps white pixels as foreground geometry. `analyze smoke` runs the pass across every committed Golden fixture input with best-visible-IoU and palette-assignment gates for normal fixtures plus deferred-material gates for material fixtures, writes `batch_report.json`, and is green on the current set. |
| M3 Baseline Shape Vectorizer | Active seed, editable smoke green | `vectorize` emits a deterministic faithful contour SVG from visible-alpha masks or per-color masks and reports path/node counts plus render, topology, primitive-recovery, group-recovery, lettering-group-recovery, instance-recovery, stroke-recovery, stroke-detail-recovery, stroke-fallback-recovery, symmetry, cutout-recovery, amodal-recovery, layer-order-recovery, same-color-ambiguity recovery, same-color split-candidate recovery, export-equivalence recovery, and SVG compatibility metrics against the input raster. The single-input command now supports `--normalize-raster logo`, which runs a Rust-core logo normalizer before vectorization, writes `normalized-input.png`, compares against that effective input, records normalization provenance, and applies conservative 0.5px contour simplification for logo-normalized color segments. `vectorize logo-smoke` applies that normalized vectorization path to committed generated logo rasters and blocks on normalized render, edge, path-count, node-count, and compatibility gates while keeping raw-input comparison diagnostic; the current default gate is `max_node_count = 8000`, with observed maximum `7876` nodes and `13` paths on the 10-logo corpus. Logo-smoke reports now include per-case `logo_structure` and batch `structure_summary` fields from the emitted SceneGraph; the current generated-logo corpus has 0 path-only cases, 10 `logo_path_segments` cases, 10 icon/lettering candidate cases, 4 primitive/group cases, 403 generic path nodes, and 27 rectangle nodes. `--profile editable` currently recovers exact solid axis-aligned rectangles, disconnected same-color rectangle, circle, ellipse, and polygon components, per-color rectangles, rounded rectangles, pills, circles, ellipses, concentric ring cutouts, rectangle-with-circle/ellipse/rounded-rectangle/line/cross/single- or multi-rectangle/mixed-shape compound cutouts, centered, offset, and small foreground-circle-over-rectangle, foreground-ellipse-over-rectangle, foreground-rectangle-over-rectangle, centered and offset foreground-triangle-over-rectangle, foreground-diamond-over-rectangle, centered and offset foreground-pentagon-over-rectangle, centered and offset foreground-hexagon-over-rectangle, centered and offset foreground-star-over-rectangle, and scalene/left-scalene/right-scalene/skew/trapezoid/narrow-quadrilateral/irregular/wide-irregular/notched foreground-polygon-over-rectangle layer reconstruction with an amodal base rectangle, foreground-circle-, foreground-rectangle-, and foreground-triangle-over-ellipse layer reconstruction with an amodal base ellipse, foreground-circle-, foreground-ellipse-, foreground-rectangle-, foreground-triangle-, foreground-pentagon-, and foreground-star-over-circle layer reconstruction with an amodal base circle, same-color overlap visible-union fallback with ambiguity metadata plus report-only verified two- and three-primitive split candidates for orthogonal rectangle, circle, ellipse, and all six bridge-separated orthogonal polygon overlap masks, lettering-counter compound components, horizontal and vertical axis-aligned round-cap and butt-cap strokes, diagonal round-cap and butt-cap strokes, clean horizontal/vertical semicircle and quadrant quarter arc strokes, narrow round-join and miter-join polyline stroke templates, unsupported freeform centerline-stroke fallback as a filled outline with warning metadata, simple rectangular linear/radial gradient material reconstruction, linear-gradient foreground rectangle/circle/ellipse layer reconstruction including separated same-color foreground components and non-white foreground fills, uniform-alpha rectangle/rounded-rectangle transparency reconstruction, simple radial-alpha ellipse shadow reconstruction with foreground shape recovery, triangles, upright pentagons, upright hexagons, upright stars, transformed quadrilaterals, configured-background clean white and dark backdrop cases, circle/ellipse-behind-rectangle occlusion layer cases plus circle/ellipse foreground occluder combinations over circle and ellipse bases, and otherwise falls back to faithful contours, color segments, deferred-material placeholders, or visible-remainder occlusion output with uncertainty metadata. Each vectorize run writes `scene_graph.json` and `region_graph.json` artifacts that mirror the chosen construction and input-region evidence, including simple repetition groups, instance-candidate metadata, SVG `<symbol>/<use>` instance export for disconnected same-color rectangles, circles, and ellipses when size and spacing are uniform in a line or 2D grid plus polygon instances for supported line repetitions, and negative instance-candidate metadata when equal-size repeated components are not uniformly spaced. Editable smoke now gates path/node counts plus full primitive, group, lettering-group, instance, stroke, stroke-detail, stroke-fallback, symmetry, cutout, amodal, layer-order, same-color-ambiguity, same-color split-candidate, export-equivalence, and compatibility recovery for the current Golden seed and persists a batch-level report. |
| M4 Topology, Negative Space, and Layer Reasoning | M4a implemented; M4b foundations seeded | Evaluation reports now include actual visible connected-component and hole counts computed from the rendered candidate alpha mask, so ring/cutout fixtures can be checked beyond pixel parity. SceneGraph ring and compound-path nodes record basic cutout metadata, vectorized SceneGraphs expose simple SVG paint-order layer metadata, `morphea analyze region-graph` emits a deterministic `RegionGraph` with positive regions, negative holes/cutouts, relationships, and packaging decisions, and normal eval/vectorize reports now carry RegionGraph evidence. Centered and offset circle-cutout fixtures plus centered ellipse-, single-rectangle-, rounded-rectangle-, line-, cross-, double-rectangle-, and mixed ellipse/rectangle-cutout fixtures gate compound-path topology beyond one symmetric circle case. The first M4a occlusion slice reconstructs a full hidden circle plus foreground rectangle in correct z-order, gates amodal-mask IoU and layer order in editable smoke, and keeps a visible-remainder fallback path with uncertainty metadata for lower-confidence occlusion hints. The first M4b foreground/background slices recognize centered and offset colored foreground circles, centered and offset foreground ellipses, centered, offset, and rotated foreground rectangles, centered foreground diamond polygons, and centered/offset foreground triangle plus pentagon/hexagon/star polygon cases that visually cut into a base rectangle, reject the compound-cutout alternative, export a full amodal rectangle below the foreground primitive, and gate primitive, amodal-mask, and layer-order recovery. The ellipse-base and circle-base foreground slices recognize circle, ellipse, rectangle, triangle, pentagon, and star foreground layers that visually cut into rounded base primitives, reject the compound-ellipse-cutout alternative, export a full amodal ellipse or circle below the foreground primitive, and gate primitive, amodal-mask, construction-decision, and layer-order recovery. The occlusion slices now cover circle/ellipse bases under rectangle, circle, and ellipse foreground occluders where renderer-verified evidence supports a full amodal base plus correct z-order. The same-color ambiguity slices promote symmetric, offset, three-shape, and T-shaped same-color overlapping-rectangle marks plus same-color overlapping circle, ellipse, and orthogonal polygon marks, deliberately gating visible-union fallback metadata instead of silently guessing a split into hidden source shapes; orthogonal two-rectangle, three-rectangle, circle, ellipse, and all six scale-stable bridge-separated orthogonal polygon overlap cases now report and gate expected verified split candidates with primitive-fit, positive-overlap, single-component, render-equivalence, and family-specific evidence labels while keeping visible-union export. The export-equivalence slices promote horizontal, vertical, uneven-split, three-source, four-source, vertical-three-source, tiled, and grid abutting same-color source rectangles whose rasters have no visible split and now gate the preferred single visible-union rectangle export with a dedicated `export_equivalence_recovery` metric. Vectorize reports now surface node- and group-level `construction_decisions` for selected constructions, rejected alternatives, and report-only candidates, and `vectorize smoke` aggregates them into a batch `construction_summary`. |
| M5 Strokes, Repetition, and Lettering Groups | Started | The centerline-stroke Golden corpus now reaches forty-six fixtures: forty-five clean editable-stroke cases plus one expected unsupported freeform fallback case. Editable stroke recovery stays green for the currently supported straight-line, clean horizontal/vertical semicircle arc, quadrant quarter arc, narrow round-join polyline, and narrow miter-join polyline template cases, including mirrored step and C orientations. Stroke fixture truth is derived from the fixture SVG path and records source-size `stroke_width`, `linecap`, `linejoin` where applicable, `point_count`, and `centerline_points`; editable smoke gates scaled `stroke_detail_recovery` plus reports max/average centerline distance in addition to stroke presence. Expected unsupported centerline strokes opt out of the normal stroke/detail contract and instead gate `stroke_fallback_recovery`, requiring a filled-outline fallback with `editability_fallback`, `fallback_kind`, and `fallback_reason` metadata. Stroke truth now also marks vertical- and horizontal-reflection symmetry candidates when the source centerline is symmetric, and editable smoke gates `symmetry_recovery` against recovered SceneGraph `symmetry_candidate`, `symmetry_kind`, `symmetry_axis_x` or `symmetry_axis_y`, and `symmetry_point_pairs` metadata for the current symmetric V, inverted-V, U, inverted-U, C/mirrored-C, horizontal semicircle arc, and vertical side-arc fixtures. L, step, mirrored-step, zigzag, checkmark, and quarter-arc fixtures still gate template recovery without claiming general skeletonization. Same-color repeated rectangle, circle, ellipse, and polygon groups now carry an instance-candidate hypothesis with prototype, count, uniform-size, uniform-spacing, `spacing_kind`, and `svg_symbol_use_instances` export metadata plus `symbol_element = true`; editable SVG emits `<defs><symbol>` plus `<use>` for horizontal, vertical, and grid uniform repeated blocks, dots, ellipses, triangles, hexagons, and stars, plus horizontal and vertical pentagon repetitions, while `vectorize smoke --profile editable` gates `instance_recovery` for both positive and negative repetition expectations. The nonuniform repeated-block, repeated-ellipse, repeated-triangle, repeated-hexagon, repeated-pentagon, and repeated-star fixtures keep the `same_color_repetition` group but expect `instance_candidate = false`, proving that nonuniform spacing does not become a reusable instance silently across convex and concave polygon families. The first lettering-like pseudo-word fixture is grouped without OCR as a baseline-aligned `lettering_like_group` hypothesis while preserving rectangle geometry, the first lettering-counter fixture keeps a compound-path counter glyph inside the lettering group, and the first icon/wordmark fixture separates an `icon_group` from a lettering group in the SceneGraph. The synthetic logo fixtures now gate segmented, curved, multicolor icon/wordmark, icon curved-wordmark, multicolor wordmark, tricolor wordmark, accent, multi-accent, mixed-accent, contrast, variable-spacing, rounded-counter, polygon-counter, ellipse-counter, mixed-counter, cross-counter, star-counter, lobe-bridge, slot-counter, stacked, and mixed-component logotype/wordmark grouping: rectangle-stem/bar logotypes and rectangle icon/wordmark logos recover `lettering_like_group` hypotheses with `lettering_group_kind = "segmented_logotype"`, mixed icon/wordmark logos separate the icon color into `icon_group` and the wordmark color into `lettering_group_kind = "mixed_component_logotype"`, the counter-rich icon/wordmark logo preserves two compound-counter glyphs, rounded/ellipse components, tapered geometry, and nonuniform gap metadata, the multicolor icon/wordmark logo separates one icon color into `icon_group` and two wordmark color families into independent mixed-component `lettering_like_group`s, the icon curved-wordmark logo separates the icon into `icon_group` and the wordmark into `lettering_group_kind = "curved_logotype"`, the multicolor wordmark separates two foreground color families into independent mixed-component `lettering_like_group`s, the tricolor wordmark separates three foreground color families into independent mixed-component `lettering_like_group`s with nonuniform spacing metadata, the accent wordmark preserves one small above-baseline marker inside a mixed-component `lettering_like_group` with `accent_component_count`, `baseline_component_count`, and `accented_baseline_group` metadata, the multi-accent wordmark preserves two small above-baseline dot markers in the same group with `accent_component_count = 2`, the mixed-accent wordmark preserves one dot marker plus one polygonal above-baseline marker in the same group with `accent_component_count = 2`, the contrast wordmark preserves heavier stroke-contrast-like component widths, rounded terminals, two counters, tapered polygons, and nonuniform gap metadata as one mixed-component `lettering_like_group`, the variable-spacing wordmark preserves four distinct inter-glyph gaps with `gap_variation_count = 4` and `nonuniform_spacing = true`, the rounded-counter wordmark preserves a `compound_path` glyph with `negative_shape_hint = "rounded_rectangle"` inside the same mixed-component lettering group, the polygon-counter wordmark preserves a diamond-like `compound_path` counter with `negative_shape_hint = "polygon"` and `polygon_counter_count`, the ellipse-counter wordmark preserves an oval `compound_path` counter with `negative_shape_hint = "ellipse"` and `ellipse_counter_count`, the mixed-counter wordmark preserves rectangular and elliptical cutouts together as one `compound_path` counter with `negative_shape_hint = "mixed"` and `mixed_counter_count`, the cross-counter wordmark preserves a cross-shaped `compound_path` counter with `negative_shape_hint = "cross"` and `cross_counter_count`, the star-counter wordmark preserves a non-convex ten-point `compound_path` counter with `negative_shape_hint = "polygon"`, `cutout_point_count = 10`, and `star_counter_count`, the lobe-bridge wordmark preserves a stroke-contrast-like `compound_shape` glyph with `selected_construction = "lobe_bridge"`, `lobe_bridge_component_count`, and `stroke_contrast_component_count`, the slot-counter wordmark preserves two line-like rectangular counters as `compound_path` glyphs with `negative_shape_hint = "line"`, the stacked wordmark splits one same-color two-line mark into two mixed-component `lettering_like_group`s with separate baselines, curved wordmarks preserve rounded-rectangle, ellipse, and compound-counter glyph components with `lettering_group_kind = "curved_logotype"`, and mixed wordmarks preserve rectangle, polygon, rounded-rectangle, ellipse, compound-counter, slanted quadrilateral, and tapered quadrilateral glyph components with `lettering_group_kind = "mixed_component_logotype"` plus `diagonal_component_count` and `tapered_component_count` metadata; all keep `ocr_text: null`. Editable smoke now reports and gates `lettering_group_recovery` for `lettering_like_group` and `icon_group` truth separately from generic group recovery, including expected `lettering_group_kind` and `nonuniform_spacing` metadata where declared by fixture truth. |
| M6 AI Proposal Layer | Provider execution seeded | The shared schema now includes a versioned `AiProposalBundle` with provider metadata, proposal types, provenance source, validated optional confidence, targets, artifacts, and metadata. `morphea ai validate-proposals` validates provider bundle artifacts, `morphea ai run-provider` executes opt-in Python proposal providers and validates their emitted bundles, `research/python/empty_proposal_provider.py` proves the Python-to-Rust execution boundary without model runtime, and `research/python/ablation_proposal_provider.py` emits concrete non-empty proposal bundles for the schema proposal types, optionally with candidate `vectorized_svg`, proposal `mask_raster`, and proposal `dense_feature_map` artifacts. `morphea eval --ai-proposals` imports proposal bundles into `ai_ablation` metadata with per-proposal decisions and deterministic-only versus deterministic-plus-AI metrics. Proposals without candidate geometry are rejected with structured render/topology/editability/target-geometry scoring snapshots. Candidate SVG proposals are rendered with `resvg`, structurally counted through `usvg`, checked against the active metric gates, and counted as accepted, rejected, or harmful. No real model runtime is enabled yet; provider execution remains explicit and outside deterministic smoke gates. |
| M7 Robustness, Deferred Materials, and Product Surface | Started | The first M7a slices add low-resolution, palette-reduced, JPEG-compressed, noisy, and blurred Golden fixtures with extra `64x64` and `128x128` inputs while keeping clean `512x512` and `256x256` variants. Degradation smoke gates keep clean fixtures strict but use review-oriented IoU, palette, and vector pixel-error thresholds for degraded inputs, and editable vectorization falls back to alpha geometry when compression, noise, or blur fragments color or edge evidence into many seeds. The generated-logo robustness slice commits 10 fictional AI-generated bank, trade, and salon logo PNG inputs under `fixtures/generated/ai-logos`; `vectorize logo-smoke` normalizes them with the Rust-core logo normalizer, persists per-case reports and `batch_report.json`, gates normalized pixel error, edge error, path count, node count, and SVG compatibility, stores raw-input render comparison as diagnostic evidence, now keeps the same corpus under an 8k node budget through conservative logo-contour simplification, exposes structure-summary fields so product-surface reports can distinguish render-green path-only output from primitive/group recovery, groups logo-normalized generic color-family path output as `logo_path_segments`, and emits conservative generated-logo `icon_group` plus `lettering_like_group` candidates for all 10 cases while keeping OCR and font recovery out of scope. The first M7b slices detect simple linear-gradient, radial-gradient, soft-shadow, transparency-heavy, and raster-unsuitable island regions during raster analysis, emit `material_regions` entries with `strategy = "defer_material"` or `strategy = "raster_fallback"`, write deferred-material overlays, gate the material fixtures in `analyze smoke`, reconstruct high-coverage rectangular linear/radial gradients as SVG gradient material nodes, reconstruct a linear-gradient base plus solid foreground rectangle/circle/ellipse, separated same-color foreground components, and non-white foreground fills as layered editable material output, reconstruct uniform-alpha rectangle/rounded-rectangle transparency as SVG material nodes, reconstruct simple radial-alpha ellipse shadows with foreground shape recovery in editable vectorization, and keep explicit `deferred_material` placeholder shapes for raster-unsuitable material inputs instead of color-segment path explosions. The first M7c slices make `fixtures check` write a stable fixture-drift report, make `eval smoke`, `analyze smoke`, and `vectorize smoke` persist stable machine-readable `batch_report.json` artifacts with top-level fixture/input counts, per-family pass/fail/skip, per-case failed-gate lists, timing, SVG compatibility, construction-decision, amodal, layer-order, lettering, stroke-detail, stroke-fallback, same-color-ambiguity, export-equivalence, compatibility-sample, and demo-gallery summaries for CI/API-style consumers, add `morphea test deterministic` as a bundled deterministic test mode over the authoritative fixture/qualitative/eval/analyze/vectorize gates with a top-level qualitative release-gate summary, mirrored smoke phase counts, mirrored vectorize compatibility-sample and demo-gallery summaries, and a linked `deterministic_test_report.html` phase overview, make `vectorize smoke` block and summarize basic SVG compatibility regressions such as a missing SVG root, raster embeds, external file/URL references, scripts, style elements, live text elements, animation elements, filter effects, clipping/mask elements, pattern elements, inline event handlers, or `foreignObject` with deterministic issue counts and offending values where available, write `index.html` as a vectorize smoke review entry point, write `compatibility_sample.html` for manual SVG compatibility checks, write `demo_gallery.html` as a curated input-raster versus generated-SVG product-through gallery with core smoke metrics, failed gates, selected construction names, and report links, and expose `morphea demo html` as the product-through shorthand for that editable HTML artifact set. `vectorize smoke` now runs the linear/radial gradient, gradient-with-foreground-shape, uniform transparency, soft-shadow material, and unsupported stroke-fallback fixtures through normal render, structure, layer-order, and compatibility gates while still skipping raster-unsuitable material fixtures until that material reconstruction has its own gates. |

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
  - `morphea fixtures check`
  - `morphea fixtures qualitative-check`
  - `morphea eval`
  - `morphea eval smoke`
  - `morphea analyze`
  - `morphea analyze region-graph`
  - `morphea analyze smoke`
  - `morphea vectorize`
  - `morphea vectorize smoke`
  - `morphea demo html`
  - `morphea test deterministic`
  - `morphea ai run-provider`
  - `morphea ai validate-proposals`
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

Yes. The committed fixtures are small and directly support regression testing. The current Golden set contains eleven primitive fixtures, forty-six centerline-stroke fixtures, one two-color mark fixture, twenty-six same-color repetition fixtures, twelve same-color overlap ambiguity fixtures, eight abutting export-equivalence fixtures, three lettering/grouping fixtures, two configured-background ignore fixtures, one real-white-shape background fixture, ten material fixtures, nine region-graph cutout fixtures, twenty-six foreground-over-rectangle layer fixtures, six foreground-over-ellipse layer fixtures, six foreground-over-circle layer fixtures, twenty degradation fixtures, and six occlusion fixtures. Larger generated matrices should remain reproducible but uncommitted until promoted to Golden fixtures.

Current status update: `fixtures/qualitative/manifest.json` now defines the
real-world qualitative review set contract, and `morphea fixtures
qualitative-check` validates source/license/permission metadata for approved
samples while reporting `ready_for_release_gate = false` until at least one
approved sample with existing artifacts is curated. This prepares the blocking
real-world qualitative gate without committing unreviewed third-party media.

### Should background-ignore be promoted now?

Yes. A single clean white-backdrop circle fixture is narrow enough to gate safely while proving the background path end to end. The fixture manifest carries `background: "#ffffff"`; the generator renders the source with a white backdrop but keeps the visible masks foreground-only. `eval`, `analyze`, and `vectorize` all parse the same manifest hint during smoke runs, treat matching background pixels as non-shape evidence, and keep render metrics comparable by compositing candidate SVG output over the configured backdrop where needed. The baseline-vectorize `local_max_error` gate is fixture-specific for this background case because composited RGB comparison amplifies one-pixel antialias differences compared with transparent RGBA comparison; average pixel error, edge error, path count, node count, and topology gates remain tight.

The second configured-background fixture, `background-ignore-dark-ellipse`, proves the same path on a dark backdrop and a different primitive. Background alpha recovery now ignores color channels where foreground and background are too close to be reliable, so dark-backdrop antialias pixels do not become separate opaque color seeds. Its baseline-vectorize `local_max_error` gate is also fixture-specific for the same composited-RGB boundary reason.

The `background-real-white-rectangle-layer` fixture proves the inverse boundary:
white pixels are real foreground geometry when the manifest does not declare a
white background to ignore. It uses a white base rectangle with a blue foreground
circle and gates the same amodal rectangle-under-circle reconstruction as the
foreground-layer fixtures, so background handling cannot globally discard white
shape pixels.

### Should deferred materials enter before material reconstruction?

Yes, narrowly. The `material-linear-gradient-deferred`,
`material-radial-gradient-deferred`, `material-soft-shadow-deferred`,
`material-transparency-deferred`, and `material-raster-island-deferred`
fixtures prove the first M7b paths without claiming broad shadow, transparency,
or texture reconstruction. `analyze` now records a `material_regions` entry when
a smooth multi-color region looks linear-gradient-like or radial-gradient-like,
a dark high-partial-alpha region looks shadow-like, a large region is
transparency-heavy, or a high-entropy island should be kept as raster fallback,
emits a deferred-material overlay, and adds a review operation explaining why
the region should not be treated as normal path geometry. Editable vectorization
now reuses that material evidence to reconstruct high-coverage rectangular
linear/radial gradients as SVG gradient material nodes with sampled stops,
reconstructs uniform-alpha rectangle/rounded-rectangle transparency as SVG
material nodes with opacity metadata, and reconstructs the simple soft-shadow
fixture as a radial-alpha shadow ellipse below a foreground rounded rectangle.
Each selected material construction records construction metadata and rejects
the deferred-placeholder alternative. Raster-unsuitable material still exports a
single `deferred_material` placeholder shape so it does not explode into
hundreds of color segments. These fixtures have source-render and topology
gates, `analyze smoke` requires deferred-material evidence for them, and
`vectorize smoke` now runs the linear/radial gradient, uniform transparency, and
soft-shadow material fixtures through normal render, structure, layer-order, and
compatibility gates. The `material-linear-gradient-foreground-rectangle`,
`material-linear-gradient-foreground-circle`,
`material-linear-gradient-foreground-ellipse`, and
`material-linear-gradient-foreground-two-circles` fixtures plus
`material-linear-gradient-foreground-colored-circle` now prove a first
material-aware layer family: `analyze` still reports gradient material evidence,
while editable vectorization exports the gradient base plus solid foreground
rectangle/circle/ellipse shapes, including separated same-color foreground
components and non-white foreground fills, as separate SceneGraph layers. Raster-unsuitable material fixtures
remain skipped by vectorize smoke until their own material reconstruction has
blocking gates.

### Should lettering-like grouping enter before OCR or text reconstruction?

Yes, narrowly. The first `lettering-pseudo-word-bars` fixture is deliberately a pseudo-word made from simple filled rectangles, not text. Editable vectorization preserves the rectangles and emits a `lettering_like_group` SceneGraph hypothesis when components are baseline-aligned, horizontally ordered, and non-uniform enough to avoid being treated as a repetition instance. The group records baseline and spacing evidence plus `ocr_text: null`, so it improves M5 grouping without claiming recognized text.

### Should icon/wordmark separation enter as a second lettering slice?

Yes, narrowly. The `lettering-icon-wordmark-bars` fixture adds one colored circle icon plus a same-color pseudo-word. The editable multi-color path now decomposes each color family into primitive components where possible, emits an `icon_group` for the circle candidate, and emits a separate `lettering_like_group` for the baseline-aligned wordmark rectangles. This is still a grouping hypothesis, not brand/text recognition.

### Should lettering counters enter before OCR?

Yes, narrowly. The `lettering-counter-bars` fixture adds one compound-path pseudo-glyph with a circular counter plus four rectangle pseudo-glyph components. Editable vectorization keeps the counter as a `compound_path` with `cutout_count = 1`, groups it with the surrounding rectangles as a `lettering_like_group`, and gates both topology holes and cutout recovery without claiming text recognition or font reconstruction.

### Should synthetic logotypes be gated as wordmark groups?

Yes, narrowly. The synthetic `logotype-*` and `logo-*-icon-wordmark`
fixtures now keep their primitive rectangle geometry but no longer treat
multi-stem/multi-bar wordmarks as generic same-color repetition. Editable
vectorization classifies compact, non-uniform, horizontally extended rectangle
sets with multiple vertical stems and horizontal bars as
`lettering_like_group` with `lettering_group_kind = "segmented_logotype"` and
`ocr_text: null`. Curved and mixed-component synthetic wordmarks use the same
grouping contract while preserving rounded-rectangle, ellipse, polygon,
compound-counter, slanted, tapered, counter-rich icon-wordmark, multicolor
icon-wordmark, icon curved-wordmark, multicolor wordmark, tricolor wordmark,
accent wordmark, multi-accent wordmark, mixed-accent wordmark, contrast
wordmark, variable-spacing wordmark, rounded-counter wordmark, polygon-counter
wordmark, ellipse-counter wordmark, mixed-counter wordmark, cross-counter wordmark, star-counter wordmark, lobe-bridge wordmark, slot-counter wordmark, stacked wordmark, and
mixed icon-wordmark primitive geometry.
The Golden truth for these fixtures now expects the wordmark and icon groups.
The full editable smoke now gates 86 expected lettering/icon groups across 62
inputs with full recovery, including the mixed-component, slanted, tapered,
mixed icon-wordmark, counter-rich icon-wordmark, multicolor icon-wordmark, icon
curved-wordmark, multicolor wordmark, tricolor wordmark, accent wordmark,
multi-accent wordmark, mixed-accent wordmark, contrast wordmark,
variable-spacing wordmark, rounded-counter wordmark, polygon-counter wordmark,
ellipse-counter wordmark, mixed-counter wordmark, cross-counter wordmark, star-counter wordmark, lobe-bridge wordmark, slot-counter wordmark, and stacked wordmark
fixtures.

### Should offset cutouts enter as a second region-graph cutout slice?

Yes, narrowly. The `layer-cutout-offset-circle-in-rectangle` fixture keeps the same rectangle-with-circle-cutout construction family but moves the negative region away from the center and changes the outer bounds. It verifies that RegionGraph evidence, topology gates, and editable compound-path recovery are not hard-coded to the original centered square fixture.

### Should cutout topology generalize beyond circles now?

Yes, narrowly. The `layer-cutout-ellipse-in-rectangle` fixture keeps the same
single-color compound-path family but changes the negative region from a circle
to an axis-aligned ellipse. Editable vectorization now preserves `rx` and `ry`
in the even-odd path and SceneGraph metadata, so the cutout topology path is no
longer hard-coded to circular holes.

### Should rectangular cutouts enter as a topology/counter slice?

Yes, narrowly. The `layer-cutout-rectangle-in-rectangle` fixture adds a clean
enclosed rectangular negative region, matching the rectangular-counter family
called out in the region-graph roadmap. Editable vectorization now detects one
fully enclosed rectangular off-component inside a filled rectangle, verifies the
candidate against the mask, and emits an even-odd compound path with
`negative_shape_hint = "rectangle"` plus `cutout_x`, `cutout_y`, `cutout_width`,
and `cutout_height` metadata. This expands negative-space reconstruction without
claiming arbitrary multi-hole or open-cutout support.

### Should rounded-rectangle counters enter as a negative-shape slice?

Yes, narrowly. The `layer-cutout-rounded-rectangle-in-rectangle` fixture adds a
single fully enclosed rounded-rectangle counter inside one filled rectangle.
Editable vectorization accepts it only when the enclosed off-component fits a
rounded rectangle, does not touch the outer rectangle border, and the
reconstructed even-odd compound path verifies against the mask. The SceneGraph
records `negative_shape_hint = "rounded_rectangle"`, `cutout_count = 1`,
rounded-corner radius metadata, and `background_overlay_cutout` as the rejected
alternative. This broadens negative-shape hints without claiming freeform or
open-cutout reconstruction.

### Should line and cross counters enter as negative-shape slices?

Yes, as a small RGR4 batch. The `layer-cutout-line-in-rectangle` fixture keeps a
thin knocked-out rectangle packaged as an even-odd compound path, but the
RegionGraph and SceneGraph report it as `negative_shape_hint = "line"` instead
of losing the cutout-stroke semantics. The `layer-cutout-cross-in-rectangle`
fixture adds a single enclosed orthogonal cross counter. Editable vectorization
accepts the cross only when the enclosed off-component has a plausible
horizontal and vertical full-span bar, reconstructs a 12-point orthogonal
subpath, and verifies the compound path against the mask. Both fixtures keep
`background_overlay_cutout` as the rejected alternative and do not claim open
cutout or arbitrary freeform negative-region recovery.

### Should multiple rectangular counters enter as the next topology slice?

Yes, narrowly. The `layer-cutout-double-rectangles-in-rectangle` fixture adds
two fully enclosed rectangular negative regions inside one filled rectangle.
Editable vectorization now accepts one to four rectangular off-components only
when each off-component fits a rectangle, none touches the outer rectangle
border, and the reconstructed even-odd compound path verifies against the mask.
The SceneGraph records `cutout_count` plus a `cutouts` metadata array while
keeping `background_overlay_cutout` as the rejected alternative. This improves
counter recovery without claiming arbitrary multi-hole, mixed-shape, or open
cutout reconstruction.

Current status update: fixture manifests now validate artifact file extensions,
positive raster dimensions, and unique raster sizes before artifact existence
checks.

### Should mixed-shape counters enter as the next topology slice?

Yes, narrowly. The `layer-cutout-ellipse-and-rectangle-in-rectangle` fixture
combines one enclosed ellipse counter and one enclosed rectangle counter inside
one filled rectangle. Editable vectorization accepts a mixed cutout family only
when each enclosed off-component independently fits an ellipse or rectangle, the
family contains at least one of each shape, and the reconstructed even-odd
compound path verifies against the mask. The SceneGraph records
`negative_shape_hint = "mixed"`, `cutout_count`, a typed `cutouts` metadata
array, and `background_overlay_cutout` as the rejected alternative. This
improves counter composition without claiming arbitrary mixed-shape or open
cutout reconstruction.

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

### Should butt-cap line strokes enter as editable strokes now?

Yes, narrowly. The `stroke-line-butt-cap` fixture covers the clean case where a
straight centerline stroke rasterizes as a long rectangle. Editable vectorization
only treats exact rectangles as butt-cap strokes when the longer side is at
least six times the shorter side; ordinary rectangle fixtures and logo blocks
remain rectangles.

### Should vertical axis-aligned strokes enter the Golden set now?

Yes. `stroke-line-vertical-butt-cap` and `stroke-line-vertical-round-cap` verify
the same narrow stroke reconstruction in the orthogonal orientation. They do not
expand the detector to arbitrary skeletons; they make sure the existing
axis-aligned cap logic is regression-tested for both horizontal and vertical
clean line strokes.

### Should diagonal single-line strokes enter before general skeletonization?

Yes, narrowly. The `stroke-line-diagonal-round-cap` and
`stroke-line-diagonal-butt-cap` fixtures verify single clean diagonal
centerline strokes without claiming arbitrary stroke graph extraction. Editable
vectorization tests renderer-verifiable 45-degree line candidates with
linecap-specific masks against the alpha mask and only accepts them when the
mismatch is low; broader skeletonization, curved joins, and variable-width
strokes remain later M5 work.

### Should the stroke fixture target be filled with safe line variants now?

Yes. That safe-line batch brought the Golden corpus to twenty centerline-stroke
fixtures by adding short and wide horizontal/vertical lines plus upward, offset,
and wider 45-degree diagonal variants; the later round-join polyline batch
expanded the corpus to twenty-four, the U/C round-join batch expanded it to
twenty-seven, the checkmark batch expanded it to twenty-eight, and the first
miter-join batch now expands it to thirty. The generator derives stroke truth
from the SVG path and stroke attributes, so each variant gates its own
centerline, width, cap, and join metadata. This deliberately stays within
renderer-verified straight-line and narrow round-/miter-join polyline recovery
paths; variable-width, broader curved, and signature-like strokes remain later
M5 work.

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

Yes. The first polyline stroke detector was deliberately limited to a symmetric
V-shaped, round-cap, round-join stroke candidate and verified the candidate
against the alpha mask before accepting it. The recovered SceneGraph stroke
records `symmetry_candidate = true`, `symmetry_kind = "vertical_reflection"`,
`symmetry_axis_x`, and `symmetry_point_pairs`, so the symmetry evidence is
machine-readable without claiming general reflection detection. Current status
update: stroke fixture truth now derives vertical- and horizontal-reflection
symmetry from the source centerline, and `vectorize smoke --profile editable`
gates `symmetry_recovery` for the current symmetric V, inverted-V, U,
inverted-U, C, horizontal semicircle arc, and vertical side-arc fixtures. This
keeps symmetry evidence measurable while broader skeletonization and arbitrary
stroke graphs remain later M5 work.

### Should non-symmetric round-join polylines enter before skeletonization?

Yes, narrowly. The `stroke-polyline-inverted-round-join`,
`stroke-polyline-l-round-join`, `stroke-polyline-step-round-join`,
`stroke-polyline-mirrored-step-round-join`,
`stroke-polyline-zigzag-round-join`, and
`stroke-polyline-mirrored-c-round-join` fixtures extend the same clean
round-cap/round-join centerline-stroke contract without claiming arbitrary
stroke graph extraction. Editable vectorization now scores a small set of
known polyline templates against the alpha mask, refines the width around the
best coarse candidate, and keeps the normal render, primitive, stroke, and
stroke-detail gates blocking. The round-/miter-join polyline batches brought the
editable stroke corpus to forty-one supported centerline-stroke fixtures before
the quarter-arc batch extended the curved-stroke family, including U-shaped,
inverted-U-shaped, C-shaped, mirrored-C-shaped, step, mirrored-step, and
checkmark round-join polylines plus L-shaped, step, mirrored-step, U-shaped,
C-shaped, mirrored-C-shaped, and inverted-U-shaped miter-join polylines;
variable-width, broader curved, and signature-like strokes remain later M5 work.

### Should miter-join polylines enter before skeletonization?

Yes, narrowly. The `stroke-polyline-l-miter-join`,
`stroke-polyline-step-miter-join`,
`stroke-polyline-mirrored-step-miter-join`,
`stroke-polyline-u-miter-join`, `stroke-polyline-c-miter-join`,
`stroke-polyline-mirrored-c-miter-join`, and
`stroke-polyline-inverted-u-miter-join` fixtures extend the existing
template-scored polyline-stroke path to clean orthogonal
butt-cap/miter-join strokes. The detector still does not claim arbitrary stroke
graph extraction: it accepts only known axis-aligned templates, verifies the
candidate against the alpha mask, and requires flat open-cap raster evidence so
round-cap polylines are not silently re-labeled as miter strokes. The recovered
SVG and SceneGraph now carry `stroke-linecap = "butt"` and
`stroke-linejoin = "miter"` for those cases, and the normal render, primitive,
stroke, and stroke-detail gates remain blocking.

### Should curved arc strokes enter before general skeletonization?

Yes, narrowly. The `stroke-arc-semicircle-round-cap`,
`stroke-arc-inverted-semicircle-round-cap`,
`stroke-arc-left-semicircle-round-cap`, and
`stroke-arc-right-semicircle-round-cap` fixtures add clean horizontal and
vertical semicircle strokes without claiming arbitrary curve extraction.
Fixture truth samples the SVG arc into stable centerline points for the
existing stroke-detail metric, while editable vectorization exports a real SVG
`A` arc path and records `centerline_kind = "arc"` plus arc radius/direction
metadata. The horizontal arc fixtures keep vertical-reflection symmetry
evidence gated, and the vertical side arcs now gate horizontal-reflection
symmetry with `symmetry_axis_y`. The detector accepts only renderer-verified
round-cap semicircle candidates from alpha-mask evidence, so freeform curves,
variable-width strokes, and signature-like marks remain later M5 work. The
mirrored orthogonal polyline batch previously brought the Golden corpus to
forty-one centerline-stroke fixtures.

Current status update: the first quarter-arc stroke batch adds
`stroke-arc-quarter-upper-right-round-cap`,
`stroke-arc-quarter-upper-left-round-cap`,
`stroke-arc-quarter-lower-right-round-cap`, and
`stroke-arc-quarter-lower-left-round-cap`. The same editable arc export now
handles 90-degree quadrant arcs, records quadrant `arc_direction` metadata,
and keeps render, stroke, and centerline-detail gates blocking. The detector
still requires a renderer-verified round-cap circular-arc fit from the raster
mask; this is broader than semicircles but still not general skeletonization or
variable-width curve recovery. Analyze smoke keeps the normal strict stroke
segmentation gate at 512px and uses a narrow 256px-only Quarter-Arc allowance
for sparse curved antialiasing; the editable vectorize stroke-detail gate stays
blocking. The Golden corpus now contains forty-six
centerline-stroke fixtures: forty-five supported editable strokes plus the
expected freeform fallback fixture.

### Should unsupported freeform centerline strokes get a fallback gate now?

Yes. The `stroke-polyline-freeform-round-join-fallback` fixture records a
source centerline stroke but explicitly sets `expected_stroke_fallback = true`.
It is not counted by normal `stroke_recovery`, `stroke_detail_recovery`, or
`symmetry_recovery`; those gates remain strict for the forty-five supported
editable-stroke fixtures. Instead, editable smoke now gates
`stroke_fallback_recovery`: the recovered SceneGraph must expose a filled
outline fallback with `editability_fallback = true`, `fallback_kind =
"filled_contour"`, and a `fallback_reason`. This proves the low-confidence M5
path without claiming general skeletonization. Because a filled outline does not
preserve SVG stroke antialiasing exactly, this one fixture has a narrow
fixture-specific pixel-error allowance while render, topology, path-count,
node-count, compatibility, and fallback-warning gates remain blocking.

### Should upright pentagons have a dedicated candidate?

Yes, but only as a narrow verified primitive family. RDP alone did not recover the clean pentagon fixture within the existing acceptance gate. The current detector proposes an upright regular-ish pentagon from the visible bounding box, then accepts it only if the candidate mask matches the alpha evidence. This moves `primitive-pentagon-solid` from a 708-node fallback path to a 5-node editable polygon with zero render error.

### Should upright stars have a dedicated candidate?

Yes, for the clean Golden family. RDP produced a visually plausible but gate-failing star, so the editable profile now proposes the known upright ten-point star geometry from the visible bounding box and accepts it only after mask verification. This moves `primitive-star-solid` from a 940-node fallback path to a 10-node `star` SceneGraph primitive with zero render error in the editable smoke run.

### Should editable smoke gate primitive recovery by default?

Yes. The current Golden corpus now reaches full primitive recovery in the editable profile, so `vectorize smoke --profile editable` should fail if a fixture silently falls back to a generic path. Faithful smoke remains report-only for primitive recovery because the faithful profile is intentionally allowed to trace pixels without semantic primitives.

### Should vectorize smoke check all committed raster sizes?

Yes. Most Golden fixtures include both `512x512` and `256x256` inputs, and early quality work should not accidentally validate only the first raster. `vectorize smoke` now runs every declared fixture input and writes separate per-input reports, so the high-quality 512 path, the smaller 256 path, and any promoted degradation-tier inputs can regress independently.

### Should pixel-error gates scale by fixture resolution?

Yes, for smoke-level gates. The default `max_pixel_error` remains a `512x512` reference threshold, but `vectorize smoke` scales it by the longest input side. This keeps the 512 source bar strict while avoiding false failures where an otherwise equivalent 256 render has the same boundary disagreement spread over fewer pixels.

### Should edge error be tolerant to one-pixel boundary shifts?

Yes. Raw gradient-image absolute error is too brittle for antialias and contour-boundary disagreement, while pixel and local-max metrics already catch visible color differences. `edge_error` now uses a symmetric edge-miss score with a one-pixel matching radius: nearby edges match, but missing or extra edge structure remains penalized.

### Should analyze smoke check all committed raster sizes?

Yes. Raster evidence is the first review/debug layer for segmentation, so it needs the same declared-input smoke coverage as vectorization. `analyze smoke` now runs every declared fixture input and scales committed visible ground-truth masks to the analyzed input size for IoU checks.

### Should analyze IoU gates scale by fixture resolution?

Yes, for smoke-level gates. The default `min_visible_iou` remains the `512x512` reference threshold. Smaller committed inputs report and use a slightly lower per-input threshold so antialias quantization in `256x256` masks is visible in reports without blocking the same bar used for high-quality sources.

Current status update: the repeated same-color star fixtures use a narrow
fixture-specific `256x256` allowance for concave antialias boundary drift while
keeping the `512x512` gate strict. This exception is not family-wide and does
not weaken the same-color repetition export or instance gates.

### Should analyze palette-assignment gates scale by fixture resolution?

Yes, narrowly. The default `min_palette_assigned_ratio` remains the `512x512`
reference threshold, but smaller committed inputs use a slightly lower per-input
threshold. This keeps quantized antialias edges visible through
`palette_unassigned_visible_pixels`, `artifact_risk_ratio`, and correction
operations without making a cleanly segmented low-resolution or palette-reduced
fixture fail only because a handful of edge pixels miss the dominant palette
bucket.

### Should low-resolution degradation enter as a committed Golden slice now?

Yes, narrowly. The `degradation-lowres-circle` fixture keeps the clean
`512x512` and `256x256` inputs, then adds a declared `64x64` input to exercise
M7a without introducing blur, compression, or noise yet. Existing smoke scaling
handles the lower-resolution IoU and pixel-error thresholds, while editable
vectorization still has to recover a real circle primitive instead of treating
the degraded raster as a generic path.

### Should palette degradation enter as the next M7a slice?

Yes, narrowly. The `degradation-palette-circle` fixture keeps clean `512x512`
and `256x256` inputs, then adds a declared `input-palette-128.png` generated
from the same SVG with reduced RGB channel buckets. This exercises a simple
palette-degradation tier without broad noisy-image heuristics: analysis must
still segment the visible circle, and editable vectorization must keep recovering
a circle primitive on the degraded input.

### Should JPEG compression enter as an M7a slice now?

Yes, narrowly. The `degradation-compression-circle` fixture keeps clean
`512x512` and `256x256` inputs, then adds a declared
`input-compressed-128.png` generated by a deterministic JPEG roundtrip and saved
as PNG for the existing fixture loader. Compression can fragment one visible
object into many color-family seeds, so analyze smoke uses review-oriented
thresholds for degradation fixtures while still reporting IoU, unassigned
palette pixels, artifact-risk ratio, and correction operations. Editable
vectorization now treats high color-seed counts as degraded color evidence and
recovers the primitive from alpha geometry instead of exporting path noise.

### Should RGB noise enter as an M7a slice now?

Yes, narrowly. The `degradation-noise-circle` fixture keeps clean `512x512`
and `256x256` inputs, then adds a deterministic `input-noise-128.png` whose
visible RGB channels are perturbed while alpha stays intact. This covers the
noise half of the M7a blur/noise tier without introducing random generation or
photo-like ambiguity. Analyze smoke can still report review-oriented degraded
input metrics, and editable vectorization exercises the same alpha-geometry
fallback used when color evidence fragments into many seeds.

### Should blur enter as an M7a slice now?

Yes, narrowly. The `degradation-blur-circle` fixture keeps clean `512x512` and
`256x256` inputs, then adds a deterministic `input-blur-128.png` generated with
a one-pixel RGBA box blur. This covers the blur half of the M7a blur/noise tier
without introducing photo-like ambiguity or external image tooling. The degraded
input intentionally softens edge evidence, so the same review-oriented
degradation gates, including the degraded-input vector pixel-error gate, can
verify that analysis and vectorization recover the circle without turning the
soft edge into path noise.

Current status update: the degradation family now also includes
`degradation-lowres-ellipse`, `degradation-blur-ellipse`, and
`degradation-noise-ellipse`. This keeps the batch within the supported
axis-aligned ellipse primitive path while proving the degraded-raster gates are
not circle-only.

Current status update: `degradation-compression-ellipse` and
`degradation-palette-ellipse` now complete the first circle/ellipse degradation
parity batch across low-resolution, noisy, blurred, JPEG-compressed, and
palette-reduced inputs.

Current status update: `degradation-lowres-rectangle`,
`degradation-blur-rectangle`, and `degradation-noise-rectangle` add a
straight-edged primitive family to the degraded-raster batch, so M7a no longer
exercises only curved primitives.

Current status update: `degradation-compression-rectangle` and
`degradation-palette-rectangle` complete rectangle parity across the current
low-resolution, noisy, blurred, JPEG-compressed, and palette-reduced M7a tiers.
The 128px JPEG-compressed rectangle uses a fixture-specific analyze visible-IoU
threshold because block artifacts fragment the hard-edged rectangle into
multiple color segments; palette assignment and downstream render/editability
gates remain active.

Current status update: `degradation-lowres-polygon`,
`degradation-blur-polygon`, `degradation-noise-polygon`,
`degradation-compression-polygon`, and `degradation-palette-polygon` complete
polygon parity across the current low-resolution, noisy, blurred,
JPEG-compressed, and palette-reduced M7a tiers, so degraded diagonal polygon
edges now cover the same tier matrix as circles, ellipses, and rectangles. Like
the compressed rectangle, the 128px JPEG-compressed polygon uses a
fixture-specific analyze visible-IoU threshold because block artifacts fragment
hard diagonal edges, while palette assignment and downstream render/editability
gates remain active.

### Should same-color repeated blocks become a Golden fixture before grouping exists?

Yes. Same-color disconnected components are an important bridge toward M5 repetition and grouping, but they also expose immediate M2/M3 behavior: raster analysis may naturally produce one palette segment for all blue blocks, while editable vectorization should still recover three separate rectangles instead of one generic contour. The current analyzer compares same-color segment masks against both individual visible masks and their union, so reviewable segmentation can pass without pretending that grouping or symbol-instance recovery is finished.

### Should repeated same-color rectangles create a SceneGraph group immediately?

Yes, narrowly. The SceneGraph preserves useful structure by attaching the
recovered rectangles to a `same_color_repetition` group. The first implementation
kept plain rectangle SVG for compatibility and recorded only a grouping
hypothesis. Current status update: same-color repeated rectangle and circle
groups now also record a narrow instance hypothesis when the components share
size and uniform spacing, and editable SVG emits a `<defs><symbol>` prototype
plus `<use>` placements for those cases. The group metadata includes
`instance_candidate`, `prototype_node`, `instance_count`, `uniform_size`,
`uniform_spacing`, `spacing_dx`/`spacing_dy`, `export_strategy =
"svg_symbol_use_instances"`, `symbol_id`, and `symbol_element = true`. This is
still conservative symbol/instance export, not broad symbol detection.

Current status update: the first 2D repetition slice extends the same instance
contract from linear rows/columns to grid layouts for rectangles, circles, and
ellipses. `mark-same-color-repeat-blocks-grid`,
`mark-same-color-repeat-dots-grid`, and
`mark-same-color-repeat-ellipses-grid` gate `spacing_kind = "grid"`,
`grid_columns`, `grid_rows`, and SVG `<symbol>/<use>` export for the first
non-polygon grid families.

Current status update: the second 2D repetition slice extends grid instance
export to supported same-color polygon families. `mark-same-color-repeat-triangles-grid`,
`mark-same-color-repeat-hexagons-grid`, and
`mark-same-color-repeat-stars-grid` gate `spacing_kind = "grid"`,
`grid_columns`, `grid_rows`, and SVG `<symbol>/<use>` export across convex and
concave polygon prototypes while keeping nonuniform polygon repetitions as
negative instance-candidate coverage.

Current status update: same-color repeated ellipse groups now use the same
instance-candidate and SVG `<symbol>/<use>` export contract as repeated
rectangles and circles, but only after each disconnected component independently verifies as an
axis-aligned ellipse and at least one component is non-circular. The
`mark-same-color-repeat-ellipses` fixture gates primitive, group, and instance
recovery without expanding into arbitrary symbol detection. The
`mark-same-color-nonuniform-repeat-ellipses` fixture keeps the same component
recognition but expects `instance_candidate = false`, proving that unequal
ellipse spacing does not become a reusable symbol silently.

Current status update: same-color repeated triangle groups now use the same
instance-candidate and SVG `<symbol>/<use>` export contract after each
disconnected component verifies as a narrow upright polygon candidate. The
`mark-same-color-repeat-triangles` fixture gates polygon primitive recovery,
group recovery, instance recovery, topology, and SVG compatibility without
claiming broad arbitrary-symbol detection.

Current status update: same-color repeated hexagon groups reuse that polygon
component path after each component verifies through the existing upright
hexagon detector. The `mark-same-color-repeat-hexagons` fixture gates the same
primitive, group, instance, topology, and SVG compatibility contract beyond
triangles without adding broad arbitrary-symbol detection.

Current status update: same-color repeated pentagon groups reuse the same
polygon component path through the existing upright pentagon detector. The
`mark-same-color-repeat-pentagons` fixture keeps the M5 instance-export contract
green for another polygon family without adding broad arbitrary-symbol
detection.

Current status update: same-color repeated star groups reuse the same polygon
component path through the existing upright star detector. The
`mark-same-color-repeat-stars` fixture keeps instance export green for concave
polygon repetition without adding broad arbitrary-symbol detection.

### Should nonuniform same-color repetitions become instances?

No. The `mark-same-color-nonuniform-repeat-blocks`,
`mark-same-color-nonuniform-repeat-ellipses`,
`mark-same-color-nonuniform-repeat-triangles`,
`mark-same-color-nonuniform-repeat-hexagons`,
`mark-same-color-nonuniform-repeat-pentagons`, and
`mark-same-color-nonuniform-repeat-stars` fixtures cover same-colored,
equal-size shapes with unequal spacing. They should still recover as
`same_color_repetition` groups, but the ground truth marks
`expected_instance_candidate = false`, and editable vectorization must preserve
that distinction with `instance_candidate = false` instead of emitting SVG
`<symbol>/<use>` instances.

### Should vertical same-color repetitions gate instance recovery too?

Yes, narrowly. The `mark-same-color-repeat-blocks-vertical`,
`mark-same-color-repeat-dots-vertical`,
`mark-same-color-repeat-ellipses-vertical`,
`mark-same-color-repeat-triangles-vertical`,
`mark-same-color-repeat-hexagons-vertical`,
`mark-same-color-repeat-pentagons-vertical`, and
`mark-same-color-repeat-stars-vertical` fixtures use the same uniform repetition
contracts as their horizontal counterparts, but stack the components on the y
axis. Editable vectorization must keep the `same_color_repetition` group, emit
`<symbol>/<use>` instances, and record `spacing_dx = 0` plus positive
`spacing_dy`, proving that instance detection is not only a horizontal layout
heuristic for convex or concave polygons.

Current status update: generated SceneGraph artifacts are validated before CLI
write-out. Validation now rejects duplicate node IDs, duplicate group IDs,
unknown group children, and unknown node `parent_group` references.

### Should instance candidates have their own smoke metric?

Yes. `group_recovery` proves that a repetition group exists, but it does not
prove that Morphea identified the group as reusable instance-like structure.
`vectorize smoke` now reports `instance_recovery` for ground-truth
`same_color_repetition` groups against recovered SceneGraph groups that carry the
expected `instance_candidate` boolean. Editable smoke requires full instance
recovery by default; faithful smoke reports the metric without blocking because
the faithful profile can avoid semantic instance hypotheses.

### Should grouping quality enter smoke reports now?

Yes. Grouping is a core editability goal, and the first repetition fixture has unambiguous group truth. `vectorize smoke` now reports `group_recovery` separately from `primitive_recovery`; editable smoke defaults to requiring full group recovery, while faithful smoke reports the metric without blocking because the faithful profile is allowed to avoid semantic grouping.

### Should stroke recovery have its own smoke metric?

Yes. `primitive_recovery` already treats supported `centerline_stroke` ground truth as matching recovered `stroke` nodes, but strokes are strategically important enough to deserve separate report fields. `vectorize smoke` now reports `stroke_recovery` from supported centerline-stroke ground truth against recovered SceneGraph stroke nodes. Editable smoke requires full stroke recovery by default; faithful smoke reports it without blocking because the faithful contour profile may intentionally export filled outlines.

Current status update: editable stroke SceneGraph nodes also record stroke metadata where available, including centerline kind, point count, stroke width, round caps/joins, centerline points, arc radius/direction for clean semicircle and quarter arcs, and vertical- or horizontal-reflection symmetry when present. Stroke fixture truth now carries those expected details, and `vectorize smoke --profile editable` gates scaled `stroke_detail_recovery` plus `symmetry_recovery` while reporting max and average pointwise centerline distance. Expected unsupported centerline strokes are excluded from those supported-stroke gates and instead require `stroke_fallback_recovery`, which checks for a filled-outline fallback with explicit warning metadata.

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

Current status update: `morphea ai run-provider` now executes an explicit Python
proposal provider with Morphea's required `--input-id` and `--output` arguments,
forwards optional provider-specific arguments, and validates the emitted
`AiProposalBundle` before reporting success. This turns the Python provider
boundary into an executable opt-in command while keeping real model runtimes out
of the deterministic core and smoke gates.

Current status update: `morphea ai validate-proposals` and `morphea ai
run-provider` now distinguish bundle-level artifacts from per-proposal artifacts
in their machine-readable summaries. Provider smokes can see proposal artifact
kinds such as `mask_raster` without mistaking the bundle-level artifact count
for total evidence crossing the Python/Rust boundary.

Current status update: AI CLI summaries now include stable report headers:
`schema_version`, `kind`, `command`, `engine_version`, and CLI `producer`.
This makes `ai validate-proposals` and `ai run-provider` outputs consistent
with the other API-ready CI artifacts.

Current status update: `morphea ai run-provider` can also forward an optional
`--input <path>` argument to provider scripts. The example Python providers
accept it and reflect the path in bundle metadata, giving future providers a
stable file-access hook without overloading provider-specific arguments.

Current status update: `research/python/empty_proposal_provider.py` now emits a
valid empty proposal bundle that the Rust CLI can validate. This proves the
file-based provider boundary before adding model dependencies.

Current status update: `research/python/ablation_proposal_provider.py` now emits
a valid non-empty proposal bundle with one deterministic report-only hypothesis.
It defaults to grouping and can emit mask, primitive, layer, repair, or material
proposal types for schema/report coverage. This gives `morphea eval
--ai-proposals` concrete ablation inputs while keeping all imported proposals
rejected by the deterministic core until renderer-verified scoring exists.

Current status update: `morphea eval --ai-proposals <bundle.json>` now imports a
validated proposal bundle into `EvaluationReport.ai_proposal_metrics`. Proposals
are counted as rejected report-only evidence until renderer-verified scoring can
accept or reject them for a specific reconstruction.

Current status update: AI proposal imports now also write
`metadata.ai_proposal_decisions`, one entry per proposal, with the proposal ID,
type, source, confidence, target/artifact counts, rejected decision, and current
rejection reason. This keeps rejected proposals reviewable instead of only
reporting aggregate counts.

Current status update: AI proposal decision entries now also summarize their
own target and artifact kinds. Report consumers can distinguish mask-only,
candidate-SVG, and later primitive/material proposal evidence without reopening
the original provider bundle.

Current status update: AI proposal imports now also write
`metadata.ai_proposal_summary`, aggregating proposal types, proposal sources,
target kinds, and artifact kinds. This keeps M6/M7c report consumers from
walking every decision entry just to summarize which proposal families entered
an ablation run.

Current status update: `AiProposalBundle` validation now rejects duplicate
`proposal_id` values before provider artifacts enter reports. This keeps
`ai_proposal_decisions` and ablation accounting keyed by stable, unambiguous
proposal identities.

Current status update: `AiProposalBundle` validation now also reuses the shared
`ArtifactRef` kind/path extension contract for bundle-level and per-proposal
artifacts, so candidate SVGs and proposal bundles are rejected before reports
consume mismatched file formats.

Current status update: `ArtifactKind` now includes `mask_raster` PNG references
for proposal-carried masks, and `research/python/ablation_proposal_provider.py`
can attach one or more existing fixture mask artifacts via `--mask-artifact`.
This lets M6 ablations carry mask evidence across the Python/Rust boundary
without adding a model runtime or a new fixture family.

Current status update: `ArtifactKind` now also includes `dense_feature_map` JSON
references for proposal-carried dense feature evidence, and
`research/python/ablation_proposal_provider.py` can attach them via
`--feature-artifact`. This covers the M6 dense-feature interchange point as
validated report-only evidence without selecting a model feature format.

Current status update: AI proposal imports now score report-only rejection
criteria explicitly. Each rejected proposal records `proposal_effect =
"not_applied_report_only"` plus a `scoring` object with renderer-verified render
deltas, topology recovery deltas, editability-cost deltas, and target-geometry
verification status. The current deltas are zero because proposals are not
applied to reconstruction candidates yet; target-geometry verification rejects
proposals that do not provide candidate geometry artifacts. `ai_ablation`
metadata marks report-only rejection scoring as implemented, and proposals
without candidate geometry remain rejected instead of influencing deterministic
evaluation output.

Current status update: Candidate SVG proposal scoring now exists without adding
model execution. When a proposal carries a `vectorized_svg` artifact, `eval
--ai-proposals` resolves it relative to the proposal bundle, renders it with
`resvg`, counts path/node editability through the `usvg` tree, evaluates it
against the same active metric gates, and records the proposal as accepted,
rejected, or harmful. Acceptance also requires that the candidate does not
worsen renderer metrics or editability cost relative to the deterministic
baseline. The `research/python/ablation_proposal_provider.py` script can attach
such a candidate SVG via `--candidate-svg`.

### Should AI ablation reports exist before model execution?

Yes. M6 needs ablation reporting, but AI should not become authoritative before
there is renderer-verified scoring. `morphea eval --ai-proposals` now records an
`ai_ablation` metadata block with deterministic-only render metrics,
deterministic-plus-AI report-only metrics, accepted/rejected/harmful proposal
counts, and metric deltas. The current mode is `report_only_rejected_proposals`,
so it proves the report shape without changing deterministic evaluation results.

### Should RegionGraph evidence be part of normal eval/vectorize reports?

Yes. `analyze region-graph` remains the explicit inspection command, but normal
`eval` and `vectorize` outputs now include RegionGraph evidence so topology and
packaging decisions are visible without running a separate benchmark command.
`EvaluationReport.metadata.region_graph_summary` records counts, `eval
--artifacts` writes `region_graph.json`, and every vectorize run writes a
neighboring `region_graph.json` alongside `scene_graph.json`.

### Should M4a accept one narrow amodal case before broader layer reasoning?

Yes. The first accepted case is deliberately narrow: a circle whose visible
remainder is explained by a foreground axis-aligned rectangle. The editable
profile exports the full circle first and the rectangle second, records
amodal confidence and paint-order metadata in the SceneGraph, and gates both
amodal-mask IoU and layer-order recovery in `vectorize smoke --profile editable`.
If the occlusion hint is plausible but below the acceptance threshold, the
vectorizer keeps visible-remainder output and annotates amodal uncertainty
instead of silently guessing hidden geometry.

### Should the M4a occlusion path generalize beyond circles now?

Yes, narrowly. The `layer-occlusion-ellipse-behind-rectangle` fixture keeps the
same evidence shape as the first circle case: the visible remainder is the left
half of an axis-aligned primitive and the foreground rectangle begins at the
primitive centerline. The detector now infers a full ellipse when the visible
bounds imply different `rx` and `ry`, exports the amodal ellipse below the
rectangle, and lets editable smoke gate both amodal-mask IoU and layer order.

### Should foreground-over-shape layering enter as an M4b slice now?

Yes, narrowly. The `layer-foreground-circle-on-rectangle`,
`layer-foreground-offset-circle-on-rectangle`,
`layer-foreground-small-circle-on-rectangle`,
`layer-foreground-ellipse-on-rectangle`, and
`layer-foreground-offset-ellipse-on-rectangle`,
`layer-foreground-pentagon-on-rectangle`,
`layer-foreground-hexagon-on-rectangle`,
`layer-foreground-star-on-rectangle`,
`layer-foreground-rectangle-on-rectangle`, and
`layer-foreground-triangle-on-rectangle` plus
`layer-foreground-offset-triangle-on-rectangle` and
`layer-foreground-offset-pentagon-on-rectangle` and
`layer-foreground-offset-hexagon-on-rectangle` and
`layer-foreground-offset-star-on-rectangle` fixtures cover cases where a colored
foreground primitive visually removes part of a base rectangle's visible color
region, but should not be exported as a compound cutout. The
`layer-foreground-scalene-triangle-on-rectangle`,
`layer-foreground-left-scalene-triangle-on-rectangle`,
`layer-foreground-skew-quadrilateral-on-rectangle`,
`layer-foreground-trapezoid-on-rectangle`,
`layer-foreground-irregular-pentagon-on-rectangle`,
`layer-foreground-irregular-wide-pentagon-on-rectangle`,
`layer-foreground-right-scalene-triangle-on-rectangle`,
`layer-foreground-narrow-quadrilateral-on-rectangle`, and
`layer-foreground-notched-pentagon-on-rectangle` fixtures extend that same path
to non-axis/symmetric foreground polygons. Editable vectorization now
uses the two dominant opaque colors to detect the filled foreground circle, ellipse,
rectangle, or polygon that matches the apparent hole in the base region, then
exports a full amodal rectangle below the foreground primitive with `z_order`
0/1 metadata. The SceneGraph records the rejected compound-cutout alternative,
and editable smoke gates primitive recovery, amodal-mask IoU, topology, and
layer-order recovery for every committed raster input.

### Should the corpus promotion resume after M4a?

Yes, but only on cases that stay fully green. The first post-M4a promotion is
`primitive-hexagon-solid`, backed by a narrow upright-hexagon detector rather
than broad low-node polygon acceptance. The next safe promotion is
`mark-same-color-repeat-dots`, backed by component-local circle verification and
same-color repetition grouping. The next repetition promotion,
`mark-same-color-repeat-triangles`, adds narrow upright polygon component
verification plus SVG `<symbol>/<use>` instance export. The paired negative promotion,
`mark-same-color-nonuniform-repeat-triangles`, keeps the same polygon component
recognition but gates `instance_candidate = false` when spacing is not uniform.
The repeated-hexagon promotion reuses the same contract through the existing
upright-hexagon detector, the repeated-pentagon promotion does the same for the
existing upright-pentagon detector, and repeated stars extend that coverage to
the existing upright-star detector.
This keeps editable smoke green for both `512x512` and `256x256` inputs while
increasing primitive polygon and repetition coverage.

### Should same-color overlap ambiguity become a Golden fixture now?

Yes, narrowly. The `mark-same-color-overlap-ambiguity`,
`mark-same-color-offset-overlap-ambiguity`,
`mark-same-color-three-overlap-ambiguity`,
`mark-same-color-t-overlap-ambiguity`, and
`mark-same-color-circle-overlap-ambiguity` fixtures cover same-colored source
shapes whose visible pixels merge into one connected region. The
`mark-same-color-ellipse-overlap-ambiguity` fixture extends the same visible
union fallback beyond circles to another smooth same-color source family. The
T-overlap case adds another rectangle-union topology while staying inside the
strict editable node-count gate. The
`mark-same-color-l-polygon-overlap-ambiguity`,
`mark-same-color-step-polygon-overlap-ambiguity`, and
`mark-same-color-zigzag-polygon-overlap-ambiguity` fixtures first extend the
policy to orthogonal polygon source shapes whose union is still the only
visible runtime evidence. The `mark-same-color-u-polygon-overlap-ambiguity`,
`mark-same-color-c-polygon-overlap-ambiguity`, and
`mark-same-color-stair-polygon-overlap-ambiguity` fixtures broaden that same
policy across concave, open orthogonal, and stepped polygon unions. The ground
truth records the source-shape ambiguity, but editable vectorization does not
pretend it can safely export hidden source shapes yet. Current export therefore
remains a visible-union path with
`same_color_overlap`/`visible_union_fallback` metadata, and editable smoke gates
that ambiguity signal. Current status update: orthogonal two-rectangle,
three-rectangle, circle, ellipse, and all six scale-stable bridge-separated
orthogonal polygon overlap masks now report
`verified_report_only` split candidates with primitive-fit, positive-overlap,
single-component, render-equivalence, and family-specific evidence labels,
selected visible-union construction, blocked-export rationale, and required
export-gate metadata while keeping visible-union export. Those evidence labels
are now expected in Golden ground truth and matched by
`same_color_split_candidate_recovery`, so a report-only split candidate can no
longer pass with only candidate-kind and primitive-fit labels. The
bridge-separated polygon candidates are gated for L, step, zigzag, U, C, and
stair polygon overlap fixtures.

Future same-color hidden-source reconstruction is allowed only as a
verified-split policy, not from render parity alone. A split candidate must
carry strong evidence: a plausible primitive or amodal fit, supporting
symmetry, alignment, layer, coverage, or repetition evidence, no degradation in
render, topology, or editability gates, and clear `construction_decisions`
showing the visible-union alternative plus why the split candidate was selected,
rejected, or held report-only. The rollout remains report-first: broaden
verified split candidates, evidence, and rationale before changing editable
export away from the current visible-union fallback.

### Should abutting same-color source rectangles stay split?

No, not when the raster has no visible boundary. The
`mark-abutting-rectangles-export-equivalence`,
`mark-abutting-rectangles-vertical-export-equivalence`,
`mark-abutting-uneven-rectangles-export-equivalence`,
`mark-abutting-three-rectangles-export-equivalence`, and
`mark-abutting-grid-rectangles-export-equivalence` fixtures render adjacent
same-colored source rectangles whose pixels are exactly equivalent to one larger
rectangle. The `mark-abutting-four-rectangles-export-equivalence`,
`mark-abutting-vertical-three-rectangles-export-equivalence`, and
`mark-abutting-tiled-rectangles-export-equivalence` fixtures extend that same
contract across more source splits without adding a new construction heuristic.
Their ground truth records the source-shape count as test and report context,
but it is not export authority because runtime Morphea only sees raster
evidence. The expected editable export is a single visible-union rectangle with
`abutting_same_color_union` metadata. This gates the export-equivalence policy
across horizontal, vertical, uneven, three-source, four-source,
vertical-three-source, tiled, and grid source splits: when multiple same-color
source shapes are render-equivalent to one visible region and no boundary is
visible in the raster, Morphea should export the visible union and record the
source split only as a rejected alternative or explanatory metadata.

Current status update: `vectorize smoke` now includes
`export_equivalence_metrics.expected_rejected_alternatives`, listing the visible
union construction, source-shape count, export-equivalence kind, and rejected
source-split alternative from fixture ground truth.

Current status update: `vectorize smoke` now reports
`export_equivalence_recovery` and, for editable smoke, blocks an export that
splits an export-equivalent visible union back into multiple source-like
rectangles. Faithful smoke keeps the metric report-only because generic contour
output is allowed to preserve pixels without selecting an editable construction.

### Does the salvaged region-graph roadmap replace M0-M7?

No. `docs/region-graph-reconstruction-roadmap.md` is a salvaged reference for
M4/M7-aligned evidence work. The `morphea2` M0-M7 milestone sequence remains the
implementation authority. RegionGraph work should enter through current schemas,
Golden fixtures, `analyze`, and renderer-verified vectorization gates rather
than by porting the old Python CLI or old metadata shape.

### Should smoke runs persist a batch-level product report?

Yes. Per-fixture artifacts are useful for debugging, but CI and API-style
consumers need one stable machine-readable entrypoint for the whole run.
`eval smoke`, `analyze smoke`, and `vectorize smoke` now write
`batch_report.json` in their output directory and print the same summary to
stdout. The report records schema version, command, pass/fail state, output
path, configured gates, failed fixture/input IDs, per-family pass/fail/skip
counts, and the per-fixture report references that already existed.
Each smoke report also includes a compact `artifact_summary`; for `eval smoke`
and `analyze smoke` it indexes the stable `batch_report.json` path under
`reports`, while `vectorize smoke` extends the same block with generated HTML
review artifacts.
`fixtures check` and `fixtures qualitative-check` now also include compact
`artifact_summary.reports` entries pointing at their own stable report paths, so
deterministic and CI consumers can discover nested fixture-gate artifacts using
the same shape as smoke, demo, and deterministic reports.
Each smoke report also includes a `timing_summary` with case counts,
measured/skipped counts, total, max, and average elapsed milliseconds, and
render-call totals when the command has renderer-owned work to summarize.
`vectorize smoke` also records a `compatibility_summary` with profile, total
case counts, skipped material cases, and pass/fail counts per static SVG
compatibility check.
It records a `construction_summary` with selected-construction counts and
rejected-alternative counts across the whole vectorize smoke run, so product
and CI consumers can see which reconstruction families are active without
opening every per-input report.
It records an `amodal_summary` with expected, passed, and failed amodal case
counts, expected amodal-shape totals, recovery min/max/average, expected
kind/strategy counts, and recovered kind/construction counts.
It also records a `layer_order_summary` with expected, recovered, and missed
layer-order case counts, expected and matched layer totals, expected
kind/strategy counts, and recovered kind/construction counts.
`vectorize smoke` also records an `export_equivalence_summary` with expected,
recovered, and missed export-equivalent case counts, union counts, source-split
rejected alternatives, and export-equivalence kinds across the batch.
It also records a `same_color_ambiguity_summary` with expected, recovered, and
missed ambiguity case counts, expected source-shape totals, expected and
recovered fallback strategies, ambiguity kinds, recovered rejected same-color
split alternatives, and expected/matched report-only split candidate
distributions.

### Should vectorize smoke gate basic SVG compatibility now?

Yes, narrowly. M7c asks for selected export-profile compatibility checks, but
browser/editor compatibility should start with deterministic static checks
before introducing a UI matrix. `vectorize smoke` now records a compatibility
report and blocks outputs that lose the SVG root or introduce embedded raster
images, external file/URL references in `href` or `xlink:href`, script elements,
embedded style elements, live text elements, animation elements, SVG filter
effects, SVG `clipPath`/`mask` elements, SVG `pattern` elements, external
file/URL references in `url(...)` paint/filter values, inline event-handler
attributes such as
`onload`/`onclick`, or `foreignObject`. Local fragment references such as
`<use href="#shape">` and `url(#gradient)` remain allowed. This is not a full editor
compatibility suite yet; it is a cheap guard that prevents obvious product
surface regressions while the SVG export profiles remain small. The batch
report also summarizes compatibility pass/fail/skip counts, so CI/API consumers
can detect which static check family failed without opening every per-input
report.

Current status update: SVG compatibility checks now reject external `url(...)`
references in paint/filter-style values while allowing local fragment references
such as `url(#gradient)`. This catches external resource dependencies that do
not appear in `href` or `xlink:href`.

Current status update: SVG compatibility reports now include deterministic
`issue_count` values for each static check, include offending external
references, external `url(...)` values, and inline event-handler attribute names
where available, and count element-based failures case-insensitively. The batch
compatibility summary aggregates those issue counts per check family.

Current status update: SVG compatibility checks now reject inline event-handler
attributes in addition to script elements. This closes the active-content gap
where an SVG could avoid `<script>` while still executing through attributes
such as `onload` or `onclick`.

Current status update: SVG compatibility checks now also reject embedded
`<style>` elements, keeping MVP exports on explicit SVG presentation attributes
for easier browser/editor inspection while still allowing normal `style`
attributes to be checked for external `url(...)` dependencies.

Current status update: SVG compatibility checks now reject live SVG text
elements such as `<text>` and `<tspan>` until a later export profile can prove
font identity, glyph content, and layout. This keeps the current lettering work
on grouped geometry and paths, matching ADR 0018's no-required-OCR policy.

Current status update: SVG compatibility checks now reject animation elements
such as `<animate>`, `<animateTransform>`, and `<set>`, keeping the current MVP
export profiles static for browser/editor inspection.

Current status update: SVG compatibility checks now reject embedded filter
effects such as `<filter>` while still allowing local fragment URLs for
supported paint and instance primitives. Simple gated material effects use SVG
paint primitives; unsupported material effects stay in the deferred-material
path instead of silently entering MVP SVG exports.

Current status update: `compatibility_summary` now also includes compact health
fields (`passed`, `checked_count`, `check_count`, `failed_check_count`, and
`total_issue_count`) and surfaces failed-check/issue totals in the HTML reports.
This lets CI/API consumers and reviewers detect compatibility health without
parsing every individual static check row.

Current status update: per-output SVG compatibility reports now also include
compact `check_count`, `failed_check_count`, and `total_issue_count` fields
beside `passed` and the detailed check rows. Normal `vectorize` reports and
per-case smoke reports can now expose compatibility health without consumers
recomputing it from every row.

Current status update: SVG compatibility checks now reject SVG `clipPath` and
`mask` elements while still allowing local fragment URLs for supported
primitives and paints. This keeps the current editable MVP export on explicit
shape geometry instead of hiding reconstruction choices behind final-SVG
clipping or masking.

Current status update: SVG compatibility checks now reject SVG `pattern`
elements while still allowing local fragment URLs for supported gradients and
symbol instances. This keeps repeated geometry on the current explicit
`<symbol>/<use>` path until pattern fills have their own semantic or material
export policy.

### Should vectorize smoke write a browser/editor compatibility sample now?

Yes, narrowly. Static compatibility checks catch obvious invalid export
features, but product review also needs a quick visual artifact. `vectorize
smoke` now writes `compatibility_sample.html` beside the batch report, embedding
up to the first 24 generated SVG outputs with relative paths and direct
`report.json` links. The batch report also records
`compatibility_sample_summary` with the sample path, profile, limit,
available/shown/pass/fail counts, and shown SVG/report paths. This is still a
manual early-warning sample, not a browser matrix or editor import automation.
It also writes `demo_gallery.html`, a curated product-through gallery that copies
each selected input raster into the smoke output, shows it beside the generated
SVG, and links the per-input raster, generated SVG, and `report.json`. The
gallery surfaces core smoke metrics such as pixel error, path/node counts,
recovery scores, failed gates, selected construction names, and construction
decision counts, plus selected/pass/family context in the HTML header, so a
reviewer can inspect representative reconstruction families without opening raw
JSON first. The batch report now also includes `demo_gallery_summary` with the
gallery path, selection limit, available and selected sample counts, pass/fail
counts, family counts, selected sample paths, failed gates, and selected
construction names. That keeps the HTML pass-through discoverable for humans
while letting CI/API consumers inspect the curated demo slice without scraping
the page.

Current status update: the demo gallery now selects up to 30 samples and
prioritizes representative same-color repetition coverage across block, dot,
ellipse, triangle, and star variants, including the vertical block case, keeping
the current M5 instance-recovery surface visible in the product-through HTML
artifact.

Current status update: the demo gallery selection now supports explicit
fixture/input priorities and uses them for real degraded polygon inputs
(`input-64.png`, `input-noise-128.png`, `input-compressed-128.png`, and
`input-palette-128.png`). This keeps the product-through gallery from showing
only clean `input-512.png` variants when the selected family is meant to
represent M7a robustness behavior.

Current status update: the vectorize compatibility sample and demo gallery now
show the same engine/producer provenance as their paired smoke batch report, so
saved HTML review artifacts remain attributable without opening
`batch_report.json`.

Current status update: the demo gallery now includes a selected-sample index
above the card grid, with pass/fail labels and direct links to each selected
sample's input raster, generated SVG, and `report.json`. Each sample card exposes
the same three links. That makes the static product-through artifact easier to
scan during manual review without scraping `batch_report.json`.

Current status update: the demo gallery now shows each selected sample's failed
gate list and selected construction names beside the existing core metrics, and
`demo_gallery_summary.samples` mirrors those fields. This makes the current
product-through HTML and JSON artifacts explain which reconstruction path won
and whether the sample passed without requiring a separate `report.json` lookup.

Current status update: the vectorize compatibility sample now shows shown,
passed, and failed counts above the SVG embed grid and links each embedded SVG
directly. That keeps the manual browser/editor early-warning artifact reviewable
without opening the smoke batch report first.

Current status update: `vectorize smoke` now also writes `index.html` as a
static review entry point that links `batch_report.json`,
`compatibility_sample.html`, and `demo_gallery.html`, with compact
status, family-coverage details, gate-summary details, failed-case report links,
timing details, compatibility-sample, demo-gallery, and pass/fail counts.
`batch_report.json` records the same path as `review_index`.

Current status update: `vectorize smoke` batch reports now include a compact
`artifact_summary` that groups the stable `batch_report.json` path under
`reports`, and the HTML review index, compatibility sample, and demo gallery
under `html_artifacts`. CI/API consumers can discover the generated review
entry points from one stable block while the existing top-level path fields
remain for compatibility.

Current status update: `morphea demo html` now exposes the current editable
product-through HTML artifact set as a first-class CLI entry point. It reuses
the same editable `vectorize smoke` defaults and writes the same `index.html`,
`compatibility_sample.html`, `demo_gallery.html`, generated SVGs, per-case
reports, and `batch_report.json` under `target/demo/html` by default, so the
demo surface stays tied to the existing smoke gates instead of becoming a
separate acceptance path.

Current status update: the `morphea demo html` review index now uses
product-through demo title, heading, subhead, and artifact-label copy while
`vectorize smoke` keeps the smoke-review wording. The artifact set and gates
remain shared; only the human-facing entry-point framing changes.

Current status update: smoke batch reports now include a compact
`review_index_summary` with the review index path, context, profile, title,
heading, overview label, and artifact-link label. `demo_summary.json` and
deterministic smoke phase summaries mirror the same block so API consumers can
tell product-demo and smoke-review entry points apart without scraping HTML.

Current status update: the deterministic HTML report now also shows each
mirrored `review_index_summary` in the phase artifact cell. Reviewers can see
whether a linked index is a smoke-review or product-demo entry point, plus the
human-facing title/heading/labels, without opening the nested batch JSON.

Current status update: `morphea demo html` now prints a compact stdout summary
with artifact links, fixture/input counts, failed gate count, demo-gallery
counts plus family mix, and timing summary instead of dumping the full per-case
smoke report. The full report remains written to `batch_report.json`, and
`morphea vectorize smoke` still prints the complete machine-readable batch
report for CI/API consumers.

Current status update: `morphea demo html` now also writes that compact
product-through summary to `demo_summary.json` beside `index.html`,
`demo_gallery.html`, `compatibility_sample.html`, and `batch_report.json`. This
gives product and automation consumers a stable small JSON entry point without
having to parse stdout or the full smoke batch report.

Current status update: `demo_summary.json` now includes a compact
`artifact_summary` that groups the small summary and full batch report under
`reports`, and the HTML review, compatibility sample, and gallery under
`html_artifacts`. Product and automation consumers can discover the generated
demo entry points from one stable block instead of reading individual top-level
path fields.

Current status update: `demo_summary.json` now carries the same stable
`schema_version`, `kind`, `engine_version`, and CLI `producer` provenance fields
used by the other machine-readable report artifacts. This makes the product
demo summary a first-class API/CI artifact instead of an unversioned convenience
blob.

Current status update: `demo_summary.json` now also mirrors the compact
`compatibility_sample_summary` counts and path/profile metadata, while keeping
the per-sample compatibility payload in `batch_report.json`. Product and
automation consumers can inspect compatibility sample health from the small
demo entry point without parsing the full smoke report.

Current status update: `demo_summary.json` now also mirrors a compact
`gate_summary` with gate counts, record counts, failed gate names, and per-gate
check aggregates. The top-level `failed_gate_count` remains as a shortcut, but
automation can inspect which gate family failed without opening
`batch_report.json`.

Current status update: `demo_summary.json` now also mirrors a compact
`family_summary` with the full smoke family coverage counts. The curated
`demo_gallery_summary.families` still describes only selected gallery samples,
while `family_summary` describes the whole product-through smoke corpus.

Current status update: `demo_summary.json` now also mirrors the compact
`construction_summary` aggregate from the vectorize smoke batch, including total
decision count, selected construction counts, and rejected-alternative counts.
This keeps the product-through entry point useful for construction-choice drift
without copying per-case reports.

Current status update: `demo_summary.json` now also mirrors the compact
batch-level `compatibility_summary`, including profile, pass/fail/skip totals,
and per-check issue aggregates. This separates whole-batch SVG export
compatibility health from the smaller manual `compatibility_sample_summary`
slice.

Current status update: `demo_summary.json` now also mirrors compact
primitive/group/instance/stroke/symmetry/cutout recovery summaries with the same
pass/fail/missing/recovery aggregates as the full vectorize smoke batch report,
while continuing to leave any case-level recovery payloads in
`batch_report.json`.

Current status update: `demo_summary.json` now also mirrors compact amodal,
layer-order, lettering, stroke-detail, stroke-fallback, export-equivalence, and same-color
ambiguity/export-policy summaries. The product-through JSON entry point now
surfaces the reconstruction and policy health needed for API consumers while
keeping detailed per-case evidence in `batch_report.json`.

Current status update: `demo_summary.json` now also mirrors compact selected
demo-gallery sample entries with fixture/input identity, pass/fail state,
failed gates, selected construction names, and input/SVG/report links. Detailed
sample metrics such as pixel error, path count, node count, and construction
decision totals stay in `batch_report.json`, so the product-through summary
remains small while still revealing which demo samples were selected.

Current status update: `demo_summary.json` now also mirrors compact
compatibility-sample entries with fixture/input identity, pass/fail state, and
SVG/report links. Compatibility issue details and any future per-check payloads
stay in `batch_report.json`, while the small product-through summary is enough
to discover which browser/editor early-warning SVGs were embedded.

Current status update: the vectorize smoke `index.html` review entry point now
also shows a compact reconstruction and policy-health table for primitive,
group, instance, stroke, symmetry, cutout, amodal, layer-order, lettering,
stroke-detail, stroke-fallback, export-equivalence, same-color export-policy, and same-color
split-candidate recovery. Reviewers can see the same top-level health that drives
`demo_summary.json` without opening the machine-readable report first.

Current status update: the vectorize smoke `index.html` review entry point now
also shows batch-level SVG compatibility totals and per-check pass/fail/issue
counts. Reviewers can distinguish full-batch export compatibility health from
the smaller manual `compatibility_sample.html` slice without opening
`batch_report.json`.

Current status update: the vectorize compatibility sample now links each
embedded SVG to its paired `report.json`, so compatibility failures can be
inspected from the HTML artifact without manually reconstructing the per-case
path.

### Should vectorize reports summarize construction choices now?

Yes. M4b needs reports that explain why a construction won, not only whether the
rendered SVG passed. SceneGraph metadata now gathers a `construction_decisions`
array from node- and group-level construction metadata, including selected
construction, confidence where available, and rejected alternatives. `morphea
vectorize` and `morphea vectorize smoke` surface the same data as
`construction_metrics`, so foreground-layer-vs-cutout,
same-color split-vs-visible-union, amodal-layer, repetition-instance, lettering,
and icon-group choices are reviewable without opening `scene_graph.json`
manually.

Current status update: `vectorize smoke` now aggregates those same decisions
into `construction_summary`, including total decision count, selected
construction counts, and rejected-alternative counts. This keeps M4b decision
coverage visible in the stable M7c batch artifact.

Current status update: compound-path negative-space constructions now also
record `background_overlay_cutout` as the rejected alternative, so true cutouts
are visible in the same construction-decision summary as foreground-layer cases.
This keeps the cutout-vs-overlay choice explicit instead of reporting only the
selected `compound_path_evenodd` construction.

Current status update: group-level construction decisions now cover
same-color-repetition, lettering-like, and icon groups. Instance-exportable
groups select `svg_symbol_use_instances`; non-uniform repetition groups record
that same symbol-use construction as a rejected alternative, so the
construction summary can explain M5 grouping choices as well as layer choices.

Current status update: `vectorize smoke` layer-order reports now include
`expected_layer_order` and `recovered_layer_order` records with shape/node IDs,
kinds, z-order, layer index, strategy, and recovered construction where
available. This keeps M4b layer-order reporting inspectable beyond a scalar
recovery score.

Current status update: `vectorize smoke` now aggregates layer-order coverage into
the batch report, including expected/recovered/missed case counts, expected and
matched layer totals, expected kind/strategy counts, and recovered
kind/construction counts.

Current status update: `vectorize smoke` now aggregates amodal recovery into the
batch report, including expected/passed/failed case counts, expected amodal-shape
totals, recovery min/max/average, expected kind/strategy counts, and recovered
kind/construction counts.

Current status update: `vectorize smoke` now aggregates export-equivalence
coverage into the batch report, including expected/recovered/missed case counts,
expected/recovered visible-union counts, rejected source-split alternatives, and
the export-equivalence kind distribution.

Current status update: `vectorize smoke` now aggregates same-color ambiguity
coverage into the batch report, including expected/recovered/missed case counts,
source-shape totals, fallback strategy counts, ambiguity kind distribution,
recovered same-color split rejection counts, and report-only split candidate
kind, primitive-fit, and evidence-label distributions. It also exposes
recovered export-policy counts, recovered selected-construction counts, and
exported same-color split node/case counts so report consumers can verify that
report-only candidates did not silently become exported splits. The same smoke
gate now also checks
`same_color_split_candidate_recovery` against the expected report-only candidate
metadata recorded in the twelve split-candidate-enabled same-color overlap
ambiguity fixtures, including their visible-union selection, report-only
alternative, blocked-export reason, required export gates, and evidence labels.
The orthogonal polygon overlap ambiguity fixtures now cover L, step, zigzag, U,
C, and stair same-color unions and contribute same-color ambiguity plus
export-policy coverage; all six also gate
`same_color_two_orthogonal_polygon_split` report-only candidates.
A separate `same_color_report_only_export_policy` smoke gate verifies that these
candidates remain report-only, the SceneGraph records
`report_only_visible_union_export` plus `visible_union`, and no same-color split
construction leaks into exported SceneGraph nodes.

Current status update: SVG compatibility checks now reject external file or URL
references in `href` and `xlink:href` while still allowing local fragment
references such as `<use href="#shape">`.

Current status update: `layer-foreground-offset-triangle-on-rectangle` promotes
an offset foreground polygon layer case. It reuses the existing foreground
polygon reconstruction path, records an amodal base rectangle plus foreground
triangle layer order, and gates primitive, amodal, topology, and layer-order
recovery in editable smoke.

Current status update: `layer-foreground-offset-pentagon-on-rectangle` promotes
the same non-centered foreground polygon layer path beyond triangles. It records
an amodal base rectangle plus foreground pentagon layer order and remains green
under primitive, amodal, topology, layer-order, and compatibility smoke gates.

Current status update: `layer-foreground-offset-hexagon-on-rectangle` promotes
the same non-centered foreground polygon layer path to upright hexagons. It
records an amodal base rectangle plus foreground hexagon layer order and remains
green under primitive, amodal, topology, layer-order, and compatibility smoke
gates.

Current status update: `layer-foreground-rotated-rectangle-on-rectangle`
promotes a non-axis-aligned four-point foreground layer case. It records the
foreground shape as a polygon with `point_count = 4`, keeps the hidden base as
an amodal rectangle, and gates primitive, amodal, topology, layer-order, and
compatibility recovery in editable smoke.

Current status update: `layer-foreground-right-scalene-triangle-on-rectangle`,
`layer-foreground-narrow-quadrilateral-on-rectangle`, and
`layer-foreground-notched-pentagon-on-rectangle` promote a small cohesive
foreground polygon batch across 3-, 4-, and 5-point non-axis/symmetric shapes.
They reuse the existing amodal rectangle plus foreground polygon construction,
record `point_count` evidence for the foreground layer, reject the compound
cutout alternative, and keep primitive, amodal, topology, layer-order, and
compatibility recovery green in editable smoke.

Current status update: `layer-foreground-circle-on-circle`,
`layer-foreground-ellipse-on-circle`, and
`layer-foreground-rectangle-on-circle` promote the rounded-base foreground
layer path from an ellipse-only Golden contract to a circle-base batch. They
gate full amodal circle reconstruction below circle, ellipse, and rectangle
foreground layers, plus primitive, amodal-mask, construction-decision,
layer-order, topology, and compatibility recovery.

Current status update: `layer-foreground-triangle-on-circle`,
`layer-foreground-pentagon-on-circle`, and `layer-foreground-star-on-circle`
extend the circle-base foreground path to polygon foregrounds. The detector now
keeps those 512px and 256px inputs on the amodal circle plus foreground polygon
layer path instead of fragmenting downscaled antialias evidence into color
segments, and the editable smoke batch gates primitive, amodal-mask,
construction-decision, layer-order, topology, and compatibility recovery.

Current status update: `layer-foreground-triangle-on-ellipse` promotes the
rounded-base foreground path beyond circle/rectangle foreground primitives. It
recovers an amodal ellipse below a foreground polygon layer, records the
foreground `point_count`, rejects the compound ellipse-cutout alternative, and
gates primitive, amodal-mask, construction-decision, layer-order, topology, and
compatibility recovery.

Current status update: `layer-foreground-ellipse-on-ellipse`,
`layer-foreground-pentagon-on-ellipse`, and
`layer-foreground-star-on-ellipse` bring ellipse-base foreground coverage in
line with the circle-base family. The detector keeps 512px and 256px inputs on
the amodal ellipse plus foreground ellipse/polygon layer path, including the
concave star case, while editable smoke gates primitive, amodal-mask,
construction-decision, layer-order, topology, and compatibility recovery.

Current status update: `layer-occlusion-circle-behind-circle` promotes a second
occluder relationship for amodal reconstruction. The detector now recognizes a
foreground circle that extends beyond the hidden base circle, keeps contained
circle-on-circle foreground layers on the existing overlay path, and gates the
new case through primitive, amodal-mask, layer-order, topology, and
compatibility recovery.

Current status update: `layer-occlusion-circle-behind-ellipse`,
`layer-occlusion-ellipse-behind-circle`, and
`layer-occlusion-ellipse-behind-ellipse` broaden the M4b occlusion family beyond
rectangle and circle occluders. Circle-behind-ellipse now uses the same
amodal-circle confidence path with an axis-aligned ellipse occluder, while the
ellipse-base fixtures require visible contour evidence plus circle/ellipse
foreground layers that extend beyond the base. Editable smoke gates all three
through primitive, amodal-mask, construction-decision, layer-order, topology,
and compatibility recovery.

Current status update: `eval smoke`, `analyze smoke`, and `vectorize smoke` now
write a stable `gate_summary` block into their batch reports. The summary
aggregates pass/fail/skip counts per gate name, records failed gate names, and
keeps M7c CI/API consumers from special-casing every report-specific metric
field just to identify which gate family regressed.

Current status update: Smoke batch report fixture entries now include a
per-case `failed_gates` list derived from the same measured gate records as the
top-level `gate_summary`. Skipped gates are excluded, so material export skips
and future explicit skips do not look like regressions in CI output.

Current status update: `morphea test deterministic` now runs the canonical
deterministic gate bundle in one product-facing command: fixture drift checking,
qualitative review manifest checking, baseline `eval smoke`, `analyze smoke`,
and editable `vectorize smoke`. It writes `deterministic_test_report.json` with
phase `elapsed_ms` timings, phase report paths, per-smoke phase summaries for
pass status, fixture/input counts, family summaries, failed cases, and gate
counts, plus the vectorize review-index path, compatibility sample path,
demo-gallery path, and the vectorize `compatibility_sample_summary` and
`demo_gallery_summary`. This gives API/CI consumers a single deterministic
test-mode entrypoint without replacing the lower-level smoke commands.

Current status update: deterministic smoke phase summaries now mirror each
smoke batch `family_summary` plus a `family_count`, so bundled report consumers
can inspect family coverage without opening the nested batch reports.

Current status update: deterministic smoke phase summaries now also mirror each
smoke batch `gate_summary` object, including per-gate pass/fail/skip checks, so
bundled report consumers can inspect gate-family failures without opening the
nested batch reports.

Current status update: `deterministic_test_report.json` now mirrors a
top-level `qualitative_release_gate` summary from `fixtures qualitative-check`,
including the qualitative set id, sample counts, missing artifact count, and
`ready_for_release_gate`. Product and CI consumers can now tell whether the
deterministic suite passed but the curated real-world release gate is still not
ready without parsing the nested qualitative report separately.

Current status update: `morphea test deterministic` now also writes
`deterministic_test_report.html` beside the JSON report. The HTML report is a
small linked overview of deterministic phase status, elapsed timings, mirrored
fixture/input/gate counts, fixture and qualitative reports, smoke batch reports,
the vectorize smoke review index, the compatibility sample, and the demo
gallery. It is the current HTML entry point for the bundled deterministic run;
the existing `vectorize smoke` `index.html` remains the vectorize smoke review
entry point and `demo_gallery.html` remains the curated input/output
reconstruction gallery.

Current status update: the deterministic HTML report now mirrors the vectorize
demo-gallery sample count, pass/fail count, and selected family distribution in
its top summary area, so reviewers can see whether the product-through slice is
healthy before opening the gallery itself.

Current status update: the deterministic HTML report now also mirrors the
vectorize demo-gallery selected construction names and failed gates as compact
chips when `demo_gallery_summary.samples` is present. This keeps the bundled
HTML entry point aligned with the richer product-through demo gallery without
requiring reviewers to open the gallery or per-sample reports first.

Current status update: the deterministic HTML report now also mirrors the
vectorize compatibility-sample shown, pass, and fail counts in the top summary
area, so reviewers can see whether the manual browser/editor early-warning
slice is healthy before opening `compatibility_sample.html`.

Current status update: the deterministic HTML report now also shows the
qualitative release-gate set id and missing-artifact count in the top summary.
Reviewers can distinguish a green deterministic suite from a not-yet-ready
qualitative release gate without opening the JSON report.

Current status update: the deterministic HTML report now also exposes each
smoke phase's mirrored gate summary as expandable per-gate check details,
including case, pass, fail, and skip counts. This makes failed gate families
visible from the HTML entry point without opening nested batch JSON first.

Current status update: deterministic smoke phase summaries now also mirror each
smoke batch `timing_summary`, and the deterministic HTML report exposes the
case count, measured/skipped count, total/average/max elapsed time, and render
call count per smoke phase. This keeps timing and render-cost regressions
visible from the bundled product-through entry point.

Current status update: deterministic smoke phase summaries now also mirror
`vectorize smoke` compatibility summaries, and the deterministic HTML report
shows the export profile, pass/fail/skip totals, and individual SVG
compatibility check issue counts beside the compatibility sample link.

Current status update: deterministic smoke phase summaries now also mirror
`vectorize smoke` construction summaries, and the deterministic HTML report
shows selected construction counts and rejected alternative counts per smoke
phase. Reviewers can see construction-choice drift from the deterministic entry
point without opening the nested batch report first.

Current status update: deterministic smoke phase summaries now also mirror the
amodal, layer-order, and export-equivalence reconstruction summaries from
`vectorize smoke`. The deterministic HTML report shows these reconstruction
case totals in one compact section beside timing, compatibility, construction,
and gate details.

Current status update: deterministic smoke phase summaries now also mirror the
`vectorize smoke` same-color ambiguity summary. The deterministic HTML report
shows expected/recovered ambiguity cases, matched split candidates, report-only
export-policy cases, verified split candidates, and exported same-color split
nodes beside the existing reconstruction and gate details.

Current status update: deterministic smoke phase summaries now also mirror the
`vectorize smoke` lettering, stroke-detail, and stroke-fallback summaries. The deterministic HTML
report includes their recovered-vs-expected case totals in the reconstruction
section, so lettering-group, stroke-detail, and stroke-fallback drift is visible from the linked
product-through entry point.

Current status update: `vectorize smoke` batch reports now include compact
primitive, group, instance, stroke, symmetry, and cutout recovery summaries derived from
the existing per-case metrics. Deterministic smoke phase summaries mirror those
objects, and the deterministic HTML report exposes them as a recovery section
before the deeper reconstruction summaries.

Current status update: deterministic smoke phase summaries now also mirror the
`failed` case identifiers from nested smoke batch reports as `failed_cases`.
The deterministic HTML report shows those case ids inline when a phase fails,
so reviewers can jump from the top-level entry point to the concrete fixture
without opening the nested batch JSON first.

Current status update: the deterministic HTML report header now exposes the
same `engine_version` and CLI `producer` provenance already present in the JSON
report. Reviewers can identify which executable produced a saved HTML artifact
without opening the paired JSON first.

Current status update: Smoke `batch_report.json` artifacts now include
`engine_version` plus a `producer` block naming the CLI producer and version.
This keeps CI/API consumers from having to infer which executable produced a
stored report artifact.

Current status update: The `fixtures check` drift report now uses the same
top-level `engine_version` and CLI `producer` metadata as smoke batch reports,
so all uploaded CI JSON artifacts identify the producing executable.

Current status update: `analyze smoke` and `vectorize smoke` batch reports now
include the same top-level `fixture_count` contract as `eval smoke`, alongside
their existing `input_count`. CI/API consumers can distinguish corpus size from
input-case count without deriving it from per-family summaries.

Current status update: `deterministic_test_report.json` now includes a
top-level `phase_summary` with total, passed, and failed phase counts plus the
names of failed phases. The deterministic HTML report mirrors those phase
pass/fail metrics in its top summary area, so API and product-through consumers
can see deterministic-suite health without deriving it from the raw `phases`
array.

Current status update: `deterministic_test_report.json` now also includes a
top-level `artifact_summary` that indexes the deterministic JSON/HTML reports,
fixture and qualitative reports, smoke batch reports, and product-through HTML
artifacts (`index.html`, `compatibility_sample.html`, and `demo_gallery.html`).
API consumers can now discover stable report entry points without traversing
the phase array first.

Current status update: `deterministic_test_report.html` now renders that
top-level `artifact_summary` as a compact artifact-index link strip above the
phase table. Reviewers can jump to the deterministic JSON/HTML reports, fixture
and smoke reports, review index, compatibility sample, or demo gallery without
finding the matching phase row first.

Current status update: `deterministic_test_report.html` now also renders compact
links for each mirrored compatibility sample when
`compatibility_sample_summary.samples` is present. The links resolve through the
compatibility-sample artifact path, so the bundled deterministic report can jump
directly to the embedded SVGs and per-sample reports even though those sample
paths are relative to the vectorize smoke output directory.

Current status update: `deterministic_test_report.html` now also renders compact
links for each mirrored demo-gallery sample when `demo_gallery_summary.samples`
is present. The links resolve through the demo-gallery artifact path and expose
the selected input raster, generated SVG, and per-sample report from the bundled
deterministic entry point without opening `demo_gallery.html` first.

### Should the current CI path include clippy and generated fixtures?

Yes. The GitHub Actions smoke workflow is now the authoritative cheap gate for
the current Golden path: docs consistency, `cargo fmt --check`, `cargo clippy
--workspace --all-targets --all-features`, `cargo test --workspace`, fixture
regeneration with committed-fixture drift checking, qualitative review manifest
checking, baseline eval smoke, analyze smoke, editable vectorize smoke, and
upload of the smoke `batch_report.json` files plus the fixture and qualitative
reports, vectorize compatibility sample, demo gallery, copied demo inputs, and
generated SVG outputs. Generated-sample matrices and perf tiers remain deferred
until the current Golden gates stay cheap and stable.

### Should next fixture promotions be validated one at a time?

No. Once a policy and construction family are clear, the faster path is to
promote small cohesive batches instead of testing every single fixture as its
own implementation slice. A good batch is usually around three closely related
fixtures, or one narrow mechanism plus its fixtures. The batch still needs the
normal committed-fixture drift, docs, smoke, render, topology, and editability
gates before commit; intermediate per-fixture gates are only needed when the
batch fails or starts mixing unrelated behavior. Batching changes cadence, not
acceptance quality.

## Next Implementation Steps

1. Continue expanding the Golden corpus beyond the 36-fixture RFC target through safe fully-green thematic batches rather than one-fixture slices. The current abutting-rectangle export-equivalence family is covered broadly and its policy is explicit: same-color source splits with no visible raster boundary export as the visible union. Future export-equivalence families should only be promoted after their own runtime-evidence policy is explicit.
2. Broaden M4b topology/layer reasoning beyond the current deterministic foreground and occlusion slices: same-color work now gates report-only verified split candidates, export-blocking rationale, and the report-only visible-union export policy for the current rectangle, circle, ellipse, and all six scale-stable bridge-separated orthogonal polygon overlap families. The ellipse-base foreground slice now proves a second amodal base primitive beyond rectangles, and the first material-aware layer family now reconstructs a linear-gradient base plus foreground rectangle/circle/ellipse, including separated same-color foreground components and non-white foreground fills. The next same-color batch should either design the first blocking export-split gate after current candidates stay green or add a materially new evidence family; future foreground/material work should add new reconstruction evidence such as different material occlusion relationships rather than near-duplicate shape variants.
3. Keep M7c reports API-ready as the corpus grows: amodal, layer-order, same-color ambiguity, same-color export-policy decisions, export-equivalence, compatibility, construction, timing, demo-gallery, fixture/input count, and family summaries should remain stable batch artifacts before adding generated/perf tiers.
4. Keep real model runtime integration out of the core until candidate-SVG proposal ablations show measurable improvement over the deterministic baseline on promoted fixtures.
