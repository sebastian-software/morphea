# Planning Documentation Audit

Date: 2026-06-18
Status: Resolved with verified follow-ups (see Verification Pass)

This document is a point-in-time audit of Morphea's planning corpus: the
`README.md`, the working document, the strategy notes in `docs/`, the ADRs,
and the competitor/research dossiers. It records gaps,
problems, and concrete proposed solutions so the findings can be tracked,
prioritized, and closed.

It is written in English per [ADR 0001](adr/0001-use-english-as-working-language.md):
an audit that argues for consistency should follow the project's own durable-artifact
convention.

## How To Read This Document

Each finding has a stable id (`A1`, `B2`, ...), a severity, the affected
files, the problem, and a concrete proposed solution. Severities:

- **High**: blocks or risks expensive rework if left unresolved before implementation.
- **Medium**: real gap or inconsistency; cheap to fix now, costly to fix later.
- **Low**: hygiene, polish, or wording.

A finding index with all ids, severities, and owners-to-assign is at the end.

## Overall Assessment

The technical depth is above average. The core thesis — do not *trace* visible
pixels but *reconstruct the intended vector scene*, with AI as a hypothesis
provider and the renderer as the primary visual gate — is clear, consistently maintained, and
well grounded in current research (spot-checked arXiv ids, company facts, and
repositories are all real). The ADRs are honest about negative consequences, and
the evaluation strategy is unusually mature.

The corpus is advanced as a *technical vision* but unfinished as a *steerable
project*. The largest gaps are not in detail but in four structural areas:

1. A **conceptual measurement paradox** in the core differentiator (Section A).
2. A **methodological synthetic-overfitting risk** in the evaluation plan (Section A).
3. **Missing umbrella decisions**: license, interop transport, versioning,
   performance targets, error handling (Section B).
4. **No product, user, or delivery context**, and a roadmap with no effort,
   risk, or critical-path framing (Section A).

Sections C–F cover consistency, competitor/research, risky individual decisions,
and ADR-specific detail. A prioritized action plan closes the document.

## Resolution Pass

Resolution date: 2026-06-18

This audit has been actioned as a planning hardening pass. Findings were either implemented, intentionally deferred with an explicit owner document, or rejected in favor of a narrower alternative.

| ID | Disposition | Resolution |
| --- | --- | --- |
| A1 | Accepted | Added ADR 0025 for underdetermined reconstructions, amodal confidence, construction-only metrics, and non-render tie-breakers. ADR 0004 was reframed from "source of truth" to primary visual gate. |
| A2 | Accepted | Added distribution coverage to the fixture RFC and made a real-world qualitative regression set a release gate in the evaluation strategy. |
| A3 | Accepted | Added ADR 0026 for performance/compute budgets and added perf metrics/CI tier placeholders. Numeric targets remain TBD until baseline data exists. |
| A4 | Accepted | Added `docs/product-scope.md`; annotated milestones with effort/risk/type and fallback paths. |
| A5 | Accepted | Split M1 into M1a generator foundation and M1b harness/corpus; narrowed early ground truth to minimum primitive-fixture needs. |
| B1 | Partially accepted | Added ADR 0027 as an interim conservative policy. Final project license remains owner decision. GPL reuse warnings were added at Potrace/AutoTrace sites. |
| B2 | Accepted | Added ADR 0028 choosing file/subprocess transport for Python proposal providers. |
| B3 | Accepted | Added ADR 0029 for schema and CLI versioning. |
| B4 | Accepted | Added metric direction/TBD threshold policy in the evaluation strategy. Numeric values wait for M1/M3 data. |
| B5 | Accepted | Added ADR 0030 for runtime contracts: errors, input limits, security, and deterministic behavior. |
| C1 | Accepted | Centralized the MVP primitive set through ADR 0009 and replaced duplicate lists with links. |
| C2 | Accepted | README MVP now includes the LayerMaskBundle stage. |
| C3 | Accepted | README points to the canonical evaluation strategy instead of maintaining a divergent metric list. |
| C4 | Partially accepted (completed in verification pass) | Layer-mask wording was aligned, but the duplicated Core Idea pipeline diagram still diverged (README vs working document) until the 2026-06-18 verification pass reconciled both to one canonical diagram. |
| C5 | Partially accepted (completed in verification pass) | The glossary was added, but repo-wide casing drift remained until the 2026-06-18 verification pass cleaned the core documents (prose `segment graph`, `layer-mask bundle` spelling). Markdown heading title-case is treated as acceptable. |
| C6 | Accepted | Added `docs/open-questions.md`; local open-question sections now point to the central tracker where appropriate. |
| C7 | Accepted | Added glossary. |
| C8 | Partially accepted | Added status metadata to new planning artifacts and adopted a convention: ADR/RFC/milestone/scope/tracker docs carry status; dossiers may remain date-only unless they represent decisions. |
| C9 | Accepted | Clarified `faithful-editable` as a balancing policy, not a sixth export-profile enum. |
| C10 | Accepted | Linked the ADR template from the ADR index and aligned rule wording with the template. |
| D1 | Accepted | Updated VectorEZ in the landscape/index to use the validated official-site dossier instead of stale comparison-table facts. |
| D2 | Accepted | Dossiers for ImageTracer.js, Primitive, LIVE, and Geometrize were added and linked. The DiffVG dossier now cites the primary Li et al. 2020 source, and Im2Vec/DeepSVG are promoted into the main competitor list. |
| D3 | Accepted | Added "as of 2026-06-17" and public/self-reported claim caveats to major commercial dossiers. |
| D4 | Accepted | Minimized small-company personal data in the people/research lineage document; retained named public founder/research lineage only where analytically relevant. |
| D5 | Accepted | Added explicit GPL-family reuse cautions to Potrace and AutoTrace dossiers and ADR 0027. |
| D6 | Accepted | Added Morphea decisions to SAMVG, AmodalSVG, StarVector, VFIG, DiffVG, Primitive, ImageTracer.js, and LIVE dossiers. |
| E1 | Accepted with validation hook | Kept Rust+Python as current direction, added ADR 0028 transport constraints and an M6 revalidation note in ADR 0006. |
| E2 | Accepted | ADR 0008 and the milestone plan now require a small browser/editor compatibility sample early while keeping `resvg` as primary evaluator. |
| E3 | Accepted | Amodal reconstruction now has conservative confidence reporting, visible-remainder fallback, and underdetermined-alternative handling. |
| E4 | Alternative chosen | Added a milestone-scope map in the ADR index instead of editing related-links into every ADR, avoiding noisy churn while preserving navigation. |
| F1 | Accepted | Added Decision Drivers to ADRs 0001-0006. |
| F2 | Accepted | ADR 0008 clarifies that `resvg` can render gradients, while ADR 0009 defers gradient reconstruction. |
| F3 | Accepted | ADR 0004 title and decision language now say "primary visual gate"; the renderer is no longer presented as construction truth. |
| F4 | Accepted | README ADR rule list now matches the template/index requirements. |
| F5 | Accepted | Added a central milestone scope map in the ADR index. |

## Verification Pass

Verification date: 2026-06-18

An independent re-audit checked the Resolution Pass dispositions against the
actual files. Most held and are substantial, but a few were optimistic and the
implementation work introduced new drift. This pass corrects them.

Corrected dispositions:

- **C4 (pipeline diagram)** was marked Accepted, but the duplicated Core Idea
  diagram still diverged. README and the working document now share one
  canonical diagram ending in `renderer-verified optimization -> editable SVG
  scene graph`, with consistent `Raster image` casing.
- **C5 (casing)** added the glossary but left repo-wide drift. The core
  documents were cleaned (prose `segment graph`, `layer-mask bundle` spelling).
- **D2 (missing references)** was partial after the original verification pass:
  Geometrize, the DiffVG primary source, and Im2Vec/DeepSVG promotion still
  needed follow-up. Those follow-ups are now closed below.

New regressions found and fixed:

- **ADR index drift:** ADRs 0031-0041 were added during implementation but were
  missing from the ADR index and milestone scope map. The index now lists all
  41 ADRs, plus an ADR Granularity note recording that 0031-0041 are
  finer-grained validation records and that future implementation-only
  validations should not get their own ADR.
- **Orphan document:** `takeover-from-old-morphea.md` had no inbound links, and
  `implementation-progress.md` / `region-graph-reconstruction-roadmap.md` were
  missing from the README index. All three are now linked.

Also closed in this pass:

- **B3 cross-links:** ADR 0029 is now the explicit versioning umbrella and links
  ADRs 0006/0012/0022/0023 by number; 0012 and 0023 link back to 0029.
- **C6 residue:** `competitor-gap-analysis.md` now links its former "Decisions
  Needed" topics to ADRs 0020-0023.

Follow-ups closed on 2026-06-18:

- **D2 references:** Added a Geometrize dossier and linked it from both
  competitor indexes; added the DiffVG primary source; promoted Im2Vec and
  DeepSVG into the main competitor list.
- **ADR template migration:** Option A was chosen. ADRs 0031-0041 were kept for
  traceability and migrated to the 0001-0030 template with inline `Status`,
  `Date`, `Decision Drivers`, and the standard section order.

No audit follow-ups remain open in [audit-followups.md](audit-followups.md).

A documentation consistency check (`scripts/check_docs_consistency.py`) now runs
in CI to catch ADR index drift, ADR template drift, and dead links
automatically, so these invariants no longer depend on a manual pass.

---

## A. Conceptual Issues (Critical)

### A1. The amodal measurement paradox: the core differentiator is the one case the renderer cannot judge

- **Severity:** High
- **Affected:** [README.md:36](../README.md), [pixel-to-vector-engine-working-document.md:299](../pixel-to-vector-engine-working-document.md), [adr/0004-use-renderer-verified-optimization.md](adr/0004-use-renderer-verified-optimization.md), [ai-models-and-methods.md:226](ai-models-and-methods.md)
- **Problem:** The unique selling point is reconstructing occluded full shapes
  (a circle *behind* a rectangle rather than a remainder contour). ADR 0004
  simultaneously declares the renderer "the source of truth." These collide:
  "circle + rectangle" and "rectangle + visible circle-segment" render
  pixel-identically. The renderer cannot, by construction, verify the added
  value, and on real inputs (no construction ground truth) nothing objectively
  confirms the amodal hypothesis. The documents acknowledge this in passing
  ("multiple SVG scenes can render identically") but never resolve the tension.
  The consequence is that the product's most important value is only measurable
  on *synthetic* fixtures; on real logos, evaluation falls back to soft
  heuristics (node count, topology plausibility).
- **Proposed solution:**
  1. Write an ADR "Evaluating under-determined reconstructions" that states
     explicitly: when render error is tied, selection is decided by a documented
     priority of *non-render* evidence — primitive simplicity, symmetry support,
     continuity behind occluders, editability cost — and records *why* a hidden
     shape was accepted (provenance already exists in `ShapeCandidate`).
  2. Define an "amodal confidence" output and require human-review gating for
     low-confidence amodal decisions instead of silent acceptance.
  3. Separate two metric classes in reports: *render-verifiable* (fidelity,
     topology of visible regions) vs. *construction-only* (amodal IoU, layer
     order) that are only scored where ground truth exists. Make the distinction
     visible in `EvaluationReport` so nobody mistakes synthetic amodal scores
     for real-world guarantees.

### A2. Synthetic-overfitting risk: the generator defines its own "correct" answer

- **Severity:** High
- **Affected:** [evaluation-strategy.md:26](evaluation-strategy.md), [synthetic-test-graphics.md](synthetic-test-graphics.md), [adr/0007-use-synthetic-first-evaluation-corpus.md](adr/0007-use-synthetic-first-evaluation-corpus.md)
- **Problem:** Evaluation is almost entirely synthetic and the *same* generator
  produces both the input and the "correct" construction plus editability ground
  truth. The risk ("synthetic training can overfit if generators are too
  narrow") is mentioned once but synthetic data is still the primary quality
  gate. The engine could become excellent on self-generated patterns and fail on
  real logos *without the metrics showing it*. The distribution of real logos is
  never characterized or compared against the generator distribution, and the
  real-world set is explicitly without editability ground truth, so it cannot
  counterbalance.
- **Proposed solution:**
  1. Add a "distribution coverage" note to the fixture RFC: enumerate the real
     construction patterns the generator must cover (boolean marks, rotational
     symmetry families, stroke topologies, counter/hole motifs) and track which
     are generated vs. missing.
  2. Promote the real-world regression set to a *blocking qualitative gate* for
     releases (even without construction ground truth, render fidelity and
     human "would an editor accept this?" can be scored), so synthetic scores
     can never be the sole signal.
  3. Add a guardrail metric: periodically measure metric drift between synthetic
     and real inputs; a widening gap is the overfitting signal.

### A3. Performance / combinatorial explosion: the biggest unsolved feasibility risk, nowhere quantified

- **Severity:** High
- **Affected:** [shape-recognition-and-ai-pipeline.md:492](shape-recognition-and-ai-pipeline.md), [pixel-to-vector-engine-working-document.md:314](../pixel-to-vector-engine-working-document.md), all milestones
- **Problem:** The whole concept is "generate many competing candidates →
  render each → compare" over a multi-hypothesis proposal bank. This is
  potentially very expensive. The combinatorial risk is named once but **no
  document states any performance, latency, or memory target**, and there is no
  budgeting strategy beyond "graph locality and budgets." For a render-in-the-loop
  engine this is the metric usefulness hinges on; without a target corridor,
  "too slow" is undefinable.
- **Proposed solution:**
  1. Write an ADR "Performance and compute budgets" with target corridors:
     seconds per 512x512 on a defined baseline machine, peak memory, max image
     edge length, max candidates per segment, max render evaluations per image.
  2. Make the candidate search budget a first-class, logged parameter (already
     implied by `editCost`); emit a "budget exhausted / truncated search"
     warning in `EvaluationReport` so silent quality loss is visible.
  3. Add a `perf` metric tier to the CI plan (wall-clock and render-call counts
     per fixture) so regressions in compute are caught like quality regressions.

### A4. No product, user, or delivery context; roadmap has no effort, risk, or critical-path framing

- **Severity:** High
- **Affected:** [README.md](../README.md), [implementation-milestones.md](implementation-milestones.md)
- **Problem:** The planning corpus contains substantial engineering depth, but nowhere: who is the
  user, what is the delivery form (CLI / library / SaaS / editor plugin), what
  defines project success. The extensive competitor analysis implies commercial
  ambition but no document connects vision to market or user need. In parallel,
  milestones M0–M7 are purely sequential **with no effort estimates, no
  per-milestone risk markers, and no critical path**. In practice M4 (amodal
  reconstruction) is a multi-month research effort but is presented like an
  ordinary implementation step, with no fallback if a research milestone does
  not pan out.
- **Proposed solution:**
  1. Add `docs/product-scope.md`: target users, primary use cases, delivery
     form(s), explicit non-users, and 3–5 measurable success criteria (e.g.
     "X% of a real logo set needs zero manual node cleanup in Figma").
  2. Annotate each milestone with: rough effort band (S/M/L/XL), a risk level,
     dependencies, and a "research vs. engineering" tag. Mark which milestones
     are *load-bearing research bets* (M4 amodal, M5 stroke, M6 AI) and give each
     a fallback (e.g. "if amodal completion is unreliable, ship visible-remainder
     output with a flagged uncertainty region").
  3. State the resourcing assumption (solo / small team) so the roadmap's
     realism can be judged.

### A5. The synthetic generator itself is underestimated

- **Severity:** Medium
- **Affected:** [synthetic-test-graphics.md:70](synthetic-test-graphics.md), [synthetic-test-graphics.md:282](synthetic-test-graphics.md), [implementation-milestones.md:53](implementation-milestones.md)
- **Problem:** M1 depends on a generator that not only renders SVGs but emits
  *perfect amodal masks, layer order, centerline geometry, coverage maps, and
  degradations*. That is itself a scene compiler plus renderer — a substantial
  sub-project. "Can start in Python because procedural SVG generation ... is easy
  to iterate" understates this materially, and it sits on the critical path
  before any engine value.
- **Proposed solution:** Split the generator into its own milestone (M1a) with
  explicit deliverables (amodal mask export, centerline export, degradation
  matrix), and start with the *minimum* ground-truth set needed for the first 10
  primitive fixtures (visible mask + primitive params), deferring amodal/stroke
  ground-truth generation until those families are actually exercised.

---

## B. Missing Foundational Decisions

These are absent not just as ADRs but as decisions at all — although several
ADRs already presuppose them.

### B1. Project license and dependency-license policy

- **Severity:** High
- **Affected:** all (no LICENSE, no policy); [tracing-algorithms-and-preprocessing.md:387](tracing-algorithms-and-preprocessing.md), [adr/0017-use-reference-informed-not-reference-driven-design.md:42](adr/0017-use-reference-informed-not-reference-driven-design.md)
- **Problem:** The project reads GPL code (Potrace) and MIT code (VTracer) as
  references and plans to use AI models with heterogeneous licenses (some
  non-commercial). ADR 0017 *requires* per-idea license checks, but the umbrella
  decision is missing. The license determines which reference code and which
  model weights are even admissible — a foundational, early decision.
- **Proposed solution:** Write ADR "Project license and dependency-license
  policy": choose Morphea's license; confirm compatibility of planned deps
  (resvg = MPL-2.0, tiny-skia/image-rs = MIT/Apache); add a rule table for
  reference code (algorithm idea = OK; GPL source copy = not OK unless the
  project accepts GPL); and add a model-license matrix for every model named in
  `ai-models-and-methods.md` (SAM, DINOv2/v3, GroundingDINO, Depth Anything,
  etc.) flagging non-commercial weights.

### B2. Python <-> Rust interop transport

- **Severity:** High
- **Affected:** [adr/0006-use-rust-core-with-python-ai-layer.md:46](adr/0006-use-rust-core-with-python-ai-layer.md), [adr/0006-use-rust-core-with-python-ai-layer.md:72](adr/0006-use-rust-core-with-python-ai-layer.md), [implementation-milestones.md:153](implementation-milestones.md)
- **Problem:** ADR 0006 defines the boundary *data formats* and calls the
  boundary the largest integration risk, but leaves the *transport* open (PyO3
  in-process vs. subprocess/CLI vs. local IPC service vs. files on disk). It also
  promises a WASM path, which is incompatible with in-process PyO3 — an
  unresolved tension.
- **Proposed solution:** Write ADR "Python<->Rust proposal transport." Recommend
  the file/subprocess boundary (proposals as versioned JSON + binary mask/embed
  blobs) precisely because it keeps the deterministic core WASM-compatible and
  AI strictly optional, and state explicitly that in-process bindings are
  rejected to preserve the WASM path. Cross-link from ADR 0006.

### B3. Versioning and compatibility policy for boundary schemas and the CLI/API

- **Severity:** High
- **Affected:** [adr/0006-use-rust-core-with-python-ai-layer.md:46](adr/0006-use-rust-core-with-python-ai-layer.md), [adr/0012-output-layer-mask-bundles-for-review.md:69](adr/0012-output-layer-mask-bundles-for-review.md), [adr/0023-treat-segmentation-corrections-as-graph-edits.md:40](adr/0023-treat-segmentation-corrections-as-graph-edits.md)
- **Problem:** Three ADRs say "must be versioned" without a shared scheme. That
  is the exact recipe for drift across the boundary objects (`SegmentGraph`,
  `LayerMaskBundle`, `CorrectionOperation`, `SceneGraph`, `ExportProfile`).
- **Proposed solution:** Write ADR "Versioning policy for boundary schemas and
  public CLI": a single `schema_version` convention (semantic versioning), a
  breaking-change policy, and a compatibility rule (core must reject unknown
  major versions, tolerate unknown minor fields). Make it the umbrella over ADRs
  0006/0012/0023 and cross-link all three.

### B4. Numeric quality-gate thresholds

- **Severity:** Medium
- **Affected:** [adr/0024-use-multi-metric-quality-gates.md](adr/0024-use-multi-metric-quality-gates.md), [evaluation-strategy.md](evaluation-strategy.md), [implementation-milestones.md:64](implementation-milestones.md)
- **Problem:** ADR 0024 lists metric *categories* but no pass/fail numbers (no
  SSIM/IoU/node-count thresholds). The milestones call these "placeholders."
  Until numbers exist, no gate is CI-effective.
- **Proposed solution:** Mark ADR 0024 explicitly as "thresholds TBD pending
  first measurements," and add a placeholder table in `expected_metrics.json`
  policy with the *metric names and the direction* (max/min) now, filling values
  once M1 produces baseline data. Tie each threshold to a fixture family.

### B5. Error handling, performance, input formats, security

- **Severity:** Medium
- **Affected:** all (absent)
- **Problem:** No decision on: failure behavior (unsupported input, broken
  images, timeouts, panic vs. Result, error taxonomy); supported input formats
  (only "PNG with alpha" is stated as MVP input; JPEG/WebP/GIF/TIFF/AVIF and
  vector input PDF/SVG appear only as degradation tests); and security for
  untrusted input (decompression bombs, XML/SVG entity attacks when re-parsing
  generated SVG through resvg).
- **Proposed solution:** Three short ADRs (or one combined "Runtime contracts"
  ADR): (a) error model and failure taxonomy, linked to the deferred-material /
  unsupported-region classes; (b) supported input formats for MVP and later;
  (c) untrusted-input handling (size limits, SVG entity/XXE hardening, optional
  model sandboxing). Performance targets are covered by A3.

---

## C. Consistency and Redundancy

No dead links exist (all 96 internal links resolve; CLI commands and
export-profile lists are consistent; the ADR status index matches the files).
The real problems are diverging duplicates — the same content in several places,
already drifted apart.

### C1. Three different MVP primitive lists

- **Severity:** High
- **Affected:** [README.md:125](../README.md), [pixel-to-vector-engine-working-document.md:412](../pixel-to-vector-engine-working-document.md), [adr/0009-use-shape-first-mvp-scope.md:29](adr/0009-use-shape-first-mvp-scope.md)
- **Problem:** README lists circles/ellipses/rectangles/rounded-rectangles/
  polygons (5). The working document omits rounded rectangles but adds straight
  segments/arcs/corners. ADR 0009 adds stars/rings. Three documents, three
  primitive sets for "the same MVP."
- **Proposed solution:** Make ADR 0009 the single source of truth for the MVP
  primitive set; reduce README and the working document to a one-line pointer to
  ADR 0009 instead of restating their own lists.

### C2. README omits the LayerMaskBundle stage from the MVP

- **Severity:** High
- **Affected:** [README.md:119](../README.md), [pixel-to-vector-engine-working-document.md:408](../pixel-to-vector-engine-working-document.md), [implementation-milestones.md:72](implementation-milestones.md)
- **Problem:** The LayerMaskBundle review/debug output is the *second* MVP item
  in the working document and a dedicated milestone (M2, *before* the
  vectorizer), but the README MVP scope omits it entirely — the central early
  reviewable output is missing from the most visible document.
- **Proposed solution:** Add the layer-mask bundle stage to the README MVP list,
  and note the ordering (bundle before final SVG), matching M2.

### C3. MVP metric lists diverge

- **Severity:** Medium
- **Affected:** [README.md:129](../README.md), [pixel-to-vector-engine-working-document.md:417](../pixel-to-vector-engine-working-document.md)
- **Problem:** README has 5 metrics including file size; the working document has
  9 metrics without file size but with five geometry metrics. 
- **Proposed solution:** Align to one canonical MVP metric list (recommended:
  the working-document set plus file size), or mark the README as an explicit
  abbreviated overview that points to the full list.

### C4. Pipeline diagram duplicated with diverging final steps

- **Severity:** Medium
- **Affected:** [README.md:24](../README.md), [pixel-to-vector-engine-working-document.md:26](../pixel-to-vector-engine-working-document.md)
- **Problem:** README ends "renderer-verified optimization -> editable SVG scene
  graph"; the working document ends "render/compare optimization loop ->
  simplification and SVG export." Plus casing drift ("Raster image" vs. "Raster
  Image").
- **Proposed solution:** Keep one canonical diagram (working document), have the
  README reference it or reproduce it verbatim from a single included source.

### C5. Terminology / casing drift for boundary objects

- **Severity:** Medium
- **Affected:** repo-wide; e.g. [README.md:27](../README.md), [pixel-to-vector-engine-working-document.md:48](../pixel-to-vector-engine-working-document.md), [evaluation-strategy.md:359](evaluation-strategy.md)
- **Problem:** `SegmentGraph` / `Segment Graph` / `segment graph`;
  `LayerMaskBundle` in four spellings; similar drift for `SceneGraph`,
  `ShapeCandidate`, `EvaluationReport`, `EffectiveResolutionModel`.
- **Proposed solution:** Adopt one convention — `TypeName` in backticks for the
  type, "lower case phrase" in prose, `snake_case` only for JSON fields — and
  state it once in a short glossary (see C7). Mark the boundary-object list in
  the working document (lines 46–58) as the canonical source.

### C6. Scattered, partly stale open questions

- **Severity:** Low
- **Affected:** [pixel-to-vector-engine-working-document.md:392](../pixel-to-vector-engine-working-document.md), [evaluation-strategy.md:416](evaluation-strategy.md), [rfc-synthetic-fixture-corpus.md:430](rfc-synthetic-fixture-corpus.md), [synthetic-test-graphics.md:363](synthetic-test-graphics.md), [competitor-gap-analysis.md](competitor-gap-analysis.md)
- **Problem:** ~24 "Open Questions / Decisions" across five documents, tracked
  nowhere centrally. Some are already answered but not updated — e.g. working
  document "Open Decisions" #4 (primitives -> paths) is decided by ADR 0022, #5
  (which AI) by `ai-models-and-methods.md`. Positively, the four "Decisions
  Needed" in `competitor-gap-analysis.md` *are* implemented as ADRs 0020–0023 —
  just not back-linked.
- **Proposed solution:** Create `docs/open-questions.md` as a single tracked
  list (id, question, owning doc, status, resolving ADR). Close the stale ones
  in the source documents with a pointer to the resolving ADR.

### C7. No glossary / canonical term definitions

- **Severity:** Low
- **Affected:** repo-wide
- **Problem:** Many domain terms (amodal, latent gap, deferred material,
  effective resolution, evidence-preserving) and the casing drift above have no
  single definition source.
- **Proposed solution:** Add `docs/glossary.md` defining each term once and the
  canonical spelling/casing of every boundary object; link it from the README.

### C8. Metadata convention inconsistent

- **Severity:** Low
- **Affected:** [README.md](../README.md), [pixel-to-vector-engine-working-document.md:3](../pixel-to-vector-engine-working-document.md), most `docs/` files
- **Problem:** All `docs/` files carry `Date:`; only `implementation-milestones.md`
  and `rfc-synthetic-fixture-corpus.md` carry `Status:`; the README carries
  neither; the working document has `Date:` but no `Status:`.
- **Proposed solution:** Decide one convention (recommended: every planning doc
  carries `Date:` and `Status:`) and apply it, or document that only RFC/ADR/
  milestone docs carry `Status:`.

### C9. `faithful-editable` presented like a sixth profile

- **Severity:** Low
- **Affected:** [README.md:83](../README.md), [pixel-to-vector-engine-working-document.md:353](../pixel-to-vector-engine-working-document.md)
- **Problem:** The profile enum is faithful/editable/semantic/tiny/hybrid (5),
  but "faithful-editable" is named as "the default target" without clarifying it
  is a default policy/combination, not a sixth enum value.
- **Proposed solution:** Add one clarifying sentence where it first appears, and
  reference the canonical profile list (ADR 0022).

### C10. `0000-template.md` is orphaned

- **Severity:** Low
- **Affected:** [adr/0000-template.md](adr/0000-template.md), [adr/README.md](adr/README.md)
- **Problem:** The ADR template is linked by no document (acceptable for a
  template, but the ADR README does not point to it).
- **Proposed solution:** Reference `0000-template.md` from the "Rules" section of
  the ADR README so new-ADR authors find it.

---

## D. Competitor and Research

The factual basis is unusually solid (all spot-checked hard facts confirmed).
Weaknesses:

### D1. VectorEZ version/price contradiction

- **Severity:** High
- **Affected:** [competitors.md:15](competitors.md), [competitors/vectorez.md:52](competitors/vectorez.md)
- **Problem:** The overview says "v1.0.2, $22"; the dossier says "v1.0.12, ~$21,
  June 2026." The overview is stale.
- **Proposed solution:** Update `competitors.md` to the dossier values, or mark
  the comparison table as a dated snapshot superseded by the dossier.

### D2. Missing, on-topic references

- **Severity:** High
- **Affected:** [competitors.md](competitors.md), [competitors/README.md](competitors/README.md), [research-branches.md:265](research-branches.md)
- **Problem:** **Geometrize / Primitive** (fogleman) are absent — exactly at the
  core theme of "primitive fitting / primitive ratio." **ImageTracer.js** is
  absent. **LIVE** (layer-wise image vectorization), **Im2Vec**, and **DeepSVG**
  exist only as one-liners in `research-branches.md`, not in the main list —
  although LIVE is the direct SOTA comparison for layer inference. A
  centerline-focused baseline (Scan2CAD/WinTopo class) is missing although
  centerline is declared a top differentiator.
- **Proposed solution:** Add dossiers for Geometrize/Primitive and ImageTracer.js;
  add LIVE/Im2Vec/DeepSVG to `competitors.md` "Research and Emerging Methods"
  (LIVE deserves its own dossier); add at least one centerline-specialist
  comparison; add the DiffVG primary source (Li et al. 2020) to its own dossier,
  which currently cites everything except its namesake.

### D3. Time-sensitive marketing numbers stated as facts

- **Severity:** Medium
- **Affected:** [competitors/canva-svg-converter.md:44](competitors/canva-svg-converter.md), [competitors/recraft.md:31](competitors/recraft.md), [competitors/kittl.md:52](competitors/kittl.md), [competitors/vectorizer-ai.md](competitors/vectorizer-ai.md)
- **Problem:** Canva "220M MAU," Recraft "V4/V4.1," Kittl "$45M" appear without a
  dated source; "proprietary Vector Graph" of Vectorizer.AI is sometimes stated
  affirmatively rather than as a claim (the dossier itself is appropriately
  cautious).
- **Proposed solution:** Append "(as of date, source)" or "self-reported" to all
  vanity metrics; use "claims / positioned as" consistently for unverifiable
  competitor internals, matching the dossier's own caution.

### D4. GDPR / personal-data minimization

- **Severity:** Medium
- **Affected:** [people-and-research-lineage.md:155](people-and-research-lineage.md), [competitors/vectorez.md:66](competitors/vectorez.md)
- **Problem:** The lineage document is methodologically exemplary but names full
  names of individuals at very small firms from public registries — borderline
  for an internal competitive document re data minimization.
- **Proposed solution:** For micro-firms, reduce to role ("President, per French
  company registry") without the full name unless the name is analytically
  necessary; repeat confidence flags in the lineage doc, not only in dossiers.

### D5. GPL contamination risk not flagged at the reuse site

- **Severity:** Medium
- **Affected:** [competitors/README.md:136](competitors/README.md), [competitors/potrace.md](competitors/potrace.md), [competitors/autotrace.md](competitors/autotrace.md)
- **Problem:** The research queue plans "clone and inspect VTracer source," but
  Potrace/AutoTrace are GPL — adopting an idea is fine, copying code is not, and
  no warning marks this. (Depends on B1.)
- **Proposed solution:** Add a one-line license caution next to any "inspect
  source" task and link the license policy (B1). Add the missing AutoTrace repo/
  license facts so the dossier meets its own template.

### D6. Research dossiers are to-do lists, not extracted findings

- **Severity:** Low
- **Affected:** [competitors/samvg.md](competitors/samvg.md), [competitors/amodalsvg.md](competitors/amodalsvg.md), [competitors/starvector.md](competitors/starvector.md), [competitors/diffvg.md](competitors/diffvg.md)
- **Problem:** Several research dossiers are "read paper / inspect" task lists,
  not conclusions; it is unclear which concrete idea is adopted. (Acceptable
  pre-code, but not decision-ready.)
- **Proposed solution:** Add one field per research dossier: "Decision for
  Morphea: adopt / adapt / reject — because ...", mirroring the strong
  "Morphea Takeaways" sections the commercial dossiers already have.

---

## E. Risky Individual Decisions

### E1. Tech lock-in accepted before validation

- **Severity:** High
- **Affected:** [adr/0006-use-rust-core-with-python-ai-layer.md](adr/0006-use-rust-core-with-python-ai-layer.md), [adr/0004-use-renderer-verified-optimization.md](adr/0004-use-renderer-verified-optimization.md), [adr/README.md](adr/README.md)
- **Problem:** ADR 0006 cements a permanent two-runtime architecture on day zero
  as "Accepted," while its foundation (ADR 0004) is only "Proposed." Almost all ADRs
  were accepted the same day with no code or validation, so the "Accepted"
  status carries little information.
- **Proposed solution:** Either downgrade 0006 to "Proposed" until a validating
  milestone, or add an explicit "validate-by M6" condition to its Consequences;
  name the WASM-vs-Python tension (see B2). Repurpose `Date:` as last-status-
  change date so future supersede/re-accept events become visible.

### E2. resvg as metric truth, but the product target is browser/editor SVG

- **Severity:** Medium
- **Affected:** [adr/0008-use-resvg-as-canonical-evaluation-renderer.md](adr/0008-use-resvg-as-canonical-evaluation-renderer.md)
- **Problem:** ADR 0008 ties evaluation to one renderer's feature gaps; browser
  parity is deferred to M7; editability is never validated against real editors
  (Figma/Illustrator/Inkscape) although "fewer cleanup steps in real vector
  editors" is a core goal.
- **Proposed solution:** Add a small browser/editor parity sample from the MVP
  (not M7) — a handful of Golden fixtures rendered in a browser and opened in one
  editor — as an early-warning signal that the metric truth has not drifted from
  viewer/editor reality.

### E3. Dependence on very young research for the core differentiator

- **Severity:** Medium
- **Affected:** [ai-models-and-methods.md:206](ai-models-and-methods.md), [research-branches.md:215](research-branches.md), [competitors/amodalsvg.md](competitors/amodalsvg.md)
- **Problem:** The core differentiator leans on AmodalSVG (arXiv April 2026, ~2
  months old) and SAM 3 — unproven / unreproduced.
- **Proposed solution:** Add an explicit risk note and a deterministic fallback
  for amodal reconstruction (visible-remainder output with flagged uncertainty)
  so the MVP does not block on unreproduced research; treat amodal AI as an
  optional proposal source per the existing "AI proposes, core decides" rule.

### E4. No cross-references between 25 tightly coupled ADRs

- **Severity:** Low
- **Affected:** all `docs/adr/*.md`
- **Problem:** No ADR references another by number, although dependencies are
  strong (0024 refines 0004; 0009 vs. 0008 on gradients; 0013/0016 build on
  0014; 0012/0023 are the objects 0006 must version; 0020 ordering vs. 0009).
  No supersede basis exists.
- **Proposed solution:** Add a "Related ADRs:" line to each ADR. This exposes the
  de-facto dependency structure and is the prerequisite for supersede hygiene.

---

## F. ADR-Specific Detail Findings

### F1. "Decision Drivers" section missing in ADRs 0001–0006

- **Severity:** Medium
- **Affected:** [adr/0001](adr/0001-use-english-as-working-language.md)–[adr/0006](adr/0006-use-rust-core-with-python-ai-layer.md), [adr/0000-template.md:10](adr/0000-template.md)
- **Problem:** The template makes "Decision Drivers" a section; it is present
  from 0008 on but missing in 0001–0006, including the consequential Rust/Python
  decision (0006).
- **Proposed solution:** Backfill a Decision Drivers section in 0001–0006; the
  drivers are usually already implicit in the Context and only need extraction.

### F2. Gradient MVP scope wording collides between 0008 and 0009

- **Severity:** Medium
- **Affected:** [adr/0008-use-resvg-as-canonical-evaluation-renderer.md:36](adr/0008-use-resvg-as-canonical-evaluation-renderer.md), [adr/0009-use-shape-first-mvp-scope.md:36](adr/0009-use-shape-first-mvp-scope.md)
- **Problem:** 0008 lists "basic gradients" in the initial export scope; 0009
  defers "gradient reconstruction." Not a hard contradiction (rendering vs.
  reconstruction) but the wording reads as a conflict.
- **Proposed solution:** In 0008, clarify "gradient *rendering* exists in resvg
  but gradient *reconstruction* is out of MVP scope per ADR 0009," and cross-link.

### F3. "Source of truth" assigned twice without coordination

- **Severity:** Medium
- **Affected:** [adr/0004-use-renderer-verified-optimization.md:14](adr/0004-use-renderer-verified-optimization.md), [adr/0024-use-multi-metric-quality-gates.md:38](adr/0024-use-multi-metric-quality-gates.md)
- **Problem:** 0004 calls renderer-verified optimization "the source of truth";
  0024 says render comparison is only one required gate and must not pass
  structurally wrong results. 0024 materially refines 0004 without naming it.
- **Proposed solution:** Have 0024 explicitly reference and refine 0004; finalize
  0004's status so a "Proposed" ADR does not carry accepted dependents. (Ties to
  A1.)

### F4. README rule list does not match the template sections

- **Severity:** Low
- **Affected:** [adr/README.md:12](adr/README.md), [adr/0000-template.md](adr/0000-template.md)
- **Problem:** The README lists "context, decision drivers, consequences,
  alternatives" but omits Decision and Date, while the template has both.
- **Proposed solution:** Sync the README rule list to the actual template
  headings (Status, Date, Context, Decision Drivers, Decision, Consequences,
  Alternatives).

### F5. Broad, ambitious scope fixed as "Accepted" with no scope-to-milestone map

- **Severity:** Low
- **Affected:** [adr/0010](adr/0010-model-negative-space-and-cutouts-explicitly.md)–[adr/0023](adr/0023-treat-segmentation-corrections-as-graph-edits.md)
- **Problem:** ADRs 0010–0023 cement a very ambitious feature set (amodal masks,
  boolean reconstruction, transformed primitive families, centerline strokes,
  latent subpixel gaps, letterform grouping without OCR). Each is defended; all
  as "Accepted" pre-code is high delivery risk with no prioritization clamp.
- **Proposed solution:** Add a "scope map" (in the ADR README or a meta-ADR)
  mapping ADRs 0010–0023 to milestones M0–M7, signalling what is binding *now*
  vs. *later*. No content rollback needed.

---

## Prioritized Action Plan

**Immediate — umbrella decisions (block expensive later rework):**

1. ADR: project & dependency license (B1) — gates which reference code/model
   weights are admissible.
2. ADR: Python<->Rust transport + WASM compatibility (B2).
3. ADR: versioning policy for boundary schemas & CLI (B3).
4. Consolidate MVP scope: ADR 0009 as single source of truth; trim README/
   working document to pointers (C1, C2, C3, C4).

**Conceptual — decide before implementation takes a wrong path:**

5. ADR: evaluating under-determined / amodal reconstructions (A1, F3).
6. Address synthetic-overfitting with a real-world blocking gate and coverage
   tracking (A2).
7. ADR: performance and compute budgets; add a `perf` CI tier (A3).
8. Add `docs/product-scope.md` and annotate milestones with effort/risk/
   critical-path and research fallbacks (A4, A5, E3).

**Hygiene — cheap, high cleanup value:**

9. Mark quality gates "TBD pending data" (B4); add error/input/security ADR(s)
   (B5).
10. Backfill Decision Drivers in 0001–0006 (F1); add "Related ADRs:" lines (E4);
    reconcile 0008/0009 and 0004/0024 wording (F2, F3); add scope map (F5).
11. Casing convention + glossary (C5, C7); central open-questions tracker and
    close stale ones (C6); metadata convention (C8); clarify `faithful-editable`
    (C9); link the ADR template (C10).
12. Fix VectorEZ and add missing references (D1, D2); date vanity metrics (D3);
    minimize personal data (D4); flag GPL reuse (D5); add adopt/adapt/reject
    fields to research dossiers (D6); early browser/editor parity sample (E2).

---

## Finding Index

| ID | Title | Severity |
| --- | --- | --- |
| A1 | Amodal measurement paradox | High |
| A2 | Synthetic-overfitting risk | High |
| A3 | Performance / combinatorial explosion not quantified | High |
| A4 | No product/user context; roadmap without estimates | High |
| A5 | Synthetic generator underestimated | Medium |
| B1 | Project & dependency license policy missing | High |
| B2 | Python<->Rust interop transport undecided | High |
| B3 | Versioning policy missing | High |
| B4 | Numeric quality-gate thresholds missing | Medium |
| B5 | Error handling / input formats / security undecided | Medium |
| C1 | Three different MVP primitive lists | High |
| C2 | README omits LayerMaskBundle MVP stage | High |
| C3 | MVP metric lists diverge | Medium |
| C4 | Pipeline diagram duplicated and diverged | Medium |
| C5 | Boundary-object casing drift | Medium |
| C6 | Scattered, partly stale open questions | Low |
| C7 | No glossary | Low |
| C8 | Metadata convention inconsistent | Low |
| C9 | `faithful-editable` presented as a profile | Low |
| C10 | ADR template orphaned | Low |
| D1 | VectorEZ version/price contradiction | High |
| D2 | Missing competitor/research references | High |
| D3 | Vanity metrics stated as facts | Medium |
| D4 | GDPR / personal-data minimization | Medium |
| D5 | GPL contamination not flagged at reuse site | Medium |
| D6 | Research dossiers are to-do lists | Low |
| E1 | Tech lock-in accepted before validation | High |
| E2 | resvg metric truth vs. browser/editor target | Medium |
| E3 | Dependence on very young research | Medium |
| E4 | No cross-references between ADRs | Low |
| F1 | Decision Drivers missing in 0001–0006 | Medium |
| F2 | Gradient MVP wording collision 0008/0009 | Medium |
| F3 | "Source of truth" assigned twice | Medium |
| F4 | ADR README rule list vs. template mismatch | Low |
| F5 | No scope-to-milestone map | Low |
