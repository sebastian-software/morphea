# M5 Done: Variable-Spacing Wordmark

Date: 2026-06-22
Status: Validated

## Done Slice

- Added `logotype-varo-craft-variable-spacing-wordmark` as a synthetic Golden
  fixture.
- Increased the committed Golden corpus to 211 fixture bundles.
- Recovered one fictional craft/service wordmark as an editable
  mixed-component `lettering_like_group`.
- Added explicit lettering spacing metadata: `gap_count`,
  `gap_variation_count`, and `nonuniform_spacing`.
- Tightened lettering smoke matching so declared `expected_lettering_group_kind`
  and `expected_nonuniform_spacing` metadata are gated, not only reported.
- Kept `ocr_text: null`; this remains geometry grouping, not OCR or font
  recognition.

## Gate Evidence

- `cargo test -p morphea-core editable_color_segments_recover_variable_spacing_wordmark_group -- --nocapture`
- `cargo test -p morphea lettering_group_recovery_checks_expected_metadata -- --nocapture`
- `morphea fixtures generate --force` reports `fixture_count = 211`.
- `morphea fixtures check` passes with no missing, mismatched, or unexpected
  files.
- Isolated editable vectorization for the `512x512` input recovers:
  - `path_count = 5`
  - `node_count = 24`
  - `connected_components_actual = 5`
  - `holes_actual = 1`
  - `pixel_error = 0.00033589905383540013`
  - `edge_error = 0.0013494364277524624`
- The recovered group records `gap_count = 4`, `gap_variation_count = 4`,
  `nonuniform_spacing = true`, `counter_count = 1`,
  `polygon_component_count = 1`, `tapered_component_count = 1`, and
  `lettering_group_kind = "mixed_component_logotype"`.
- Full editable smoke passes with `input_count = 442`, `gate_count = 20`,
  `failed_gate_count = 0`, and lettering recovery of `60/60` expected groups
  across `42` expected cases.

## Follow-Up Boundary

The next M5 work should add a different failure mode: harder counters,
generated fictional logo batches, broader multi-color mixed-component marks, or
larger typographic variation. Repeating another single-color variable-gap row
is not enough to promote another done slice.
