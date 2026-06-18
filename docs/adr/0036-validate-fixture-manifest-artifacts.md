# ADR 0036: Validate Fixture Manifest Artifacts

Status: Accepted
Date: 2026-06-18

## Context

Morphea's Golden fixtures are committed artifacts. The fixture manifest is the
entry point for evaluation, analysis, and vectorization smoke runs. If the
manifest points to the wrong file type or declares ambiguous raster inputs, later
metrics can fail in confusing ways.

The old implementation explored stricter fixture file-extension and raster-size
checks. Morphea2 keeps a different manifest schema, but the same validation is
useful for its fixture loader.

## Decision Drivers

- Keep fixture manifests as reliable entry points for evaluation and smoke runs.
- Fail wrong file types and ambiguous raster inputs before downstream metrics.
- Preserve per-size regression clarity in committed Golden fixtures.
- Keep validation in the shared loader instead of only in CLI commands.

## Decision

`FixtureManifest::validate()` now checks:

- `source_svg` ends in `.svg`
- `ground_truth` ends in `.json`
- `expected_metrics` ends in `.json`
- raster input paths end in `.png`
- raster input dimensions are positive
- raster input sizes are unique per fixture

`FixtureBundle::load()` calls this validation before checking artifact
existence.

## Consequences

Fixture authoring errors fail earlier and with clearer messages. This keeps the
Golden corpus stable as more fixture families are added for primitives, strokes,
groups, cutouts, AI proposals, and degraded-input tiers.

## Alternatives Considered

### Rely on file existence only

Rejected. A wrong extension can still point to an existing file, but it breaks
the artifact contract and downstream assumptions.

### Allow duplicate raster sizes with different filenames

Rejected for Golden fixtures. The early corpus intentionally compares distinct
quality levels such as `512x512` and `256x256`; duplicate sizes make reports and
per-size regression behavior ambiguous.

### Validate extensions only in the CLI

Rejected. Fixtures are loaded by core evaluation code and can be used by future
research tooling. The contract belongs in the shared fixture loader.

### Copy the old manifest schema

Rejected. Morphea2's manifest already matches its generator and smoke commands.
Only the validation rule is being ported.
