# Product Scope

Date: 2026-06-18
Status: Proposed

This document defines Morphea's initial product context so the technical roadmap can be judged against users, delivery form, and measurable success criteria.

## Target Users

Primary users:

- designers converting clean raster logos, icons, badges, and marks into editable SVG
- developers or automation users who need reproducible raster-to-SVG conversion
- technical users evaluating vectorization quality with inspectable intermediate artifacts

Secondary users:

- illustrators converting simple flat artwork
- CAD/CNC/signmaking users who benefit from centerline strokes and clean paths
- researchers comparing segmentation, vectorization, and reconstruction methods

Non-primary users for the MVP:

- photo editors
- general image-generation users
- users expecting full OCR/font reconstruction
- users expecting complete gradient/shadow reconstruction
- users needing a polished visual editor before the core engine is reliable

## Delivery Form

Initial delivery should be a CLI and library-oriented core:

- Rust CLI for fixtures, evaluation, analysis, and vectorization
- versioned JSON reports and inspectable artifacts
- optional Python research/proposal providers
- no mandatory UI in the first milestones

Later delivery forms can include:

- desktop or web review UI
- API/server batch workflow
- editor integrations
- browser/WASM mode for deterministic core features

Browser/editor rendering parity is not part of the current core gate strategy.
For now, `resvg` remains the authoritative evaluator; browser and editor
differences are deferred to a later compatibility/product phase.

## Primary Use Cases

- Convert high-quality PNG logos and icons into faithful editable SVG.
- Review segmentation, layer hypotheses, and vectorization errors before final export.
- Compare candidate outputs through multi-metric quality gates.
- Generate synthetic fixtures and reports for regression testing.
- Use export profiles for faithful, editable, semantic, tiny, and hybrid SVG output.

## Success Criteria

Initial measurable success criteria:

- Clean high-quality `512x512` and `256x256` Golden fixtures pass visual and structural quality gates.
- Primitive-heavy icon fixtures recover the intended primitive type instead of generic noisy paths.
- Layer-mask bundles expose segmentation and uncertainty in a reviewable form.
- Centerline stroke fixtures prefer editable strokes where valid.
- Real-world qualitative logo/icon samples are reviewed as a blocking release gate, even when construction ground truth is unavailable.

## Release Gate Policy

Synthetic metrics are required but not sufficient. A release cannot be called successful only because generated fixtures pass.

Each release candidate should include:

- synthetic Golden fixture results
- generated matrix sample results
- real-world qualitative review set
- known failures and confidence warnings
- performance report for representative fixtures

## Resourcing Assumption

Plan milestones assume a solo or very small engineering team. Research-heavy features must have fallback behavior and should not block the deterministic core indefinitely.
