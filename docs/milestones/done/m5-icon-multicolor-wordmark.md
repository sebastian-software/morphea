# M5 Done: Icon Multicolor Wordmark

Date: 2026-06-22
Status: Validated

## Done Slice

- Added `logo-nori-bank-icon-multicolor-wordmark` as a synthetic Golden
  fixture.
- Increased the committed Golden corpus to 207 fixture bundles.
- Recovered one fictional bank-style logo as a separate `icon_group` plus two
  independent mixed-component `lettering_like_group`s for the two wordmark
  color families.
- Preserved ellipse, rounded-rectangle, compound-counter, polygon, and tapered
  primitive geometry instead of collapsing either wordmark color family into a
  traced path.
- Kept text recognition explicitly out of scope with `ocr_text: null`.

## Gate Evidence

- The isolated editable vectorize check recovers 9 paths, 9 visible components,
  one topology hole, and three construction groups for both 512 px and 256 px
  inputs.
- The 512 px check reports `pixel_error = 0.00034021489760454877` and
  `edge_error = 0.000469531113341141`.
- The 256 px check reports `pixel_error = 0.0008458904191559412` and
  `edge_error = 0.0010666272076254432`.

## Follow-Up Boundary

The next M5 work should add a different failure mode: less template-like
spacing, harder counters, generated fictional logo batches, or broader
typographic variation. Repeating a two-color icon/wordmark split is not enough
to promote another done slice.
