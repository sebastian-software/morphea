# M5 Done: Mixed-Counter Wordmark

Date: 2026-06-22
Status: Implemented and gated

## Implemented or Seeded

- Added `logotype-nova-craft-mixed-counter-wordmark`, a fictional synthetic
  craft-style wordmark fixture with one glyph containing both rectangular and
  elliptical counters.
- Promoted existing `RectMixedCutout` reconstruction into editable lettering
  components instead of adding a logo-specific raster pre-processing path.
- Lettering groups now expose `mixed_counter_count` while preserving
  `ocr_text: null`.
- Editable smoke now checks declared mixed-counter metadata in addition to the
  previously gated ellipse, polygon, lobe-bridge, and stroke-contrast metadata.

## Validation Anchor

- `cargo test -p morphea-core editable_color_segments_recover_mixed_counter_wordmark_group -- --nocapture`
- `cargo test -p morphea lettering_group_recovery_checks_expected_metadata`
- `cargo run -p morphea -- fixtures check` reports `passed = true` and
  `fixture_count = 219`.
- `cargo run -p morphea -- vectorize --profile editable fixtures/golden/logotype-nova-craft-mixed-counter-wordmark/input-512.png --output target/vectorize/mixed-counter-512.svg`
  reports `path_count = 5`, `node_count = 28`,
  `selected_construction = "compound_path_evenodd"`, and a
  `lettering_like_group` with `mixed_counter_count = 1`.
- `cargo run -p morphea -- vectorize smoke --profile editable --output target/vectorize/smoke-mixed-counter`
  reports `passed = true`, `input_count = 458`, `failed_gate_count = 0`,
  and lettering recovery of `82/82` expected groups across 58 expected cases.

## Still Not Claimed

This slice recovers geometric mixed-counter wordmark structure only. It does not
claim recognized text, font matching, kerning, or SVG `<text>` output.
