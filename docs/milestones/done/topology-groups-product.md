# M4-M7 Done

Date: 2026-06-21
Status: Seeded, with broad areas still intentionally open

## M4 Topology, Negative Space, and Layer Reasoning

Implemented or seeded:

- M4a occlusion is implemented.
- M4b has seeded cutout, foreground/background, same-color ambiguity,
  export-equivalence, and layer-order families.
- Reports surface selected constructions, rejected alternatives, and
  report-only candidates.

## M5 Strokes, Repetition, and Lettering Groups

Implemented or seeded:

- Centerline stroke templates.
- Unsupported stroke fallback.
- Symmetry evidence.
- Repetition and instance candidates.
- Pseudo-lettering groups, counters, and icon/wordmark separation.
- Segmented synthetic logotype/wordmark groups for rectangle stem/bar logos,
  preserving primitive geometry and recording `ocr_text: null`.
- Curved synthetic wordmark groups with rounded-rectangle, ellipse, and
  compound-counter glyph components, still exporting primitive geometry instead
  of live SVG text.
- Mixed-component synthetic wordmark groups with varied glyph heights,
  polygon components, rounded rectangles, ellipses, and compound counters,
  still preserving primitive geometry.

Open M5 logotype realism work remains in the todo view for broader generated
variation and more stroke-contrast-like glyph geometry.

## M6 AI Proposal Layer

Seeded:

- `AiProposalBundle`, provider validation, Python subprocess execution, empty
  and non-empty proposal providers, and deterministic-vs-AI ablation reporting.
- Real model execution remains disabled by default until deterministic
  baselines and ablation gates can reject harmful proposals reliably.

## M7 Robustness, Deferred Materials, and Product Surface

Seeded:

- Low-resolution/noise/blur/palette/JPEG degradation fixtures.
- Generated AI-logo robustness fixtures.
- Narrow material reconstruction/deferred paths.
- Deterministic test mode.
- Smoke batch reports, compatibility sample, demo gallery, and
  product-through demo command.
