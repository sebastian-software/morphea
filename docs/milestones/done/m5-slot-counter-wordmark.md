# M5 Done: Slot-Counter Wordmark

Date: 2026-06-22
Status: Validated

## Implemented Slice

- Added `logotype-sora-craft-slot-counter-wordmark`, a fictional craft-style
  synthetic logotype fixture.
- The fixture adds two filled rectangular pseudo-glyphs with enclosed
  horizontal slot counters, plus rectangle, polygon, ellipse, and rounded
  rectangle components.
- Editable vectorization recovers one `lettering_like_group` with
  `lettering_group_kind = "mixed_component_logotype"`, `counter_count = 2`,
  and `nonuniform_spacing = true`.
- Both slot counters are preserved as editable `compound_path` nodes with
  `negative_shape_hint = "line"`.

## Evidence

- Golden fixture corpus: 217 committed fixture bundles.
- Isolated editable vectorization:
  - `input-512.png`: `path_count = 6`, `node_count = 32`,
    `pixel_error = 0.0002415189556047023`.
  - `input-256.png`: `path_count = 6`, `node_count = 32`,
    `pixel_error = 0.0006223042805989573`.
- SceneGraph evidence for both standard inputs: one `lettering_like_group`, two
  line-like `compound_path` counter nodes, `counter_count = 2`, and
  `ocr_text = null`.
- Full editable smoke: `passed = true`, `input_count = 454`, no failed gates,
  and lettering recovery covers 78 expected groups across 54 expected cases.

## Boundary

This validates line-like enclosed slot counters inside an editable synthetic
wordmark. It does not claim OCR, font reconstruction, live SVG text, open
counters, or general logo recognition.
