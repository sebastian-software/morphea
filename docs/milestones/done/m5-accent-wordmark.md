# M5 Done: Accent Wordmark

Date: 2026-06-22
Status: Validated

## Done Slice

- Added `logotype-vela-salon-accent-wordmark` as a synthetic Golden fixture.
- Increased the committed Golden corpus to 208 fixture bundles.
- Recovered one fictional salon-style wordmark as an editable mixed-component
  `lettering_like_group` with a small above-baseline accent marker.
- Preserved rounded-rectangle, compound-counter, ellipse, polygon, tapered,
  and accent marker geometry instead of collapsing the mark into a traced path.
- Kept text recognition explicitly out of scope with `ocr_text: null`.

## Gate Evidence

- The isolated editable vectorize check recovers 6 paths, 6 visible components,
  one topology hole, and one `lettering_like_group` for both 512 px and 256 px
  inputs.
- The recovered group records `accent_component_count = 1`,
  `baseline_component_count = 5`, and `accented_baseline_group = true`.
- The 512 px check reports `pixel_error = 0.0007391611735026095` and
  `edge_error = 0.018977251003631894`.
- The 256 px check reports `pixel_error = 0.0009680504892386626` and
  `edge_error = 0.0020263308528906403`.

## Follow-Up Boundary

The next M5 work should add a different failure mode: generated fictional logo
batches, harder counters, less template-like spacing, polygonal accent markers,
or broader typographic variation. Repeating one small above-baseline marker is
not enough to promote another done slice.
