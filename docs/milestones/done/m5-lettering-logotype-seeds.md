# M5 Done: Strokes, Repetition, and Lettering Seeds

Date: 2026-06-21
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
- Multicolor wordmark separation into two independent mixed-component
  `lettering_like_group`s, each preserving editable primitive geometry.
- Segmented synthetic logotype groups for rectangle stem/bar logos.
- Curved synthetic wordmark groups with rounded-rectangle, ellipse, and
  compound-counter glyph components.
- Mixed-component synthetic wordmark groups with varied glyph heights, polygon
  components, rounded rectangles, ellipses, and compound counters.
- Slanted synthetic wordmark groups with diagonal quadrilateral glyph
  components and `diagonal_component_count` metadata.
- Tapered synthetic wordmark groups with quadrilateral glyph components and
  `tapered_component_count` metadata.

## Current Synthetic Logo Corpus

Eleven synthetic logo/logotype Golden fixtures are gated: two segment logotypes,
four icon/wordmark logos, one multicolor wordmark, one curved wordmark, one
mixed-component wordmark, one slanted wordmark, and one tapered wordmark.

## Still Not Claimed

The current work preserves editable geometry and records `ocr_text: null`. OCR,
recognized text, font reconstruction, and live SVG text output remain out of
scope until separately justified.
