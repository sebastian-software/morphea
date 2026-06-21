# M5 Todo: Logotype Variation

Date: 2026-06-21
Status: Open near-term work

## Next Work

- Continue beyond segmented, curved-component, mixed-component, slanted,
  tapered, counter-rich icon/wordmark, and multicolor wordmark logotypes toward
  broader synthetic wordmark variation.
- Add generated or authored fictional wordmark fixtures with broader
  stroke-contrast-like glyph geometry, less template-like spacing, additional
  curved/tapered components, counters, icon/wordmark separation, and multi-color
  mixed-component marks.
- Gate recovery as `lettering_like_group` or wordmark grouping while preserving
  primitive geometry.

## Candidate Slices

- Add a fictional salon or craft wordmark with heavier stroke contrast and
  rounded terminals.
- Add broader multicolor wordmark variants only when they introduce a new
  primitive-family or spacing failure mode.
- Add a generated fictional logo batch once the authored synthetic cases cover
  enough primitive families to make failures easy to diagnose.

## Acceptance Bar

- Fixtures remain synthetic or fictional unless M1 provenance has approved
  real-world samples.
- Vectorization keeps `ocr_text: null` unless a separate OCR/text milestone is
  added.
- Smoke gates cover render quality, structure, group recovery, SVG
  compatibility, path counts, and node counts.
