# Milestone Todo

Date: 2026-06-22
Status: Open implementation inventory

This directory records milestone work that is not yet done. The detailed target
bars remain in [Implementation Milestones](../../implementation-milestones.md).

## Open Queue

| Priority | Area | Document | Why still open | Next promotable slice |
| --- | --- | --- | --- | --- |
| 1 | M5 | [Logotype Variation](m5-logotype-variation.md) | Current logo/logotype coverage is strong for generated-layout grouping, but still synthetic-shape heavy. | Add one materially new fictional wordmark/logotype geometry with expected metadata and smoke evidence. |
| 2 | M1 | [Qualitative Samples](m1-qualitative-samples.md) | Real or licensed examples need explicit provenance before they can support release claims. | Define source/license/permission metadata, then add a tiny approved qualitative sample set. |
| 3 | M4 | [Layer Policy Depth](m4-layer-policy-depth.md) | Existing topology/layer seeds do not exhaust amodal, latent-gap, or same-color policy cases. | Add one new layer-policy evidence family with accepted and rejected construction candidates. |
| 4 | M7 | [Materials and Product Expansion](m7-materials-product-expansion.md) | Materials and product reports are seeded, but only narrow material families are reconstructed. | Add one renderer-verified material family or product-report capability without forking smoke output. |
| 5 | M6 | [Real Proposal Providers](m6-real-providers.md) | Provider runtime is intentionally deferred until deterministic rejection/ablation gates can protect quality. | Add a real provider only when reports can show accepted, rejected, and harmful proposals. |
| Default | All | [Defaults for Open Work](defaults.md) | Guardrails apply to every open slice. | Keep every promoted slice small, validated, and committed independently. |

## Near-Term Priority

1. M5: add another materially different synthetic wordmark slice only when it
   exposes a new grouping or vectorization failure mode.
2. M1: curate approved qualitative samples only when source/license/permission
   metadata is explicit.
3. M4/M7: add depth only where a new evidence family is materially different
   from the existing seeded cases.

## Explicit Deferrals

- Do not add real-world logo samples before the M1 provenance format is
  approved.
- Do not claim OCR, recognized text, font reconstruction, or SVG `<text>` export
  from lettering-like group recovery.
- Do not hard-wire a single palette size or external image-tool preprocessing
  into product code.
- Do not add more generated logo volume unless the current corpus exposes a
  concrete coverage gap.

## Deferral Rule

Open items stay here until the implementation, generated artifacts, reports,
docs, and relevant tests are all updated in the same validated slice.

## Done Boundary

Completed slices live in [Milestone Done](../done/README.md). Do not duplicate
closed items here; keep this index focused on remaining decisions and
implementable slices.
