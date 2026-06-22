# M5 Done: Polygon-Counter Wordmark

Date: 2026-06-22
Status: Implemented and gated

## Implemented or Seeded

- Added `logotype-kova-bank-polygon-counter-wordmark`, a fictional synthetic
  bank-style wordmark fixture with one diamond-like polygonal counter inside a
  block glyph.
- Added `RectPolygonCutout` recovery for rectangle-minus-polygon compound
  paths, including SVG even-odd export and SceneGraph metadata with
  `negative_shape_hint = "polygon"` and `cutout_point_count`.
- Lettering groups now count polygonal counters through `counter_count` and
  `polygon_counter_count` while preserving `ocr_text: null`.

## Validation Anchor

- `cargo test -p morphea-core editable_color_segments_recover_polygon_counter_wordmark_group`
- `cargo test -p morphea-core fixtures::tests::generates_minimal_golden_set -- --nocapture`
- `cargo run -p morphea -- fixtures generate --force` reports
  `fixture_count = 216`.
- `cargo run -p morphea -- vectorize smoke --profile editable --output target/vectorize/smoke-polygon-counter`
  reports `passed = true`, `input_count = 452`, and `failed_gate_count = 0`.

## Still Not Claimed

This slice recovers geometric wordmark-like structure only. It does not claim
recognized text, font matching, kerning, or SVG `<text>` output.
