# Audit Follow-Ups

Date: 2026-06-18
Status: Resolved

These are the remaining tracked items from the planning audit
([planning-audit.md](planning-audit.md), Verification Pass). Each item has
context, concrete tasks, acceptance criteria, and affected files so it can be
worked independently and then re-reviewed against the audit.

When an item is finished, flip its status here, summarize the change in the
audit Verification Pass, and make sure `scripts/check_docs_consistency.py` still
passes.

---

## D2: Missing competitor and research references

Status: Closed

### Context

The competitor/research corpus is strong but has known gaps. `Primitive`
(fogleman), `ImageTracer.js`, and `LIVE` already have dossiers. Three references
are still missing or incomplete:

1. **Geometrize** — a primitive-approximation tool (geometrize.co.uk), conceptually
   adjacent to `Primitive` and directly relevant to Morphea's "primitive
   fitting / primitive ratio" theme. Currently mentioned nowhere, including in
   `docs/competitors/primitive.md`.
2. **DiffVG primary source** — `docs/competitors/diffvg.md` cites surrounding
   work (the vectorization review and VectorFusion) but not the DiffVG paper
   itself: Li, Lukáč, Gharbi, Ragan-Kelley, *Differentiable Vector Graphics
   Rasterization for Editing and Learning*, SIGGRAPH Asia 2020. Project page:
   `https://people.csail.mit.edu/tzumao/diffvg/`. Verify the canonical citation
   before adding it; do not invent an arXiv id.
3. **Im2Vec and DeepSVG** — present only as one-liners in
   `docs/research-branches.md` (Im2Vec `arxiv.org/abs/2102.02798`, DeepSVG
   `arxiv.org/abs/2007.11301`), not in the main `docs/competitors.md`
   "Research and Emerging Methods" list. LIVE is the comparable layer-wise
   reference and already has a dossier; Im2Vec/DeepSVG should at least be listed.

### Tasks

- [x] Add a Geometrize reference: either a `docs/competitors/geometrize.md`
      dossier following the open-source dossier template in
      `docs/competitors/README.md`, or a clearly delimited section in
      `primitive.md` that distinguishes Geometrize from `Primitive`. Include a
      `Morphea Decision: adopt / adapt / reject` line (per finding D6).
- [x] Add the DiffVG primary source to `docs/competitors/diffvg.md` "Sources"
      with the verified canonical citation and project-page link.
- [x] Promote Im2Vec and DeepSVG into `docs/competitors.md` under
      "Research and Emerging Methods", reusing the arXiv ids already recorded in
      `docs/research-branches.md`. A dedicated dossier is optional.
- [x] Link any new dossier from both `docs/competitors.md` and
      `docs/competitors/README.md` so it is not orphaned.

### Acceptance criteria

- `docs/competitors.md` lists Geometrize, Im2Vec, and DeepSVG (by name, with a
  link or arXiv id).
- `docs/competitors/diffvg.md` cites the DiffVG paper itself, not only adjacent
  work.
- Any new dossier is reachable from `competitors.md` and `competitors/README.md`.
- `scripts/check_docs_consistency.py` passes (no dead links; ADR index intact).
- The D2 row in the audit Verification Pass is updated to closed.

### Affected files

- `docs/competitors.md`
- `docs/competitors/README.md`
- `docs/competitors/diffvg.md`
- `docs/competitors/primitive.md` (or new `docs/competitors/geometrize.md`)
- `docs/research-branches.md` (source of the arXiv ids)
- `docs/planning-audit.md` (update D2 disposition)

---

## F: ADR 0031-0041 granularity and template

Status: Closed - Option A chosen and completed

### Context

ADRs 0031-0041 were produced alongside implementation slices. They contain real
alternatives, but they are finer-grained than the "one ADR per decision, keep
ADRs short" rule. At audit time, they also broke the template used by 0001-0030:

- no `Date:` field;
- `## Status` as a section with the value on the next line, instead of an inline
  `Status: Accepted`;
- section order places "Alternatives Considered" before "Consequences" (the
  template and 0001-0030 use Consequences, then Alternatives);
- no `## Decision Drivers` section.

The ADR index already carries an "ADR Granularity" note saying future
implementation-only validations should not become ADRs. The open question is
what to do with the existing eleven.

### Decision needed first

- **Option A — keep and migrate.** Treat 0031-0041 as durable records and bring
  them onto the 0001-0030 template (add `Date`, inline `Status`, Decision
  Drivers, reorder sections). Most faithful to history; most mechanical work.
- **Option B — consolidate.** Replace 0031-0041 with one
  `implementation-decisions` record (or a section in the working document)
  summarizing the validation contracts, and retire the individual ADR numbers.
  Cleaner index; loses per-decision granularity and changes accepted ADR
  numbers, so it needs care with any inbound references.
- **Option C — freeze as-is.** Keep them unchanged, rely on the granularity
  note, and accept the template inconsistency as legacy. Cheapest; leaves the
  template drift in place.

Recommendation: Option A unless the index is felt to be too noisy, in which case
Option B. Avoid C, because it leaves a self-contradiction (the same pass that
unified the template also produced template-breaking ADRs).

### Decision

Option A was chosen on 2026-06-18. ADRs 0031-0041 are already indexed and kept
for traceability; consolidating them would create reference churn without
improving the current implementation path.

### Tasks (if Option A)

- [x] For each ADR 0031-0041: add `Date: 2026-06-18` (or the real authored
      date), convert `## Status` + value to an inline `Status: Accepted`, add a
      `## Decision Drivers` section, and reorder so `## Consequences` precedes
      `## Alternatives Considered`.
- [x] Keep titles and decisions unchanged; this is formatting only.
- [x] Consider extending `scripts/check_docs_consistency.py` with an ADR
      template check (presence of `Status`, `Date`, and required section
      headings) so future drift is caught.

### Tasks (if Option B)

- [ ] Author `docs/implementation-decisions.md` (or a working-document section)
      capturing the 0031-0041 contracts.
- [ ] Decide how to retire the numbers without breaking inbound references
      (grep the repo for `003[1-9]`, `004[01]`, and the filenames first).
- [ ] Update the ADR index, scope map, and granularity note accordingly.

### Acceptance criteria

- A single option is chosen and recorded (here and in the audit Verification
  Pass).
- If A: all of 0031-0041 match the 0001-0030 template; the ADR index still lists
  them; `scripts/check_docs_consistency.py` passes.
- If B: 0031-0041 are consolidated, no dead inbound references remain, and the
  ADR index/scope map/granularity note are consistent.

### Affected files

- `docs/adr/0031-*.md` through `docs/adr/0041-*.md`
- `docs/adr/README.md` (index, scope map, granularity note)
- `docs/planning-audit.md` (update the template-migration item)
- `scripts/check_docs_consistency.py` (optional ADR template check)
