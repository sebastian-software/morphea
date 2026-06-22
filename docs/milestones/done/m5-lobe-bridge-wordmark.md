# M5 Done: Lobe-Bridge Wordmark

Date: 2026-06-22
Status: Implemented and gated

## Implemented or Seeded

- Added `logotype-mira-salon-lobe-bridge-wordmark`, a fictional synthetic
  salon-style wordmark fixture with one stroke-contrast-like glyph made from two
  lobes and a narrow bridge.
- Added `LobeBridge` recovery for same-color connected lobe glyphs, including
  editable SVG export as two lobes plus a bridge rectangle.
- Lettering groups now expose `lobe_bridge_component_count` and
  `stroke_contrast_component_count` while preserving `ocr_text: null`.

## Validation Anchor

- `cargo test -p morphea-core editable_color_segments_recover_lobe_bridge_wordmark_group`
- `cargo test -p morphea-core fixtures::tests::generates_minimal_golden_set -- --nocapture`
- `cargo run -p morphea -- fixtures generate --force` reports
  `fixture_count = 217`.
- `cargo run -p morphea -- fixtures check` reports `passed = true`.
- `cargo run -p morphea -- vectorize --profile editable fixtures/golden/logotype-mira-salon-lobe-bridge-wordmark/input-256.png --output target/vectorize/lobe-bridge-256.svg`
  reports `path_count = 5`, `node_count = 28`, and
  `selected_construction = "lobe_bridge"`.
- `cargo run -p morphea -- vectorize smoke --profile editable --output target/vectorize/smoke-lobe-bridge`
  reports `passed = true`, `input_count = 454`, `failed_gate_count = 0`,
  and lettering recovery of `78/78` expected groups across 54 expected cases.

## Still Not Claimed

This slice recovers geometric lobe/bridge wordmark structure only. It does not
claim recognized text, font matching, kerning, or SVG `<text>` output.
