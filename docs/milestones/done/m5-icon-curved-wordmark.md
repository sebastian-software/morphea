# M5 Done: Icon Curved Wordmark

Date: 2026-06-22
Status: Validated

## Done Slice

- Added `logo-liora-salon-icon-curved-wordmark` as a synthetic Golden fixture.
- Increased the committed Golden corpus to 214 fixture bundles.
- Recovered one fictional salon-style logo as a separate `icon_group` plus one
  editable curved `lettering_like_group`.
- Preserved rounded-rectangle, ellipse, and compound-counter wordmark geometry
  while keeping `lettering_group_kind = "curved_logotype"`.
- Kept `ocr_text: null`; this remains geometry grouping, not OCR or font
  recognition.

## Gate Evidence

- `cargo test -p morphea-core fixtures::tests::generates_minimal_golden_set -- --nocapture`
- `morphea fixtures generate --force` reports `fixture_count = 214`.
- `morphea fixtures check` passes with no missing, mismatched, or unexpected
  files.
- Isolated editable vectorization for the `512x512` input recovers:
  - `path_count = 6`
  - `node_count = 28`
  - `connected_components_actual = 6`
  - `holes_actual = 1`
  - `pixel_error = 0.00015658210305606599`
  - `edge_error = 0.0005631164643399257`
- The recovered SceneGraph records one `lettering_like_group` with
  `lettering_group_kind = "curved_logotype"` and one `icon_group`.
- Full editable smoke passes with `input_count = 448`, `gate_count = 20`,
  `failed_gate_count = 0`, and lettering recovery of `72/72` expected groups
  across `48` expected cases.

## Follow-Up Boundary

The next M5 work should add a different failure mode: generated fictional logo
batches, signature-like or variable-width stroke geometry, or materially
different counter shapes. Repeating another icon plus curved wordmark is not
enough to promote another done slice.
