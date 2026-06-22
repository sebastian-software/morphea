# M3/M7 Done: Generated-Logo Contour Efficiency

Date: 2026-06-22
Status: Implemented and gated

## Implemented or Seeded

- Logo-normalized vectorization now applies conservative 0.5px contour
  simplification inside the Rust vectorization path.
- The simplification is only enabled for `--normalize-raster logo`; the default
  faithful path keeps the existing unsimplified contour behavior.
- `vectorize logo-smoke` now defaults to `max_node_count = 8000` for the
  committed generated-logo corpus.
- Direct contour tests still cover the unchanged unsimplified path, and a new
  focused test proves optional contour simplification reduces stair-step nodes.

## Validation Anchor

`cargo run -p morphea --quiet -- vectorize logo-smoke --output target/vectorize/logo-smoke-simplified-05-gated`

- `passed = true`
- `input_count = 10`
- `max_node_count = 8000`
- `observed_summary.max_node_count = 7876`
- `observed_summary.max_path_count = 13`
- `observed_summary.max_pixel_error = 0.0006871210363070287`
- `observed_summary.max_edge_error = 0.004457488710639276`

## Still Not Claimed

This is an editability and efficiency gate for normalized generated-logo
rasters. It does not claim OCR, font reconstruction, or broad real-world logo
coverage.
