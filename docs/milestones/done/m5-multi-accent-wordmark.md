# M5 Done: Multi-Accent Wordmark

Date: 2026-06-22
Status: Validated

## Done Slice

- Added `logotype-mira-salon-multi-accent-wordmark` as a synthetic Golden
  fixture.
- Increased the committed Golden corpus to 209 fixture bundles.
- Recovered one fictional salon-style wordmark as an editable mixed-component
  `lettering_like_group` with two small above-baseline dot markers.
- Preserved rounded, compound-counter, tapered, ellipse, and accent-marker
  geometry instead of collapsing the mark into a traced path.
- Kept `ocr_text: null`; this remains geometry grouping, not OCR or font
  recognition.

## Gate Evidence

- `cargo test -p morphea-core editable_color_segments_recover_multi_accent_wordmark_group -- --nocapture`
- `morphea fixtures generate --force` reports `fixture_count = 209`.
- Isolated editable vectorization for the `512x512` input recovers:
  - `path_count = 7`
  - `node_count = 32`
  - `connected_components_actual = 7`
  - `holes_actual = 1`
  - `pixel_error = 0.0003563151640050531`
  - `edge_error = 0.000670499293214882`
- The recovered group records `accent_component_count = 2`,
  `baseline_component_count = 5`, `accented_baseline_group = true`, and
  `lettering_group_kind = "mixed_component_logotype"`.

## Follow-Up Boundary

The next M5 work should add a different failure mode: polygonal accent markers,
harder counters, less template-like spacing, generated fictional logo batches,
or broader typographic variation. Repeating another dot-accent wordmark is not
enough to promote another done slice.
