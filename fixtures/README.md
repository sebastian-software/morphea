# Fixtures

Date: 2026-06-19
Status: Active

Fixture bundles live under `fixtures/golden/<fixture_id>/`.
The real-world qualitative review manifest lives under `fixtures/qualitative/`.

The current committed Golden seed contains 76 fixtures. It includes primitives,
strokes, same-color repetition and ambiguity, export-equivalence cases,
lettering/grouping cases, configured-background cases, material-defer cases,
region-graph cutouts, foreground/layer cases, degradation inputs, and narrow
occlusion fixtures. The detailed family breakdown is tracked in
`docs/implementation-progress.md`.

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

Real-world qualitative samples require source and license or permission notes
before promotion. Validate that manifest with:

```text
cargo run -- fixtures qualitative-check
```
