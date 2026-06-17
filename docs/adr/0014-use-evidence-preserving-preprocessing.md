# ADR 0014: Use Evidence-Preserving Preprocessing

Status: Accepted
Date: 2026-06-17

## Context

Preprocessing can make vectorization much better or much worse. Thresholding, denoising, upscaling, highpass filtering, blur, despeckling, and palette reduction can reveal structure, but they can also erase real details or invent fake geometry.

Potrace's `mkbitmap` is a useful reference: it uses highpass filtering, optional blur, scaling before thresholding, and threshold control to prepare scanned greyscale/color images for binary tracing. Its documentation explicitly warns that too little scaling loses detail, while too much interpolation can invent detail.

Morphea needs preprocessing, but the shape-first engine must not let a preprocessed image become the only truth.

## Decision Drivers

- Preserve raw evidence for renderer verification and human review.
- Avoid turning antialias/compression artifacts into geometry.
- Allow specialized preprocessing for scans, line art, logos, alpha PNGs, and JPEG-damaged inputs.
- Keep preprocessing decisions inspectable in layer-mask bundles and evaluation reports.
- Support multiple hypotheses when preprocessing is ambiguous.

## Decision

Use evidence-preserving preprocessing.

The raw input must remain available throughout the pipeline. Preprocessing should produce named evidence layers and candidate masks, not overwrite the source image.

Initial preprocessing outputs should include:

- normalized color image
- alpha/background model
- effective resolution model
- antialias/coverage model
- edge maps
- connected-component seeds
- color/palette candidates
- optional denoised evidence image
- optional thresholded masks for line art or scans
- artifact risk map
- preprocessing provenance metadata

Preprocessing may branch into multiple variants when useful. Later stages should score candidates against the raw input and the evidence layers rather than trusting a single preprocessed raster.

## Consequences

The engine can use filters and thresholding aggressively for evidence extraction without losing the original signal.

Layer-mask bundles should include preprocessing overlays and provenance so humans can see whether a segment came from raw color, alpha, thresholded scan evidence, denoised evidence, or an AI proposal.

Synthetic fixtures should include preprocessed evidence targets and degradation metadata.

The pipeline becomes more complex than a simple `load -> denoise -> threshold -> trace` flow, but it is much less likely to bake in irreversible mistakes.

## Alternatives Considered

- Destructive preprocessing pipeline.
  Reason not chosen: it hides whether details were real or introduced by filtering, thresholding, or interpolation.
- No preprocessing.
  Reason not chosen: scanned artwork, JPEG-damaged images, antialias bands, alpha edges, and line art all need dedicated evidence extraction.
- Always upscale before tracing.
  Reason not chosen: upscaling can help thresholded line art but can also invent details; scaling must be treated as an evidence variant with uncertainty.
- Always denoise before segmentation.
  Reason not chosen: denoising can remove small intentional logo details and soften corners.
