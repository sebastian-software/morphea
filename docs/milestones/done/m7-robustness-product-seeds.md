# M7 Done: Robustness, Materials, and Product Surface Seeds

Date: 2026-06-21
Status: Seeded

## Implemented or Seeded

- Low-resolution, palette-reduced, JPEG-compressed, noisy, and blurred
  degradation fixtures.
- Generated-logo robustness fixtures and smoke gates.
- Generated-logo contour-efficiency gate for normalized logo vectorization.
- Generated-logo structure summary in logo-smoke batch reports.
- Generated-logo path-segment grouping for color-family path output.
- Generated-logo icon and wordmark candidate grouping for conservative
  layout-supported cases.
- Narrow material reconstruction and deferred-material paths.
- Deterministic bundled test mode.
- Batch reports for eval, analyze, and vectorize smoke paths.
- SVG compatibility sample, demo gallery, vectorize review index, and
  product-through demo command.

## Validation Anchors

- Degradation and generated-logo smoke gates, including the current 8k
  generated-logo node budget.
- Generated-logo `structure_summary`, currently exposing 0 path-only cases,
  10 logo path-segment groups, and 10 generated icon/lettering candidate cases.
- Material fixture gates where reconstruction is intentionally supported.
- Stable machine-readable `batch_report.json` artifacts.

## Still Open Elsewhere

Broader material reconstruction, unsupported-effect policies, and product
surface growth remain todo work.
