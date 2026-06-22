# M5 Todo: Logotype Variation

Date: 2026-06-22
Status: Open near-term work

## Next Work

- Continue beyond segmented, curved-component, mixed-component, slanted,
  tapered, counter-rich icon/wordmark, multicolor icon/wordmark, multicolor
  wordmark, tricolor wordmark, accent wordmark, multi-accent wordmark,
  mixed-accent wordmark, contrast wordmark, variable-spacing wordmark,
  rounded-counter wordmark, polygon-counter wordmark, ellipse-counter wordmark,
  mixed-counter wordmark, cross-counter wordmark, star-counter wordmark, lobe-bridge wordmark,
  slot-counter wordmark, stacked wordmark, and icon curved-wordmark logotypes toward broader
  synthetic wordmark variation.
- Add generated or authored fictional wordmark fixtures with broader
  stroke-contrast-like glyph geometry, further materially different counters
  beyond circle, rounded-rectangle, polygon, ellipse, mixed rectangle/ellipse,
  cross, star/non-convex, and line-like slots, additional
  curved/tapered components, and further generated fictional logo batches only
  when they expose a new grouping or vectorization failure mode.
- Gate recovery as `lettering_like_group` or wordmark grouping while preserving
  primitive geometry.
- Use the generated-logo `structure_summary` as the near-term diagnostic:
  current logo smoke has 0 path-only cases, 10 `logo_path_segments` cases, and
  10 generated icon/lettering candidate cases. The next recognition slice should
  add materially new generated or authored variation rather than more of the
  same input volume.

## Candidate Slices

- Add another concave or asymmetric counter wordmark only when it exercises a
  counter family materially different from the current star/non-convex,
  circle, rounded-rectangle, polygon, ellipse, mixed, cross, and slot counters.
- Add a font-inspired fictional wordmark batch only when the font/provenance
  story is explicit. Prefer approved, redistributable OFL font files or
  path-authored pseudo-type over implicit live font dependencies.
- Add a craft or service wordmark only when it introduces a new spacing,
  primitive-family, or grouping failure mode beyond the current contrast and
  variable-spacing, rounded-counter, polygon-counter, ellipse-counter,
  mixed-counter, cross-counter, star-counter, lobe-bridge, slot-counter, and stacked
  wordmark seeds.
- Add broader multicolor wordmark variants only when they introduce a new
  primitive-family, icon separation, or spacing failure mode beyond the current
  multicolor icon/wordmark, multicolor wordmark, and tricolor wordmark seeds.
- Add accent/dot wordmark variants only when they introduce a materially new
  marker shape, placement, or grouping failure mode beyond the current single-,
  multi-, and mixed-accent seeds.
- Add another generated fictional logo batch only after the current bank,
  trades, and salon corpus reveals a concrete gap or a new visual family needs
  coverage.
- Prefer improving recognition on the current generated corpus before adding
  another generated corpus; the current 10-logo generated corpus is fully
  covered by conservative icon/lettering candidates, so the remaining gap is
  stronger wordmark variation rather than input volume.
- Add further icon/wordmark separation only when it introduces a new failure
  mode beyond the current segmented, mixed, counter-rich, multicolor, and
  curved-wordmark icon cases.

## Preferred Next Slice Shape

Pick one narrow fictional wordmark family and make it fully gate-backed:

- one committed Golden fixture or one small generated-image batch;
- explicit expected group metadata;
- editable vectorization recovery with `ocr_text: null`;
- smoke evidence for render quality, structure, SVG compatibility, path count,
  node count, and lettering/icon group recovery;
- a new `done/` document when the slice is green.

## Acceptance Bar

- Fixtures remain synthetic or fictional unless M1 provenance has approved
  real-world samples.
- Vectorization keeps `ocr_text: null` unless a separate OCR/text milestone is
  added.
- Smoke gates cover render quality, structure, group recovery, SVG
  compatibility, path counts, and node counts.
