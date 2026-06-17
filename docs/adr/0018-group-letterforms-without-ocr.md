# ADR 0018: Group Letterforms Without OCR

Status: Accepted
Date: 2026-06-17

## Context

Logos, badges, icons, and simple illustrations often contain text-like or lettering-like regions. These regions can benefit from grouping: individual letter shapes form words, wordmarks, labels, initials, acronyms, or typographic compositions.

However, recognizing the actual text content is not the core problem for Morphea. OCR can be brittle for logos and custom lettering, and it can push the engine toward semantic guesses that are not needed for faithful SVG reconstruction.

Morphea should understand letterform structure and grouping without requiring OCR.

## Decision Drivers

- Word-level grouping can improve editability even when the literal text content is unknown.
- Logo lettering is often custom, distorted, outlined, connected, or partially abstract.
- OCR confidence can be misleading and may bias reconstruction toward a standard font that was not used.
- Serifs, counters, stems, bowls, joins, baselines, and spacing are useful geometric signals independent of text recognition.
- Human review benefits from seeing grouped text-like regions even when no transcription is provided.

## Decision

Morphea should group letterforms into higher-level lettering structures without making OCR a required stage.

The engine should support grouping hypotheses such as:

- glyph-like component
- letter-like shape
- word-like group
- wordmark or logotype group
- line of lettering
- initials or monogram group
- text-like decorative group

Grouping should use visual and geometric evidence:

- baseline alignment
- x-height and cap-height consistency
- similar stroke or fill style
- regular spacing and kerning-like intervals
- shared slant, rotation, or transform
- repeated letter-like forms
- counters and holes
- stems, bowls, arches, serifs, terminals, and joins
- local reading-direction hypotheses where useful, without transcribing content

OCR may be used later as an optional metadata or review aid, but not as the core reconstruction authority. A missing or wrong OCR result must not prevent grouping, shape reconstruction, or SVG export.

## Consequences

The segment graph should support text-like grouping relationships that are separate from recognized text content.

Layer-mask bundles should expose word-like and lettering-like groups for review.

Evaluation fixtures should include serif lettering, sans lettering, custom logotypes, connected script-like marks, monograms, and pseudo-letter shapes where no valid OCR answer exists.

Export should prefer structured groups and paths for custom lettering. Real SVG `<text>` export should be reserved for cases where font identity, glyph content, and layout are reliable enough for the selected export profile.

## Alternatives Considered

- Require OCR before grouping lettering.
  Reason not chosen: many target inputs contain custom logos or pseudo-lettering where OCR is unreliable or irrelevant.
- Ignore lettering structure and trace each connected component independently.
  Reason not chosen: this loses word-level editability, spacing structure, and repeated-letter relationships.
- Always convert text-like regions to SVG `<text>`.
  Reason not chosen: custom logotypes and outlined lettering often do not correspond to an available font or exact text layout.
- Treat all lettering as generic shapes with no grouping.
  Reason not chosen: it preserves visual output but misses useful structure for editing, review, and layer inference.
