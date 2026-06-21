# M6 Todo: Real Proposal Providers

Date: 2026-06-21
Status: Deferred

## Next Work

- Add real proposal providers only after deterministic baselines and ablation
  gates can reject harmful proposals reliably.
- Keep deterministic-only execution fully supported.
- Require proposal provenance, confidence, target linkage, and artifact
  validation for every provider.

## Acceptance Bar

- Reports show accepted, rejected, and harmful proposals.
- A provider can improve a result without weakening deterministic gates.
- Core smoke remains green with AI disabled.
