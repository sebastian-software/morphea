# M5 Done: Rounded-Counter Wordmark

Date: 2026-06-22
Status: Validated

## Done Slice

- Added `logotype-lumo-bank-rounded-counter-wordmark` as a synthetic Golden
  fixture.
- Increased the committed Golden corpus to 212 fixture bundles.
- Recovered one fictional bank-style wordmark as an editable mixed-component
  `lettering_like_group`.
- Extended lettering component recovery to preserve rectangle glyphs with
  rounded-rectangle counter cutouts as editable `compound_path` nodes.
- Kept `ocr_text: null`; this remains geometry grouping, not OCR or font
  recognition.

## Gate Evidence

- `cargo test -p morphea-core editable_color_segments_recover_rounded_counter_wordmark_group -- --nocapture`
- `cargo test -p morphea-core fixtures::tests::generates_minimal_golden_set -- --nocapture`
- `morphea fixtures generate --force` reports `fixture_count = 212`.
- `morphea fixtures check` passes with no missing, mismatched, or unexpected
  files.
- Isolated editable vectorization for the `512x512` input recovers:
  - `path_count = 5`
  - `node_count = 28`
  - `connected_components_actual = 5`
  - `holes_actual = 1`
  - `pixel_error = 0.0004919687906901033`
  - `edge_error = 0.001625212791481506`
- The recovered compound glyph records `negative_shape_hint =
  "rounded_rectangle"` with `cutout_count = 1`.
- The recovered group records `gap_count = 4`, `gap_variation_count = 4`,
  `nonuniform_spacing = true`, `counter_count = 1`,
  `polygon_component_count = 1`, `tapered_component_count = 1`, and
  `lettering_group_kind = "mixed_component_logotype"`.
- Full editable smoke passes with `input_count = 444`, `gate_count = 20`,
  `failed_gate_count = 0`, and lettering recovery of `62/62` expected groups
  across `44` expected cases.

## Follow-Up Boundary

The next M5 work should add a different failure mode: generated fictional logo
batches, broader multi-color mixed-component marks, signature-like/variable
stroke geometry, or materially different counter shapes. Repeating another
single rounded-rectangle counter is not enough to promote another done slice.
