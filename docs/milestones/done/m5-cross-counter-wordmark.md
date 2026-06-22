# M5 Done: Cross-Counter Wordmark

Date: 2026-06-22
Status: Implemented and gated

## Implemented or Seeded

- Added `logotype-karo-craft-cross-counter-wordmark`, a fictional synthetic
  craft-style wordmark fixture with one glyph containing a cross-shaped counter.
- Promoted existing `RectCrossCutout` reconstruction into editable lettering
  components instead of adding a logo-specific raster pre-processing path.
- Lettering groups now expose `cross_counter_count` while preserving
  `ocr_text: null`.
- Editable smoke now checks declared cross-counter metadata in addition to the
  previously gated ellipse, mixed, polygon, lobe-bridge, and stroke-contrast
  metadata.

## Validation Anchor

- `cargo test -p morphea-core editable_color_segments_recover_cross_counter_wordmark_group -- --nocapture`
- `cargo test -p morphea lettering_group_recovery_checks_expected_metadata -- --nocapture`
- `cargo run -p morphea -- fixtures generate --force` reports
  `fixture_count = 220`.
- `cargo run -p morphea -- vectorize --profile editable fixtures/golden/logotype-karo-craft-cross-counter-wordmark/input-512.png --output target/vectorize/cross-counter-512.svg`
  reports `path_count = 5`, `node_count = 32`,
  `selected_construction = "compound_path_evenodd"`, and a
  `lettering_like_group` with `cross_counter_count = 1`.
- `cargo run -p morphea -- vectorize smoke --profile editable --output target/vectorize/smoke-cross-counter`
  reports `passed = true`, `input_count = 460`, `failed_gate_count = 0`,
  and lettering recovery of `84/84` expected groups across 60 expected cases.

## Still Not Claimed

This slice recovers geometric cross-counter wordmark structure only. It does
not claim recognized text, font matching, kerning, or SVG `<text>` output.
