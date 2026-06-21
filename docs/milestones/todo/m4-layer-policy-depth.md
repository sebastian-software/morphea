# M4 Todo: Layer Policy Depth

Date: 2026-06-22
Status: Open

## Next Work

- Broaden amodal reconstruction beyond the seeded occlusion families.
- Add latent-gap evidence where adjacent regions imply hidden continuity.
- Turn selected same-color split candidates from report-only evidence into
  blocking export decisions once the policy is stable.
- Add materially different layer-order and foreground/background cases instead
  of near-duplicate variants.

## Acceptance Bar

- New cases include ground truth, topology/layer metrics, construction-decision
  evidence, and rejected-alternative reporting.
- Low-confidence amodal guesses fall back to visible geometry with explicit
  uncertainty instead of silent hidden-shape claims.
