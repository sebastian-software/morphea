# Fixtures

Date: 2026-06-18
Status: Proposed

Fixture bundles live under `fixtures/golden/<fixture_id>/`.

The first committed Golden fixtures should follow:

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

