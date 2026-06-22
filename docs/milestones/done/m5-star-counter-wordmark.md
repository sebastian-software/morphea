# M5 Done: Star-Counter Wordmark

Date: 2026-06-22
Status: Implemented and gated

## Implemented or Seeded

- Added `logotype-aster-bank-star-counter-wordmark`, a fictional synthetic
  bank-style wordmark fixture with one glyph containing a star-shaped
  non-convex counter.
- Extended `RectPolygonCutout` recovery so star-like negative components can be
  simplified from the cutout mask into a ten-point editable compound path.
- Lettering groups now expose `star_counter_count` while preserving
  `polygon_counter_count` and `ocr_text: null`.
- Editable smoke checks declared `expected_star_counter_count` metadata in
  addition to existing cross, ellipse, mixed, polygon, lobe-bridge, and
  stroke-contrast metadata.

## Validation Anchor

- `cargo test -p morphea-core editable_color_segments_recover_star_counter_wordmark_group -- --nocapture`
- `cargo test -p morphea lettering_group_recovery_checks_expected_metadata -- --nocapture`
- `cargo run -p morphea -- fixtures generate --force` reports
  `fixture_count = 221`.
- `cargo run -p morphea -- fixtures check` reports `passed = true` for the
  221-fixture Golden corpus.
- `cargo run -p morphea -- vectorize --profile editable fixtures/golden/logotype-aster-bank-star-counter-wordmark/input-512.png --output target/vectorize/star-counter-512.svg`
  reports `path_count = 5`, `node_count = 30`,
  `selected_construction = "compound_path_evenodd"`, and a
  `lettering_like_group` with `polygon_counter_count = 1` and
  `star_counter_count = 1`.
- `cargo run -p morphea -- vectorize smoke --profile editable --output target/vectorize/smoke-star-counter`
  reports `passed = true`, `input_count = 462`, `failed_gate_count = 0`,
  primitive recovery `460/460`, and lettering recovery `86/86` expected
  groups across 62 expected cases.

## Still Not Claimed

This slice recovers geometric star-counter wordmark structure only. It does not
claim recognized text, font matching, kerning, or SVG `<text>` output.
