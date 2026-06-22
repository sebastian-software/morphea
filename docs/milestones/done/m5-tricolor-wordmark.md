# M5 Done: Tricolor Wordmark

Date: 2026-06-22
Status: Validated

## Done Slice

- Added `logotype-arcus-studio-tricolor-wordmark` as a synthetic Golden
  fixture.
- Increased the committed Golden corpus to 213 fixture bundles.
- Recovered one fictional studio-style wordmark as three independent editable
  mixed-component `lettering_like_group`s, one per foreground color family.
- Preserved rounded-rectangle, rectangle, ellipse, polygon, and
  compound-counter glyph geometry while keeping each recovered color-family
  group baseline-aligned and nonuniformly spaced.
- Kept `ocr_text: null`; this remains geometry grouping, not OCR or font
  recognition.

## Gate Evidence

- `cargo test -p morphea-core fixtures::tests::generates_minimal_golden_set -- --nocapture`
- `morphea fixtures generate --force` reports `fixture_count = 213`.
- `morphea fixtures check` passes with no missing, mismatched, or unexpected
  files.
- Isolated editable vectorization for the `512x512` input recovers:
  - `path_count = 12`
  - `node_count = 52`
  - `connected_components_actual = 12`
  - `holes_actual = 1`
  - `pixel_error = 0.00042553695977902716`
  - `edge_error = 0.0006929213126946869`
- The recovered SceneGraph records three `lettering_like_group` construction
  decisions, all with `lettering_group_kind = "mixed_component_logotype"`.
- Full editable smoke passes with `input_count = 446`, `gate_count = 20`,
  `failed_gate_count = 0`, and lettering recovery of `68/68` expected groups
  across `46` expected cases.

## Follow-Up Boundary

The next M5 work should add a different failure mode: generated fictional logo
batches, signature-like or variable-width stroke geometry, materially different
counter shapes, or a new icon/wordmark separation case. Repeating another
three-color primitive mix is not enough to promote another done slice.
