# Open Questions

Date: 2026-06-18
Status: Active

This file is the central tracker for open planning questions. Source documents may keep local notes, but durable open questions should be mirrored here with status and resolution links.

| ID | Question | Status | Resolution / Next Step |
| --- | --- | --- | --- |
| OQ-001 | Which sources are the gold-standard test set? | Partially answered | Synthetic Golden fixtures first; `fixtures/qualitative/manifest.json` plus `morphea fixtures qualitative-check` now define the real-world qualitative gate contract, but approved real-world samples still need source/license curation. See `docs/rfc-synthetic-fixture-corpus.md` and `docs/product-scope.md`. |
| OQ-002 | Should raster fallback be allowed? | Answered | Yes, via explicit profiles and deferred-material/raster-unsuitable labels. See ADR 0009 and ADR 0022. |
| OQ-003 | How strict should max node/path counts be? | Partially answered | Editable smoke now defaults to `max_path_count = 16` and `max_node_count = 64`; baseline-vectorize gates also carry per-fixture thresholds. Broader product thresholds still need calibration as real and degraded fixtures arrive. |
| OQ-004 | Should primitives remain semantic or be normalized to paths? | Answered | Internal scene reconstruction preserves semantics; export profiles decide serialization. See ADR 0022. |
| OQ-005 | Which AI component should be used first? | Answered for now | The first component is the schema/file boundary: `AiProposalBundle`, `morphea ai validate-proposals`, the empty Python provider, and report-only eval import. Do not choose a real model/provider until concrete ablation inputs show where AI proposals would help. |
| OQ-006 | Should the engine become interactive? | Deferred | Correction operations are modeled now; UI is later. See ADR 0023. |
| OQ-007 | Which browser/editor compatibility checks are needed? | Partially answered | `resvg` remains the core gate renderer, but `vectorize smoke` now runs deterministic SVG compatibility checks for SVG root presence, raster embeds, external references, scripts, inline event handlers, `foreignObject`, and external `url(...)` resources, plus a small manual `compatibility_sample.html`. A real browser/editor matrix remains deferred. See ADR 0008. |
| OQ-008 | Which perceptual metric beyond pixel/edge/OKLab is worth adding? | Research later | Do not choose a new perceptual metric now. Revisit with concrete Golden or real-world failure cases that pixel, edge, topology, and editability metrics do not explain well enough. |
| OQ-009 | How strict should synthetic ground truth be when multiple SVG constructions are equivalent? | Answered | Separate render-verifiable and construction-only metrics; use documented tie-breakers and report accepted alternatives. See ADR 0025. |
| OQ-010 | Should committed Golden PNGs use Git LFS once the set grows? | Answered for now | Do not use Git LFS for the current 76-fixture Golden corpus. Revisit before adding substantially larger generated matrices, real-world image-heavy artifacts, or large mask sets. |
| OQ-011 | Should the generator start in Python or Rust? | Answered for now | The committed deterministic generator is Rust-first because it shares the pinned `resvg` renderer with evaluation. Python remains reserved for research generators and AI proposal providers. |
| OQ-012 | How many masks should be committed? | Answered for now | The current Golden seed commits selected visible masks needed for review and regression. Continue generating non-promoted masks into `target/` until a fixture is promoted. |
| OQ-013 | Which CI smoke tier is authoritative? | Answered | GitHub Actions is the current CI host. The `Docs consistency` job runs `scripts/check_docs_consistency.py`; the `Smoke` workflow runs `cargo fmt --check`, `cargo clippy --workspace --all-targets --all-features`, `cargo test --workspace`, deterministic fixture drift checking, qualitative review manifest checking, `eval smoke --baseline-vectorize`, `analyze smoke`, and `vectorize smoke --profile editable`, then uploads the batch reports, fixture reports, and compatibility sample. Next CI work is hardening or adding generated/perf tiers, not choosing the host. |
| OQ-014 | Which region-graph expansion should come next? | Answered for now | RegionGraph evidence is now integrated into eval/vectorize artifacts and `morphea analyze region-graph`. Further expansion should broaden topology/layer cases only when the current Golden smoke gates stay green, rather than adding a separate benchmark CLI first. |
