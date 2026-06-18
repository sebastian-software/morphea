# Fixtures

Date: 2026-06-18
Status: Active

Fixture bundles live under `fixtures/golden/<fixture_id>/`.

The current committed Golden seed contains 15 fixtures. It includes primitive
solids, strokes, two-color and same-color repeated marks, ring/cutout topology,
and the first `region_graph_basic` cutout fixture.

Golden fixtures follow:

```text
fixtures/golden/<fixture_id>/
  manifest.json
  source.svg
  input-512.png
  input-256.png
  ground_truth.json
  expected_metrics.json
  preview.png
```

Generated matrices should be reproducible from committed manifests and seeds, but large generated artifacts should stay out of git until a fixture is promoted to Golden status.

Selected visible masks are committed when they are needed for review or
regression gates. Non-promoted generated masks and overlays should remain under
`target/`.

Raw media salvaged from the old workspace lives under `fixtures/raw/old-morphea/`
and is reference material only until converted into current Golden metadata.
