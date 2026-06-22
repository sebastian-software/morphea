# M3/M7 Done: Generated-Logo Path Segment Grouping

Date: 2026-06-22
Status: Implemented and gated

## Implemented or Seeded

- Logo-normalized generic color-family path nodes now carry segment bounds and
  pixel-count metadata.
- Ungrouped generic path segments in the logo-normalized path are grouped as
  `logo_path_segments` with `segment_kind = "color_family_paths"`.
- The grouping keeps `ocr_text: null`; it is a structural logo-segment
  hypothesis, not OCR, font reconstruction, or live text export.
- The default non-logo vectorization path remains unchanged.

## Validation Anchor

`cargo run -p morphea --quiet -- vectorize logo-smoke --output target/vectorize/logo-smoke-path-segments`

- `passed = true`
- `input_count = 10`
- `structure_summary.path_only_case_count = 0`
- `structure_summary.cases_with_logo_path_segment_groups_count = 10`
- `structure_summary.cases_with_groups_count = 10`
- `structure_summary.cases_with_primitives_count = 4`
- `structure_summary.cases_with_icon_groups_count = 0`
- `structure_summary.cases_with_lettering_groups_count = 0`

## Still Not Claimed

This reduces path-only generated-logo output to grouped color-family path
segments. This slice did not classify those segments as icon groups or
lettering-like groups; the later
[Generated-Logo Icon and Wordmark Candidates](m5-generated-logo-icon-wordmark-candidates.md)
slice adds conservative candidates for 7 of the 10 generated-logo cases.
