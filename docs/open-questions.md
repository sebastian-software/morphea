# Open Questions

Date: 2026-06-18
Status: Proposed

This file is the central tracker for open planning questions. Source documents may keep local notes, but durable open questions should be mirrored here with status and resolution links.

| ID | Question | Status | Resolution / Next Step |
| --- | --- | --- | --- |
| OQ-001 | Which sources are the gold-standard test set? | Partially answered | Synthetic Golden fixtures first; real-world qualitative gate still needs curation. See `docs/rfc-synthetic-fixture-corpus.md` and `docs/product-scope.md`. |
| OQ-002 | Should raster fallback be allowed? | Answered | Yes, via explicit profiles and deferred-material/raster-unsuitable labels. See ADR 0009 and ADR 0022. |
| OQ-003 | How strict should max node/path counts be? | Open | Threshold names exist; numeric values are TBD after M1 baseline data. |
| OQ-004 | Should primitives remain semantic or be normalized to paths? | Answered | Internal scene reconstruction preserves semantics; export profiles decide serialization. See ADR 0022. |
| OQ-005 | Which AI component should be used first? | Open | AI remains optional until M6; deterministic core must not depend on a specific model. |
| OQ-006 | Should the engine become interactive? | Deferred | Correction operations are modeled now; UI is later. See ADR 0023. |
| OQ-007 | Which browser/editor compatibility checks are needed? | Partially answered | Add a small MVP browser/editor parity sample as an early warning check, while keeping `resvg` as the primary evaluator. See ADR 0008. |
| OQ-008 | Which perceptual metric beyond pixel/edge/OKLab is worth adding? | Open | Decide after initial M1/M3 reports show failure modes. |
| OQ-009 | How strict should synthetic ground truth be when multiple SVG constructions are equivalent? | Answered | Separate render-verifiable and construction-only metrics; use documented tie-breakers and report accepted alternatives. See ADR 0025. |
| OQ-010 | Should committed Golden PNGs use Git LFS once the set grows? | Open | Keep normal files for first small Golden batch; revisit once file size is known. |
| OQ-011 | Should the generator start in Python or Rust? | Answered for now | Start in Python for iteration; Rust consumes stable artifacts. Revisit once schemas stabilize. |
| OQ-012 | How many masks should be committed? | Open | Commit selected masks only when needed for review/regression; generate the rest deterministically. |
