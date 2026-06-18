# ADR 0038: Reject Duplicate Fixture IDs

Status: Accepted
Date: 2026-06-18

## Context

Golden fixture suites are discovered by walking a fixture root and reading each
`manifest.json`. Smoke commands then use `fixture_id` for report grouping and
output directory names.

The old implementation rejected duplicate fixture IDs during suite validation.
Morphea2 did not yet have this guard, so two different fixture directories could
declare the same `fixture_id`. That would make smoke reports ambiguous and could
cause one fixture's output artifacts to overwrite another fixture's directory.

## Decision Drivers

- Keep `fixture_id` as the stable identity across reports and expected metrics.
- Avoid ambiguous smoke output paths and accidental artifact overwrites.
- Share duplicate-ID protection across all fixture suite consumers.
- Fail authoring mistakes explicitly instead of silently generating new IDs.

## Decision

`discover_fixture_directories()` now rejects duplicate `fixture_id` values and
reports the two directories that conflict.

## Consequences

Fixture suite discovery is stricter and safer for CI. Eval, analyze, and
vectorize smoke commands now share the same duplicate-ID protection before they
write per-fixture artifacts.

## Alternatives Considered

### Allow duplicate IDs and use directory names for uniqueness

Rejected. `fixture_id` is the stable identity used in reports, expected metrics,
ground truth, and future benchmark comparisons. Directory names should not
silently override that contract.

### Let each smoke command detect duplicates independently

Rejected. Fixture discovery is shared by eval, analyze, and vectorize smoke
commands. The invariant belongs in the shared discovery function.

### Auto-suffix duplicate fixture IDs

Rejected. Auto-generated identities would hide fixture authoring mistakes and
make regression history harder to compare.

### Copy the old suite-validation command wholesale

Rejected. Morphea2 currently uses different CLI commands and fixture layout. The
portable rule is duplicate-ID rejection, not the old command structure.
