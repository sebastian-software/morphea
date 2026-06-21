# M5 Done: Stacked Wordmark Row Splitting

Date: 2026-06-22
Status: Validated

## Done Slice

- Added `logotype-taro-craft-stacked-wordmark` as a synthetic Golden fixture.
- Increased the committed Golden corpus to 206 fixture bundles.
- Recovered one same-color two-line fictional wordmark as two independent
  mixed-component `lettering_like_group`s.
- Preserved rounded-rectangle, ellipse, polygon, and tapered primitive geometry
  instead of collapsing the mark into a monolithic contour.
- Kept text recognition explicitly out of scope with `ocr_text: null`.

## Gate Evidence

- The editable smoke run covers 432 inputs and 20 gates with no failed gates.
- Lettering/icon recovery covers 46 expected groups across 32 expected cases.
- Primitive recovery remains complete for all measured smoke cases.

## Follow-Up Boundary

The next M5 work should add materially different synthetic wordmark variation:
new spacing behavior, different primitive families, harder counters, broader
color separation, or generated fictional logo batches. Repeating a same-color
two-row mark is not enough to promote another done slice.
