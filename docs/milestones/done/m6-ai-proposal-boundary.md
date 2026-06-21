# M6 Done: AI Proposal Boundary

Date: 2026-06-21
Status: Seeded

## Implemented or Seeded

- `AiProposalBundle` schema.
- Provider identity, provenance, confidence, target, artifact, and metadata
  validation.
- Python subprocess provider boundary.
- Empty and non-empty proposal provider fixtures.
- Deterministic-only versus deterministic-plus-AI ablation reporting.

## Validation Anchors

- Proposal validation CLI paths.
- Ablation report artifacts.
- Core smoke tests with AI disabled.

## Still Not Claimed

Real model providers are not enabled by default. AI proposals are not
authoritative; they must be accepted or rejected by deterministic scoring.
