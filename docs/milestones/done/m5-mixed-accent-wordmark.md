# M5 Done: Mixed-Accent Wordmark

Date: 2026-06-22
Status: Validated

## Done Slice

- Added `logotype-nara-salon-mixed-accent-wordmark` as a synthetic Golden
  fixture.
- Increased the committed Golden corpus to 210 fixture bundles.
- Recovered one fictional salon-style wordmark as an editable mixed-component
  `lettering_like_group` with one dot accent and one polygonal above-baseline
  accent marker.
- Added a small-diamond polygon fallback for lettering component detection so
  compact polygonal accent marks are preserved as editable components instead
  of forcing a traced-path fallback.
- Kept `ocr_text: null`; this remains geometry grouping, not OCR or font
  recognition.

## Gate Evidence

- `cargo test -p morphea-core editable_color_segments_recover_mixed_polygon_accent_wordmark_group -- --nocapture`
- `morphea fixtures generate --force` reports `fixture_count = 210`.
- Isolated editable vectorization for the `512x512` input recovers:
  - `path_count = 7`
  - `node_count = 31`
  - `connected_components_actual = 7`
  - `holes_actual = 1`
  - `pixel_error = 0.0007417753630993475`
  - `edge_error = 0.018259783965694963`
- The recovered group records `accent_component_count = 2`,
  `baseline_component_count = 5`, `polygon_component_count = 2`,
  `diagonal_component_count = 2`, `accented_baseline_group = true`, and
  `lettering_group_kind = "mixed_component_logotype"`.

## Follow-Up Boundary

The next M5 work should add a different failure mode: harder counters, less
template-like spacing, generated fictional logo batches, or broader typographic
variation. Repeating another above-baseline dot or diamond accent is not enough
to promote another done slice.
