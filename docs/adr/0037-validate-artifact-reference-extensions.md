# ADR 0037: Validate Artifact Reference Extensions

Status: Accepted
Date: 2026-06-18

## Context

Morphea artifacts are referenced from fixture manifests, evaluation reports, and
future batch/API outputs. Each `ArtifactKind` implies a file format: SVG for
vector sources and outputs, PNG for raster review images, and JSON for structured
contracts such as ground truth, reports, scene graphs, layer-mask bundles, and
AI proposal bundles.

The old implementation explored artifact kind and extension validation. Morphea2
can port that idea directly into its typed `ArtifactRef` handling.

## Decision Drivers

- Keep artifact references machine-checkable across fixtures, reports, and APIs.
- Prevent consumers from guessing formats after an inconsistent manifest is
  written.
- Preserve explicit schema ownership for each artifact kind.
- Reuse Morphea2's typed `ArtifactKind` mapping instead of old schema code.

## Decision

Fixture manifest validation now checks artifact references against their
expected file extension:

- SVG kinds: `source_svg`, `vectorized_svg`
- PNG kinds: raster inputs, previews, rendered rasters, heatmaps, edge diffs
- JSON kinds: ground truth, expected metrics, evaluation reports,
  layer-mask bundles, scene graphs, AI proposal bundles

## Consequences

Fixture manifests fail earlier when artifact kind and path disagree. This keeps
Golden fixtures, generated reports, review overlays, and future API artifacts
machine-checkable as the corpus grows.

## Alternatives Considered

### Let consumers infer format from file contents

Rejected. Consumers should not have to recover from an inconsistent artifact
contract. The manifest should be self-consistent before evaluation runs.

### Validate only top-level fixture files

Rejected. The `artifacts` array is the future bridge to reports, overlays,
scene graphs, and AI proposal bundles. It needs the same contract discipline as
the primary fixture paths.

### Allow arbitrary artifact extensions for flexibility

Rejected for current committed artifacts. If a future artifact kind needs a new
format, it should be added explicitly to the schema mapping.

### Copy the old validation implementation

Rejected. Morphea2's typed `ArtifactKind` gives a cleaner mapping than the old
schema shape. Only the validation rule is ported.
