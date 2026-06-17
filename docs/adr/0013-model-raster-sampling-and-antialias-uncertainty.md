# ADR 0013: Model Raster Sampling and Antialias Uncertainty

Status: Accepted
Date: 2026-06-17

## Context

Raster images are sampled observations of an underlying shape, not the shape itself. Antialiasing, subpixel coverage, low resolution, compression, scaling, and premultiplied alpha can create pixels that look like dents, notches, corners, or extra details even when the original vector shape was smooth or straight.

Many vectorizers overfit these pixels. They reconstruct bumps and dents suggested by antialias or rasterization artifacts, producing noisy and uneditable geometry that was never present in the original artwork.

Morphea should decide whether a local irregularity is likely real geometry or sampling noise before preserving it as SVG structure.

## Decision Drivers

- Shape fidelity should mean fidelity to the likely intended vector shape, not every raster artifact.
- Editability suffers when antialias or compression pixels become tiny paths or fake dents.
- The engine needs to distinguish real notches from antialias smoothing and low-resolution sampling.
- Synthetic fixtures can provide known rasterization settings and ground truth for artifact-vs-geometry decisions.
- Human review should see uncertainty when the raster evidence is too weak to decide.

## Decision

Model raster sampling and antialias uncertainty explicitly.

The engine should estimate an `EffectiveResolutionModel` or equivalent evidence model for each input and relevant local region. It should track:

- input pixel dimensions
- likely source scale / effective detail size
- antialias band width
- subpixel coverage estimates
- alpha mode and premultiplication behavior
- compression/noise/blur indicators
- local edge confidence
- minimum reliable feature size
- uncertainty for small dents, bumps, notches, and corner evidence

Shape fitting and scoring should treat details below the reliable feature size as suspicious unless supported by multiple evidence sources: consistent edge geometry, topology, repeated motifs, strong contrast, or synthetic/user-provided scale hints.

Small irregularities should be classified as one of:

- real geometry
- antialias/sampling artifact
- compression/noise artifact
- uncertain detail requiring review

## Consequences

The low-level pipeline must compute more than color regions. It must estimate coverage, local edge uncertainty, and reliable feature size.

The scoring function should penalize overfitting to unsupported small raster irregularities while still preserving real sharp details when evidence is strong.

Layer mask bundles should include uncertainty overlays for artifact-vs-geometry decisions.

Synthetic fixtures must include controlled rasterization, low-resolution exports, antialias variants, compression, and tiny real-vs-fake notch cases.

## Alternatives Considered

- Treat every visible pixel irregularity as real geometry.
  Reason not chosen: it creates noisy paths and fake details from antialiasing, compression, and scaling artifacts.
- Smooth all small irregularities away.
  Reason not chosen: real logo details, notches, serifs, and sharp cuts can be small but intentional.
- Rely only on final render error.
  Reason not chosen: a fake dent can reduce pixel error while making the SVG structurally wrong and less editable.
- Defer sampling uncertainty until after MVP.
  Reason not chosen: low-resolution icons and antialiased logos are core MVP inputs, so the MVP needs at least a basic reliability model.
