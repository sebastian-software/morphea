# M3/M7 Done: Generated-Logo Structure Summary

Date: 2026-06-22
Status: Implemented and gated

## Implemented or Seeded

- `vectorize logo-smoke` now records per-case `logo_structure` details in each
  report.
- The batch report now includes `structure_summary` with path-only case count,
  primitive/group case counts, node-kind counts, group-relationship counts, and
  icon/lettering group counts.
- The summary is derived from the emitted SceneGraph, so it measures the same
  output that downstream consumers inspect.
- The metrics are report-only for now; render, edge, compatibility, path-count,
  and node-count gates remain the blocking logo-smoke checks.

## Validation Anchor

`cargo run -p morphea --quiet -- vectorize logo-smoke --output target/vectorize/logo-smoke-structure-summary`

- `passed = true`
- `input_count = 10`
- `structure_summary.path_only_case_count = 6`
- `structure_summary.cases_with_primitives_count = 4`
- `structure_summary.cases_with_groups_count = 4`
- `structure_summary.cases_with_icon_groups_count = 0`
- `structure_summary.cases_with_lettering_groups_count = 0`
- `structure_summary.node_kinds = path: 25, rectangle: 27`

## Still Not Claimed

This slice exposes generated-logo structure coverage; it does not yet recover
icon or lettering groups from the generated-logo corpus.
