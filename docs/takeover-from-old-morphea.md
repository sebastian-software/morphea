# Takeover Plan from the old Morphea workspace

Date: 2026-06-18
Status: Proposed takeover plan

## Context

`/Users/sebastian/Workspace/morphea2` is the correct target repository for the new Rust-first Morphea implementation. `/Users/sebastian/Workspace/morphea` is the older implementation and was touched accidentally during the previous work stream.

The old repository contains useful research, fixtures, benchmarks, and some implementation ideas. It should not become the base for `morphea2`, because its active implementation is Python-heavy, uses different CLI and schema conventions, and carries roadmap history that would confuse the new milestone structure.

The goal of this takeover pass is therefore selective salvage:

- copy only artifacts that are still valid as-is;
- stage raw media only when it can save fixture-generation time;
- port implementation ideas into the new Rust architecture manually;
- keep old benchmark and AI machinery as reference material until the target repo has the matching contract;
- avoid changing the old workspace.

## Decision

Do not restart the implementation from scratch and do not bulk-copy the old repository.

Use `morphea2` as canonical, then perform a small number of explicit takeover slices. Each slice should be a normal Conventional Commit and should preserve the new repository contracts:

- Rust core is authoritative for deterministic execution.
- Python is reserved for research, fixture generation, and optional AI proposal providers.
- Durable schemas use the `morphea2` schema style.
- Golden fixtures use `manifest.json`, not the old `fixture.json`.
- ADR numbering and wording stay in the `morphea2` ADR sequence.
- Documentation stays in English.

## Copy as-is

Only one old documentation artifact is strong enough to copy directly:

| Old path | Target path | Why |
| --- | --- | --- |
| `/Users/sebastian/Workspace/morphea/docs/region-graph-reconstruction-roadmap.md` | `/Users/sebastian/Workspace/morphea2/docs/region-graph-reconstruction-roadmap.md` | It captures the region-first reset clearly and does not need the old Python implementation to remain useful. It should become a planning/reference document, not a replacement for `docs/implementation-milestones.md`. |

If copied, add a short note at the top that it was salvaged from the old workspace and may need follow-up alignment with `morphea2` schema names.

## Copy only as raw fixture media

These old fixture folders contain useful rendered source media. They can be copied as raw material, but they are not valid `morphea2` Golden fixtures until their metadata is converted.

Copy only `source.svg`, `input-512.png`, `input-256.png`, and `preview.png` at first:

| Old fixture | Why it is useful | Target status |
| --- | --- | --- |
| `fixtures/golden/background-ignore-white-circle` | Background/ignore-color behavior. | Staged raw fixture media only. |
| `fixtures/golden/group-lettering-bars` | Letterform-like grouping without OCR. | Staged raw fixture media only. |
| `fixtures/golden/group-repeated-dots` | Repetition and grouping. | Staged raw fixture media only. |
| `fixtures/golden/layer-cutout-circle-in-square` | Negative space and cutout topology. | Best first manual conversion candidate. |
| `fixtures/golden/primitive-diagonal-stroke` | Stroke-centerline reconstruction. | Staged raw fixture media only. |
| `fixtures/golden/primitive-horizontal-stroke` | Axis-aligned stroke reconstruction. | Staged raw fixture media only. |
| `fixtures/golden/primitive-vertical-stroke` | Axis-aligned stroke reconstruction. | Staged raw fixture media only. |
| `fixtures/golden/primitive-filled-hexagon` | Polygon primitive recovery. | Staged raw fixture media only. |

Do not copy their old `fixture.json`, `ground_truth.json`, or `expected_metrics.json` directly. Those files use old assumptions and need conversion into the current `morphea2` schema.

## Manual ports

These artifacts should be mined for behavior and tests, then rewritten into the target architecture.

| Old path | Target landing area | Takeover rule |
| --- | --- | --- |
| `src/morphea/region_graph.py` | `crates/morphea-core/src/schema.rs`, `raster.rs`, `vectorize.rs`, and likely a future `region_graph.rs` | Port concepts and test cases, not Python code. |
| `tests/test_region_graph.py` | Rust unit tests in `morphea-core` | Use as acceptance examples for positive regions, negative holes, cutouts, packaging decisions, and render gates. |
| `docs/synthetic-corpus/region-graph-basic/` | New Rust/Golden fixture plan | Recast as `morphea2` fixture families after one manual cutout fixture passes. |
| `src/morphea/synthetic_corpus.py` and `tests/test_synthetic_corpus.py` | Future fixture generator work | Mine generator coverage and corpus ideas only. Keep the target generator schema-first and deterministic. |

The first implementation-oriented takeover should be the region-graph path:

1. Add a small Rust `RegionGraph` data model.
2. Add tests equivalent to the most useful old `test_region_graph.py` cases.
3. Implement deterministic extraction against existing `morphea2` raster evidence.
4. Convert `layer-cutout-circle-in-square` into a valid target Golden fixture.
5. Add a minimal `region_graph_basic` fixture family only after the first fixture is green.

## Reference only

These old areas are useful history, but should not be imported into active `morphea2` code or docs without a specific redesign:

| Old path or area | Why reference-only |
| --- | --- |
| `README.md` | The target README already describes the new Rust-first architecture and should not be overwritten. |
| `docs/milestones.md` | Useful for the M29 region-graph reset and implemented-baseline history, but not canonical for the new M0-M7 plan. |
| `docs/primitive-quality-roadmap.md`, `docs/freeform-arc-*`, `docs/fake-logo-wordmark-roadmap.md` | Valuable benchmark history, but mostly superseded or too tied to old implementation shape. |
| `docs/real-image-promotion-v10-roadmap.md` and `docs/superpowers/specs/*` | Strong quality doctrine, but linked to old real-image suite machinery. Extract principles later. |
| `docs/ai-in-morphea.md`, `docs/mlx-*`, `docs/ai-evidence-gallery.md` | Useful for AI/MLX posture. The current target docs already have a broader AI methods plan. |
| `docs/vectorizer-comparison.md` and old vectorizer-comparison artifacts | Reference for benchmark framing, but target competitor dossiers are newer and cleaner. |
| `docs/source-audits/streamline-icons.md` and `assets/source-candidates/streamline/` | Useful provenance and license notes. Do not import until a cleared external-source fixture policy exists. |
| `assets/curated/fake-logo-set/` | Interesting benchmark material, but not target Golden data without provenance, schema conversion, and explicit legal/research policy. |
| `site/assets/primitive-quality/` | Generated report artifacts, not source-of-truth fixtures. |

## Keep out

Do not import these into `morphea2`:

- `.venv/`
- `.venv-mlx-sam/`
- `target/`
- `checkpoints/`
- `__pycache__/`
- old generated run directories
- old ADR directory as a whole
- old Python test suite as active tests
- old Python CLI as the target CLI

The old ADR directory in particular must not be copied wholesale. The new repository already has its own ADR sequence. Old ADRs can be mined for missing decision rationale, but any adopted decision should be rewritten as a new `morphea2` ADR with alternatives and rejection rationale.

## Risks

| Risk | Mitigation |
| --- | --- |
| Copying old code reintroduces the Python-heavy architecture. | Treat old implementation as pseudocode and tests, not as source. |
| Fixture metadata looks compatible but is semantically different. | Copy media first, then regenerate or hand-author target metadata. |
| Old docs conflict with the new M0-M7 implementation plan. | Import only standalone reference docs, and cross-link rather than replace target docs. |
| ADR numbering conflicts. | Never copy old ADRs directly. Create new ADRs only when a current architecture decision changes. |
| Asset provenance is unclear. | Keep external-source and generated benchmark assets out until documented. |
| Salvage work stalls implementation. | Limit takeover to a few slices, then return to the milestone plan. |

## Recommended takeover sequence

1. Commit this takeover plan.
2. Finish or commit the current in-progress `morphea2` AI proposal report slice separately, so salvage work does not mix with active M6 changes.
3. Copy the region-graph roadmap as a standalone reference doc.
4. Add a short note in `docs/implementation-progress.md` that region-graph reconstruction is a planned M4/M7-aligned evidence path, not a replacement for the current M0-M7 order.
5. Stage raw media for `layer-cutout-circle-in-square` only.
6. Convert that fixture into valid `morphea2` metadata.
7. Add the first Rust `RegionGraph` schema and tests based on the old Python acceptance cases.
8. Port deterministic region extraction behavior incrementally.
9. Stop broad migration. Continue normal milestone implementation.

## Non-goals

- Do not preserve old commit history.
- Do not make old `morphea` build green.
- Do not retrofit the old Python code into `morphea2`.
- Do not import broad benchmark assets before provenance and schema conversion are clear.
- Do not let salvage work change the core priority: high-quality icon/logo/flat-graphic reconstruction first.

