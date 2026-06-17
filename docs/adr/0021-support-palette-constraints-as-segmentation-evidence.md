# ADR 0021: Support Palette Constraints as Segmentation Evidence

Status: Accepted
Date: 2026-06-17

## Context

Competitors expose palette controls, color limits, custom colors, transparency handling, and ignore-color behavior. These controls are often presented as output options, but they also influence segmentation quality.

For Morphea, palette constraints can help distinguish real colors from antialiasing, compression artifacts, scan noise, or unwanted background.

## Decision Drivers

- Logos and icons often have a small intended palette.
- Antialiasing and compression introduce false colors.
- User-provided palette hints can improve segmentation without requiring manual path editing.
- Background and ignore-color hints can prevent accidental vectorization of canvas/background pixels.
- Palette decisions need provenance because they can hide real detail when wrong.

## Decision

Morphea should treat palette constraints as segmentation evidence, not only as export styling.

Supported evidence should include:

- inferred palette candidates
- user-provided palette colors
- maximum color count
- ignored colors or background colors
- transparency/background hints
- per-region color assignment confidence

Palette constraints should influence segmentation, antialias assignment, material classification, and scoring. The raw input and unconstrained candidates must remain available for review and fallback.

## Consequences

Layer-mask bundles and evaluation reports should record palette provenance.

Synthetic fixtures should include noisy or compressed logos where a known palette suppresses false colors.

The engine must avoid treating palette hints as absolute truth unless the selected mode explicitly requests it.

## Alternatives Considered

- Apply palette reduction only as a final export step.
  Reason not chosen: segmentation mistakes often happen before export; palette evidence needs to affect earlier stages.
- Always trust user palette constraints.
  Reason not chosen: wrong hints can erase real details, gradients, highlights, or intentional secondary colors.
- Ignore palette constraints in the MVP.
  Reason not chosen: small-palette logos and icons are core inputs, and palette evidence is a strong way to improve quality.
