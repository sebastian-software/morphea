# M5 Done: Ellipse-Counter Wordmark

Date: 2026-06-22
Status: Implemented and gated

## Implemented or Seeded

- Added `logotype-vela-optic-ellipse-counter-wordmark`, a fictional synthetic
  optic-style wordmark fixture with one oval counter inside a block glyph.
- Reused the editable rectangle-minus-ellipse compound path path instead of
  adding a separate raster pre-processing step.
- Lettering groups now expose `ellipse_counter_count` while preserving
  `ocr_text: null`.
- Editable smoke now checks declared counter metadata for ellipse, polygon,
  lobe-bridge, and stroke-contrast wordmark expectations.

## Validation Anchor

- `cargo test -p morphea-core editable_color_segments_recover_ellipse_counter_wordmark_group`
- `cargo test -p morphea lettering_group_recovery_checks_expected_metadata`
- `cargo run -p morphea -- fixtures check` reports `passed = true` and
  `fixture_count = 218`.
- `cargo run -p morphea -- vectorize --profile editable fixtures/golden/logotype-vela-optic-ellipse-counter-wordmark/input-512.png --output target/vectorize/ellipse-counter-512.svg`
  reports `path_count = 5`, `node_count = 24`,
  `selected_construction = "compound_path_evenodd"`, and a
  `lettering_like_group`.
- `cargo run -p morphea -- vectorize smoke --profile editable --output target/vectorize/smoke-ellipse-counter`
  reports `passed = true`, `input_count = 456`, `failed_gate_count = 0`,
  and lettering recovery of `80/80` expected groups across 56 expected cases.

## Still Not Claimed

This slice recovers geometric oval-counter wordmark structure only. It does not
claim recognized text, font matching, kerning, or SVG `<text>` output.
