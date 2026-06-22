# M5 Done: Strokes, Repetition, and Lettering Seeds

Date: 2026-06-22
Status: Seeded

## Implemented or Seeded

- Centerline stroke templates and unsupported-stroke fallback.
- Symmetry, repetition, and instance-candidate evidence.
- Pseudo-lettering groups with baseline, spacing, and counter evidence.
- Icon/wordmark separation.
- Mixed-component icon/wordmark separation with a distinct icon color and
  tapered/counter wordmark color.
- Counter-rich icon/wordmark separation with two compound-counter glyphs,
  rounded/ellipse components, tapered geometry, and nonuniform spacing.
- Multicolor icon/wordmark separation into one `icon_group` and two
  independent mixed-component wordmark color groups.
- Icon plus curved-wordmark separation into one `icon_group` and one editable
  `lettering_like_group` with `lettering_group_kind = "curved_logotype"`.
- Multicolor wordmark separation into two independent mixed-component
  `lettering_like_group`s, each preserving editable primitive geometry.
- Tricolor wordmark separation into three independent mixed-component
  `lettering_like_group`s, each preserving editable primitive geometry and
  nonuniform spacing metadata.
- Accent wordmark grouping with small above-baseline accent markers preserved
  inside the editable mixed-component `lettering_like_group`.
- Multi-accent wordmark grouping with two separate above-baseline dot markers
  counted as accent components on the same editable lettering baseline.
- Mixed-accent wordmark grouping with dot and polygonal above-baseline markers
  counted together on the same editable lettering baseline.
- Contrast wordmark grouping with heavier stroke-contrast-like geometry,
  rounded terminals, two counters, tapered components, and nonuniform spacing.
- Variable-spacing wordmark grouping with four distinct inter-glyph gaps and
  explicit `nonuniform_spacing` recovery.
- Rounded-counter wordmark grouping with rounded-rectangle cutouts preserved as
  editable compound-path counters.
- Polygon-counter wordmark grouping with a diamond-like counter preserved as an
  editable compound-path counter.
- Ellipse-counter wordmark grouping with an oval counter preserved as an
  editable compound-path counter.
- Mixed-counter wordmark grouping with rectangular and elliptical cutouts
  preserved together as one editable compound-path counter glyph.
- Cross-counter wordmark grouping with a cross-shaped cutout preserved as an
  editable compound-path counter glyph.
- Star-counter wordmark grouping with a non-convex ten-point cutout preserved
  as an editable compound-path counter glyph.
- Slot-counter wordmark grouping with two line-like rectangular cutouts
  preserved as editable compound-path counters.
- Stacked wordmark row grouping that splits a same-color two-line mark into
  independent mixed-component `lettering_like_group`s.
- Segmented synthetic logotype groups for rectangle stem/bar logos.
- Curved synthetic wordmark groups with rounded-rectangle, ellipse, and
  compound-counter glyph components.
- Mixed-component synthetic wordmark groups with varied glyph heights, polygon
  components, rounded rectangles, ellipses, and compound counters.
- Slanted synthetic wordmark groups with diagonal quadrilateral glyph
  components and `diagonal_component_count` metadata.
- Tapered synthetic wordmark groups with quadrilateral glyph components and
  `tapered_component_count` metadata.
- Lobe-bridge synthetic wordmark groups with a stroke-contrast-like connected
  lobe glyph and `stroke_contrast_component_count` metadata.

## Current Synthetic Logo Corpus

Twenty-eight synthetic logo/logotype Golden fixtures are gated: two segment
logotypes, six icon/wordmark logos, one multicolor wordmark, one tricolor
wordmark, one contrast wordmark, one variable-spacing wordmark, one
rounded-counter wordmark, one polygon-counter wordmark, one lobe-bridge
wordmark, one ellipse-counter wordmark, one mixed-counter wordmark, one
cross-counter wordmark, one star-counter wordmark, one slot-counter wordmark, one stacked wordmark, one
accent wordmark, one multi-accent wordmark, one mixed-accent wordmark, one
curved wordmark, one mixed-component wordmark, one slanted wordmark, and one
tapered wordmark.

## Still Not Claimed

The current work preserves editable geometry and records `ocr_text: null`. OCR,
recognized text, font reconstruction, and live SVG text output remain out of
scope until separately justified.
