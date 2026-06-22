# M5 Done: Generated-Logo Icon and Wordmark Candidates

Date: 2026-06-22
Status: Implemented and gated

## Implemented or Seeded

- Logo-normalized fallback contours are now represented as separate SceneGraph
  path nodes with per-contour bounds while preserving the combined SVG path per
  color family for correct even-odd rendering.
- Generated-logo layout analysis adds conservative overlapping candidate groups:
  `icon_group` for compact mark regions and `lettering_like_group` with
  `lettering_group_kind = "generated_logo_wordmark_candidate"` for wordmark-like
  contour rows or columns.
- Candidate groups use `semantic_source = "logo_layout_path_segments"` and keep
  `ocr_text: null`; this is not OCR, font reconstruction, or live SVG text.
- Existing `logo_path_segments` groups remain as the structural intermediate.

## Validation Anchor

`cargo run -p morphea --quiet -- vectorize logo-smoke --output target/vectorize/logo-smoke-semantic-candidates`

- `passed = true`
- `input_count = 10`
- `structure_summary.path_only_case_count = 0`
- `structure_summary.cases_with_logo_path_segment_groups_count = 10`
- `structure_summary.cases_with_icon_groups_count = 7`
- `structure_summary.cases_with_lettering_groups_count = 7`
- `structure_summary.max_generic_path_node_count = 79`
- `observed_summary.max_node_count = 7876`
- `observed_summary.max_path_count = 13`

## Still Not Claimed

The remaining 3 generated-logo cases stay unclassified because the current
layout evidence is not strong enough for a conservative split. This slice also
does not claim recognized text, fonts, kerning, or editable SVG `<text>`.
