use crate::raster::{MaterialRegion, detect_deferred_material_regions};
use crate::schema::{
    BoundingBox, Metadata, SceneGraph, SceneGroup, SceneNode, default_schema_version,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum VectorizeError {
    #[error("image error: {0}")]
    Image(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Point {
    x: u32,
    y: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rect {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct RoundedRect {
    rect: Rect,
    rx: f64,
    ry: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct CircleRing {
    cx: f64,
    cy: f64,
    outer_r: f64,
    inner_r: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct RectCircleCutout {
    rect: Rect,
    circle: Ellipse,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RectRectCutout {
    rect: Rect,
    cutouts: Vec<Rect>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RectSingleRectCutout {
    rect: Rect,
    cutout: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct RectRoundedRectCutout {
    rect: Rect,
    cutout: RoundedRect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RectPolygonCutout {
    rect: Rect,
    cutout: PolygonPrimitive,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct LobeBridge {
    bounds: Rect,
    left: Ellipse,
    bridge: Rect,
    right: Ellipse,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RectCrossCutout {
    rect: Rect,
    cutout: Vec<Point>,
}

#[derive(Debug, Clone, PartialEq)]
struct RectMixedCutout {
    rect: Rect,
    cutouts: Vec<CutoutShape>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum CutoutShape {
    Rectangle(Rect),
    Ellipse(Ellipse),
}

impl CutoutShape {
    fn bounds(self) -> Rect {
        match self {
            CutoutShape::Rectangle(rect) => rect,
            CutoutShape::Ellipse(ellipse) => Rect {
                x: (ellipse.cx - ellipse.rx).round() as u32,
                y: (ellipse.cy - ellipse.ry).round() as u32,
                width: (ellipse.rx * 2.0).round() as u32,
                height: (ellipse.ry * 2.0).round() as u32,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PolygonPrimitive {
    bounds: Rect,
    points: [Point; 10],
    point_count: usize,
}

impl PolygonPrimitive {
    fn points(&self) -> &[Point] {
        &self.points[..self.point_count]
    }
}

#[derive(Debug, Clone, PartialEq)]
enum ComponentPrimitive {
    Rectangle(Rect),
    RoundedRect(RoundedRect),
    Ellipse(Ellipse),
    RectCircleCutout(RectCircleCutout),
    RectSingleRectCutout(RectSingleRectCutout),
    RectRoundedRectCutout(RectRoundedRectCutout),
    RectPolygonCutout(RectPolygonCutout),
    RectCrossCutout(RectCrossCutout),
    RectMixedCutout(RectMixedCutout),
    LobeBridge(LobeBridge),
    Polygon(PolygonPrimitive),
}

impl ComponentPrimitive {
    fn bounds(&self) -> Rect {
        match self {
            ComponentPrimitive::Rectangle(rect) => *rect,
            ComponentPrimitive::RoundedRect(rounded_rect) => rounded_rect.rect,
            ComponentPrimitive::Ellipse(ellipse) => Rect {
                x: (ellipse.cx - ellipse.rx).round() as u32,
                y: (ellipse.cy - ellipse.ry).round() as u32,
                width: (ellipse.rx * 2.0).round() as u32,
                height: (ellipse.ry * 2.0).round() as u32,
            },
            ComponentPrimitive::RectCircleCutout(cutout) => cutout.rect,
            ComponentPrimitive::RectSingleRectCutout(cutout) => cutout.rect,
            ComponentPrimitive::RectRoundedRectCutout(cutout) => cutout.rect,
            ComponentPrimitive::RectPolygonCutout(cutout) => cutout.rect,
            ComponentPrimitive::RectCrossCutout(cutout) => cutout.rect,
            ComponentPrimitive::RectMixedCutout(cutout) => cutout.rect,
            ComponentPrimitive::LobeBridge(lobe_bridge) => lobe_bridge.bounds,
            ComponentPrimitive::Polygon(polygon) => polygon.bounds,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct EllipseBehindRectOcclusion {
    ellipse: Ellipse,
    ellipse_fill: [u8; 4],
    occluder: Rect,
    occluder_fill: [u8; 4],
    confidence: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct RectangleBehindEllipseOverlay {
    base_rect: Rect,
    base_fill: [u8; 4],
    foreground_ellipse: Ellipse,
    foreground_fill: [u8; 4],
    confidence: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct EllipseBehindEllipseOverlay {
    base_ellipse: Ellipse,
    base_fill: [u8; 4],
    foreground_ellipse: Ellipse,
    foreground_fill: [u8; 4],
    confidence: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct EllipseBehindRectangleOverlay {
    base_ellipse: Ellipse,
    base_fill: [u8; 4],
    foreground_rect: Rect,
    foreground_fill: [u8; 4],
    confidence: f64,
}

#[derive(Debug, Clone, PartialEq)]
struct EllipseBehindPolygonOverlay {
    base_ellipse: Ellipse,
    base_fill: [u8; 4],
    foreground_polygon: Vec<Point>,
    foreground_fill: [u8; 4],
    confidence: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct RectangleBehindRectangleOverlay {
    base_rect: Rect,
    base_fill: [u8; 4],
    foreground_rect: Rect,
    foreground_fill: [u8; 4],
    confidence: f64,
}

#[derive(Debug, Clone, PartialEq)]
struct RectangleBehindPolygonOverlay {
    base_rect: Rect,
    base_fill: [u8; 4],
    foreground_polygon: Vec<Point>,
    foreground_fill: [u8; 4],
    confidence: f64,
}

#[derive(Debug, Clone, PartialEq)]
struct SameColorSplitCandidate {
    primitives: Vec<SameColorSplitPrimitive>,
    overlap_area: u64,
    render_mismatch_ratio: f64,
    confidence: f64,
    bridge_count: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
enum SameColorSplitPrimitive {
    Rect(Rect),
    Ellipse(Ellipse),
    Polygon(Vec<Point>),
}

#[derive(Debug, Clone, PartialEq)]
struct MaskComponentPixels {
    pixels: Vec<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct LineStroke {
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    width: f64,
    linecap: StrokeLineCap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StrokeLineCap {
    Butt,
    Round,
}

impl StrokeLineCap {
    fn as_str(self) -> &'static str {
        match self {
            StrokeLineCap::Butt => "butt",
            StrokeLineCap::Round => "round",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StrokeLineJoin {
    Miter,
    Round,
}

impl StrokeLineJoin {
    fn as_str(self) -> &'static str {
        match self {
            StrokeLineJoin::Miter => "miter",
            StrokeLineJoin::Round => "round",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct PolylineStroke {
    points: Vec<(f64, f64)>,
    width: f64,
    linecap: StrokeLineCap,
    linejoin: StrokeLineJoin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArcStrokeDirection {
    Upper,
    Lower,
    Left,
    Right,
    UpperRight,
    UpperLeft,
    LowerRight,
    LowerLeft,
}

impl ArcStrokeDirection {
    fn sweep_flag(self) -> u8 {
        match self {
            ArcStrokeDirection::Upper => 1,
            ArcStrokeDirection::Lower => 0,
            ArcStrokeDirection::Left => 0,
            ArcStrokeDirection::Right => 1,
            ArcStrokeDirection::UpperRight => 1,
            ArcStrokeDirection::UpperLeft => 0,
            ArcStrokeDirection::LowerRight => 0,
            ArcStrokeDirection::LowerLeft => 1,
        }
    }

    fn centerline_angle(self, t: f64) -> f64 {
        match self {
            ArcStrokeDirection::Upper => std::f64::consts::PI * (1.0 - t),
            ArcStrokeDirection::Lower => std::f64::consts::PI * (1.0 + t),
            ArcStrokeDirection::Left => std::f64::consts::FRAC_PI_2 * (1.0 + 2.0 * t),
            ArcStrokeDirection::Right => std::f64::consts::FRAC_PI_2 * (1.0 - 2.0 * t),
            ArcStrokeDirection::UpperRight => std::f64::consts::FRAC_PI_2 * (1.0 - t),
            ArcStrokeDirection::UpperLeft => std::f64::consts::FRAC_PI_2 * (1.0 + t),
            ArcStrokeDirection::LowerRight => std::f64::consts::FRAC_PI_2 * (t - 1.0),
            ArcStrokeDirection::LowerLeft => -std::f64::consts::FRAC_PI_2 * (1.0 + t),
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            ArcStrokeDirection::Upper => "upper",
            ArcStrokeDirection::Lower => "lower",
            ArcStrokeDirection::Left => "left",
            ArcStrokeDirection::Right => "right",
            ArcStrokeDirection::UpperRight => "upper_right",
            ArcStrokeDirection::UpperLeft => "upper_left",
            ArcStrokeDirection::LowerRight => "lower_right",
            ArcStrokeDirection::LowerLeft => "lower_left",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ArcStroke {
    cx: f64,
    cy: f64,
    radius: f64,
    width: f64,
    linecap: StrokeLineCap,
    direction: ArcStrokeDirection,
}

const ARC_STROKE_CENTERLINE_SAMPLES: usize = 9;

#[derive(Debug, Clone, PartialEq)]
pub struct BaselineVectorization {
    pub svg: String,
    pub path_count: u32,
    pub node_count: u32,
    pub scene_graph: SceneGraph,
}

impl BaselineVectorization {
    fn with_editability_metadata(mut self) -> Self {
        annotate_scene_graph_layer_order(&mut self.scene_graph);
        annotate_scene_graph_construction_decisions(&mut self.scene_graph);
        self.scene_graph
            .metadata
            .insert("path_count".to_owned(), serde_json::json!(self.path_count));
        self.scene_graph
            .metadata
            .insert("node_count".to_owned(), serde_json::json!(self.node_count));
        self.scene_graph.metadata.insert(
            "editability_cost".to_owned(),
            serde_json::json!(editability_cost(self.path_count, self.node_count)),
        );
        self.scene_graph.metadata.insert(
            "editability_cost_model".to_owned(),
            serde_json::json!("node_count + 4 * path_count"),
        );
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VectorizeOptions {
    pub background: Option<[u8; 3]>,
    pub color_tolerance: u8,
    pub contour_simplification_tolerance: Option<f64>,
}

impl Default for VectorizeOptions {
    fn default() -> Self {
        Self {
            background: None,
            color_tolerance: 8,
            contour_simplification_tolerance: None,
        }
    }
}

fn annotate_scene_graph_layer_order(scene_graph: &mut SceneGraph) {
    scene_graph.metadata.insert(
        "layer_ordering".to_owned(),
        serde_json::json!("svg_paint_order"),
    );

    for (index, node) in scene_graph.nodes.iter_mut().enumerate() {
        node.metadata
            .entry("layer_index".to_owned())
            .or_insert_with(|| serde_json::json!(index));
        node.metadata
            .entry("z_order".to_owned())
            .or_insert_with(|| serde_json::json!(index));
    }
}

const BACKGROUND_OVERLAY_CUTOUT_ALTERNATIVE: &str = "background_overlay_cutout";

fn annotate_scene_graph_construction_decisions(scene_graph: &mut SceneGraph) {
    let mut decisions = scene_graph
        .nodes
        .iter()
        .filter_map(construction_decision_for_node)
        .collect::<Vec<_>>();
    decisions.extend(
        scene_graph
            .groups
            .iter()
            .filter_map(construction_decision_for_group),
    );
    if !decisions.is_empty() {
        scene_graph.metadata.insert(
            "construction_decisions".to_owned(),
            serde_json::Value::Array(decisions),
        );
    }
}

fn construction_decision_for_node(node: &SceneNode) -> Option<serde_json::Value> {
    let selected = node
        .metadata
        .get("construction")
        .and_then(|value| value.as_str());
    let rejected = node
        .metadata
        .get("rejected_alternative")
        .and_then(|value| value.as_str());
    if selected.is_none() && rejected.is_none() {
        return None;
    }

    let mut decision = serde_json::Map::new();
    decision.insert(
        "node_id".to_owned(),
        serde_json::json!(node.node_id.as_str()),
    );
    decision.insert(
        "node_kind".to_owned(),
        serde_json::json!(node.kind.as_str()),
    );
    decision.insert("decision".to_owned(), serde_json::json!("selected"));
    if let Some(selected) = selected {
        decision.insert(
            "selected_construction".to_owned(),
            serde_json::json!(selected),
        );
    }
    if let Some(rejected) = rejected {
        decision.insert(
            "rejected_alternatives".to_owned(),
            serde_json::json!([rejected]),
        );
    }
    if let Some(confidence) = node
        .metadata
        .get("amodal_confidence")
        .or_else(|| node.metadata.get("candidate_confidence"))
        .and_then(|value| value.as_f64())
    {
        decision.insert("confidence".to_owned(), serde_json::json!(confidence));
    }
    if let Some(candidates) = node.metadata.get("report_only_candidates") {
        decision.insert("report_only_candidates".to_owned(), candidates.clone());
    }

    Some(serde_json::Value::Object(decision))
}

fn construction_decision_for_group(group: &SceneGroup) -> Option<serde_json::Value> {
    let relationship = group
        .metadata
        .get("relationship")
        .and_then(|value| value.as_str())?;

    let (selected, rejected) = match relationship {
        "same_color_repetition" => {
            let selected = if group
                .metadata
                .get("export_strategy")
                .and_then(|value| value.as_str())
                == Some("svg_symbol_use_instances")
            {
                "svg_symbol_use_instances"
            } else {
                "same_color_repetition_group"
            };
            let rejected = if group
                .metadata
                .get("instance_candidate")
                .and_then(|value| value.as_bool())
                == Some(false)
            {
                Some("svg_symbol_use_instances")
            } else {
                None
            };
            (selected, rejected)
        }
        "lettering_like_group" => ("lettering_like_group", None),
        "icon_group" => ("icon_group", None),
        _ => return None,
    };

    let mut decision = serde_json::Map::new();
    decision.insert(
        "group_id".to_owned(),
        serde_json::json!(group.group_id.as_str()),
    );
    decision.insert("group_kind".to_owned(), serde_json::json!(relationship));
    decision.insert("decision".to_owned(), serde_json::json!("selected"));
    decision.insert(
        "selected_construction".to_owned(),
        serde_json::json!(selected),
    );
    if let Some(rejected) = rejected {
        decision.insert(
            "rejected_alternatives".to_owned(),
            serde_json::json!([rejected]),
        );
    }
    if let Some(confidence) = group
        .metadata
        .get("grouping_confidence")
        .and_then(|value| value.as_f64())
    {
        decision.insert("confidence".to_owned(), serde_json::json!(confidence));
    }

    Some(serde_json::Value::Object(decision))
}

fn editability_cost(path_count: u32, node_count: u32) -> u32 {
    node_count + (path_count * 4)
}

pub fn vectorize_visible_alpha_to_svg(
    input_path: impl AsRef<Path>,
) -> Result<String, VectorizeError> {
    Ok(vectorize_visible_alpha_baseline(input_path)?.svg)
}

pub fn vectorize_visible_alpha_baseline(
    input_path: impl AsRef<Path>,
) -> Result<BaselineVectorization, VectorizeError> {
    vectorize_visible_alpha_baseline_with_options(input_path, VectorizeOptions::default())
}

pub fn vectorize_visible_alpha_baseline_with_options(
    input_path: impl AsRef<Path>,
    options: VectorizeOptions,
) -> Result<BaselineVectorization, VectorizeError> {
    let (width, height, raw) = load_rgba_input(input_path)?;
    let raw = normalize_vectorize_input(raw, options);
    Ok(
        faithful_baseline_from_rgba(&raw, width, height, options.color_tolerance)
            .with_editability_metadata(),
    )
}

pub fn vectorize_visible_alpha_editable(
    input_path: impl AsRef<Path>,
) -> Result<BaselineVectorization, VectorizeError> {
    vectorize_visible_alpha_editable_with_options(input_path, VectorizeOptions::default())
}

pub fn vectorize_visible_alpha_editable_with_options(
    input_path: impl AsRef<Path>,
    options: VectorizeOptions,
) -> Result<BaselineVectorization, VectorizeError> {
    let (width, height, raw) = load_rgba_input(input_path)?;
    let raw = normalize_vectorize_input(raw, options);
    let color_seeds = dominant_opaque_color_seeds(&raw);
    let color_seed_count = color_seeds.len();
    if let Some(vectorization) =
        degraded_alpha_primitive_from_rgba(&raw, width, height, &color_seeds)
    {
        return Ok(vectorization.with_editability_metadata());
    }
    if let Some(vectorization) = material_vectorization_from_rgba(&raw, width, height) {
        return Ok(vectorization.with_editability_metadata());
    }
    if color_seed_count == 1 {
        if let Some(vectorization) = single_color_lettering_components_from_rgba(
            &raw,
            width,
            height,
            options.color_tolerance,
        ) {
            return Ok(vectorization.with_editability_metadata());
        }
    }
    if color_seed_count > 1 {
        if compact_opaque_color_seed_cluster(&color_seeds) {
            if let Some(vectorization) = single_color_lettering_components_from_rgba(
                &raw,
                width,
                height,
                options.color_tolerance,
            ) {
                return Ok(vectorization.with_editability_metadata());
            }
        }
        return Ok(color_segment_editable_from_rgba(
            &raw,
            width,
            height,
            options.color_tolerance,
            options.contour_simplification_tolerance,
        )
        .with_editability_metadata());
    }
    let (mask, fill) = alpha_mask_and_dominant_fill(&raw);
    if let Some(rect) = detect_solid_axis_aligned_rectangle(&mask, width, height) {
        if let Some(stroke) = axis_aligned_butt_cap_stroke_from_rect(rect) {
            return Ok(
                line_stroke_vectorization(width, height, fill, stroke).with_editability_metadata()
            );
        }
        return Ok(rect_vectorization(width, height, fill, rect).with_editability_metadata());
    }
    if let Some(rects) = detect_axis_aligned_rectangle_components(&mask, width, height) {
        return Ok(
            rectangles_vectorization(width, height, fill, &rects).with_editability_metadata()
        );
    }
    if let Some(circles) = detect_axis_aligned_circle_components(&mask, width, height) {
        return Ok(
            circle_components_vectorization(width, height, fill, &circles)
                .with_editability_metadata(),
        );
    }
    if let Some(ellipses) = detect_axis_aligned_ellipse_components(&mask, width, height) {
        return Ok(
            ellipse_components_vectorization(width, height, fill, &ellipses)
                .with_editability_metadata(),
        );
    }
    if let Some(stroke) = detect_arc_round_cap_stroke(&mask, width, height) {
        return Ok(
            arc_stroke_vectorization(width, height, fill, stroke).with_editability_metadata()
        );
    }
    if let Some(polygons) = detect_polygon_components(&mask, width, height) {
        return Ok(
            polygon_components_vectorization(width, height, fill, &polygons)
                .with_editability_metadata(),
        );
    }
    if let Some(components) = detect_lettering_component_primitives(&mask, width, height) {
        return Ok(
            lettering_component_primitives_vectorization(width, height, fill, &components)
                .with_editability_metadata(),
        );
    }
    if let Some(rows) = detect_lettering_component_primitive_rows(&mask, width, height) {
        return Ok(
            lettering_component_primitive_rows_vectorization(width, height, fill, &rows)
                .with_editability_metadata(),
        );
    }
    if let Some(ellipse) = detect_solid_axis_aligned_ellipse(&mask, width, height) {
        return Ok(ellipse_vectorization(width, height, fill, ellipse).with_editability_metadata());
    }
    if let Some(rounded_rect) = detect_solid_axis_aligned_rounded_rect(&mask, width, height) {
        if let Some(stroke) = axis_aligned_stroke_from_rounded_rect(rounded_rect) {
            return Ok(
                line_stroke_vectorization(width, height, fill, stroke).with_editability_metadata()
            );
        }
        return Ok(
            rounded_rect_vectorization(width, height, fill, rounded_rect)
                .with_editability_metadata(),
        );
    }
    if let Some(stroke) = detect_diagonal_butt_cap_stroke(&mask, width, height) {
        return Ok(
            line_stroke_vectorization(width, height, fill, stroke).with_editability_metadata()
        );
    }
    if let Some(stroke) = detect_diagonal_round_cap_stroke(&mask, width, height) {
        return Ok(
            line_stroke_vectorization(width, height, fill, stroke).with_editability_metadata()
        );
    }
    if let Some(stroke) = detect_miter_join_polyline_stroke(&mask, width, height) {
        return Ok(
            polyline_stroke_vectorization(width, height, fill, &stroke).with_editability_metadata()
        );
    }
    if let Some(stroke) = detect_round_join_polyline_stroke(&mask, width, height) {
        return Ok(
            polyline_stroke_vectorization(width, height, fill, &stroke).with_editability_metadata()
        );
    }
    if let Some(cutout) = detect_rect_with_circle_cutout(&mask, width, height) {
        return Ok(
            rect_circle_cutout_vectorization(width, height, fill, cutout)
                .with_editability_metadata(),
        );
    }
    if let Some(cutout) = detect_rect_with_rect_cutout(&mask, width, height) {
        return Ok(
            rect_rect_cutout_vectorization(width, height, fill, cutout).with_editability_metadata()
        );
    }
    if let Some(cutout) = detect_rect_with_rounded_rect_cutout(&mask, &raw, width, height) {
        return Ok(
            rect_rounded_rect_cutout_vectorization(width, height, fill, cutout)
                .with_editability_metadata(),
        );
    }
    if let Some(cutout) = detect_rect_with_polygon_cutout(&mask, width, height) {
        return Ok(
            rect_polygon_cutout_vectorization(width, height, fill, cutout)
                .with_editability_metadata(),
        );
    }
    if let Some(cutout) = detect_rect_with_cross_cutout(&mask, width, height) {
        return Ok(
            rect_cross_cutout_vectorization(width, height, fill, &cutout)
                .with_editability_metadata(),
        );
    }
    if let Some(cutout) = detect_rect_with_mixed_cutouts(&mask, width, height) {
        return Ok(rect_mixed_cutout_vectorization(width, height, fill, cutout)
            .with_editability_metadata());
    }
    if let Some(ring) = detect_concentric_circle_ring(&mask, width, height) {
        return Ok(circle_ring_vectorization(width, height, fill, ring).with_editability_metadata());
    }
    if let Some(star) = detect_upright_star(&mask, width, height) {
        return Ok(named_polygon_vectorization(
            width,
            height,
            fill,
            &star,
            "star",
            "editable_star",
        )
        .with_editability_metadata());
    }
    if let Some(hexagon) = detect_upright_hexagon(&mask, width, height) {
        return Ok(polygon_vectorization(width, height, fill, &hexagon).with_editability_metadata());
    }
    if let Some(pentagon) = detect_upright_pentagon(&mask, width, height) {
        return Ok(
            polygon_vectorization(width, height, fill, &pentagon).with_editability_metadata()
        );
    }
    if let Some(polygon) = detect_simple_polygon(&mask, width, height, 6) {
        return Ok(polygon_vectorization(width, height, fill, &polygon).with_editability_metadata());
    }
    if let Some(vectorization) =
        single_color_lettering_components_from_rgba(&raw, width, height, options.color_tolerance)
    {
        return Ok(vectorization.with_editability_metadata());
    }
    if let Some(vectorization) =
        same_color_overlap_ambiguity_fallback_from_mask(&mask, width, height, fill)
    {
        return Ok(vectorization.with_editability_metadata());
    }

    Ok(contour_baseline_from_mask(&mask, width, height, fill).with_editability_metadata())
}

fn single_color_lettering_components_from_rgba(
    raw: &[u8],
    width: u32,
    height: u32,
    color_tolerance: u8,
) -> Option<BaselineVectorization> {
    let seed = *dominant_opaque_color_seeds(raw).first()?;
    let mask = color_family_mask(raw, seed, 0);
    if let Some(components) = detect_lettering_component_primitives(&mask, width, height) {
        return Some(lettering_component_primitives_vectorization(
            width,
            height,
            seed,
            &components,
        ));
    }
    if let Some(rows) = detect_lettering_component_primitive_rows(&mask, width, height) {
        return Some(lettering_component_primitive_rows_vectorization(
            width, height, seed, &rows,
        ));
    }
    if color_tolerance == 0 {
        return None;
    }

    let mask = color_family_mask(raw, seed, color_tolerance);
    if let Some(components) = detect_lettering_component_primitives(&mask, width, height) {
        return Some(lettering_component_primitives_vectorization(
            width,
            height,
            seed,
            &components,
        ));
    }
    detect_lettering_component_primitive_rows(&mask, width, height)
        .map(|rows| lettering_component_primitive_rows_vectorization(width, height, seed, &rows))
}

fn degraded_alpha_primitive_from_rgba(
    raw: &[u8],
    width: u32,
    height: u32,
    color_seeds: &[[u8; 4]],
) -> Option<BaselineVectorization> {
    if color_seeds.len() <= 8 || !compact_opaque_color_seed_cluster(color_seeds) {
        return None;
    }
    if high_coverage_gradient_material(raw, width, height) {
        return None;
    }
    let color_seed_count = color_seeds.len();

    let (mask, fill) = alpha_mask_and_dominant_fill(raw);
    if let Some(ellipse) = detect_solid_axis_aligned_ellipse(&mask, width, height) {
        return Some(annotate_degraded_alpha_fallback(
            ellipse_vectorization(width, height, fill, ellipse),
            color_seed_count,
        ));
    }
    if let Some(rect) = detect_solid_axis_aligned_rectangle(&mask, width, height) {
        let vectorization = if let Some(stroke) = axis_aligned_butt_cap_stroke_from_rect(rect) {
            line_stroke_vectorization(width, height, fill, stroke)
        } else {
            rect_vectorization(width, height, fill, rect)
        };
        return Some(annotate_degraded_alpha_fallback(
            vectorization,
            color_seed_count,
        ));
    }
    if let Some(star) = detect_upright_star(&mask, width, height) {
        return Some(annotate_degraded_alpha_fallback(
            named_polygon_vectorization(
                width,
                height,
                fill,
                &star,
                "star",
                "editable_degraded_alpha_star",
            ),
            color_seed_count,
        ));
    }
    let polygon = detect_upright_triangle(&mask, width, height)
        .or_else(|| detect_upright_hexagon(&mask, width, height))
        .or_else(|| detect_upright_pentagon(&mask, width, height))
        .or_else(|| detect_simple_polygon(&mask, width, height, 6))?;
    Some(annotate_degraded_alpha_fallback(
        polygon_vectorization(width, height, fill, &polygon),
        color_seed_count,
    ))
}

fn high_coverage_gradient_material(raw: &[u8], width: u32, height: u32) -> bool {
    let visible_pixels = count_visible_pixels(raw);
    detect_deferred_material_regions(raw, width, height, visible_pixels)
        .first()
        .is_some_and(|region| {
            region.kind == "gradient" && ratio_u64(region.pixel_count, visible_pixels) >= 0.90
        })
}

fn annotate_degraded_alpha_fallback(
    mut vectorization: BaselineVectorization,
    color_seed_count: usize,
) -> BaselineVectorization {
    vectorization.scene_graph.scene_id = "editable_degraded_alpha_primitive".to_owned();
    vectorization.scene_graph.metadata.insert(
        "degradation_fallback".to_owned(),
        serde_json::json!("alpha_geometry_from_fragmented_color"),
    );
    vectorization.scene_graph.metadata.insert(
        "color_seed_count".to_owned(),
        serde_json::json!(color_seed_count),
    );
    vectorization
}

fn compact_opaque_color_seed_cluster(color_seeds: &[[u8; 4]]) -> bool {
    if color_seeds.is_empty() {
        return false;
    }

    let considered = color_seeds.len().min(32);
    let trim = (considered / 10).min(3);
    for channel in 0..3 {
        let mut values: Vec<u8> = color_seeds
            .iter()
            .take(considered)
            .map(|seed| seed[channel])
            .collect();
        values.sort_unstable();
        let low = values[trim];
        let high = values[values.len() - 1 - trim];
        if high - low > 64 {
            return false;
        }
    }
    true
}

fn material_vectorization_from_rgba(
    raw: &[u8],
    width: u32,
    height: u32,
) -> Option<BaselineVectorization> {
    let visible_pixels = count_visible_pixels(raw);
    let regions = detect_deferred_material_regions(raw, width, height, visible_pixels);
    let region = regions.first()?;
    if region.kind == "shadow" {
        if let Some(vectorization) =
            shadow_material_vectorization_from_rgba(raw, width, height, region, regions.len())
        {
            return Some(vectorization);
        }
        return None;
    }
    if ratio_u64(region.pixel_count, visible_pixels) < 0.90 {
        return None;
    }
    if region.kind == "gradient" {
        if let Some(vectorization) = gradient_material_foreground_vectorization_from_rgba(
            raw,
            width,
            height,
            region,
            regions.len(),
        ) {
            return Some(vectorization);
        }
        if let Some(vectorization) =
            gradient_material_vectorization_from_rgba(raw, width, height, region, regions.len())
        {
            return Some(vectorization);
        }
    }
    if region.kind == "transparency" {
        if let Some(vectorization) =
            transparency_material_vectorization_from_rgba(raw, width, height, region, regions.len())
        {
            return Some(vectorization);
        }
    }

    let fill = average_visible_rgba(raw)?;
    let (mask, _) = alpha_mask_and_dominant_fill(raw);
    let shape = detected_material_shape_element(fill, &mask, width, height).unwrap_or_else(|| {
        let rect = rect_from_bbox(region.bbox);
        MaterialShapeElement {
            element: material_rect_element(fill, rect),
            node_count: 4,
            kind: "rectangle",
            bbox: bounding_box_from_rect(rect),
            metadata: Metadata::new(),
        }
    });
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">{element}</svg>
"#,
        element = shape.element.as_str(),
    );
    let mut node = scene_node_with_metadata(
        "node_000",
        "deferred_material",
        [
            ("material_kind", serde_json::json!(region.kind)),
            ("strategy", serde_json::json!(region.strategy)),
            ("confidence", serde_json::json!(region.confidence)),
            ("pixel_count", serde_json::json!(region.pixel_count)),
            ("shape_hint", serde_json::json!(shape.kind)),
            ("fallback", serde_json::json!("single_shape_placeholder")),
            ("avg_fill", serde_json::json!(rgba_to_css(fill))),
            ("bbox", serde_json::json!(shape.bbox)),
        ],
    );
    node.metadata.extend(shape.metadata);
    node.metadata.extend(
        region
            .metadata
            .clone()
            .into_iter()
            .map(|(key, value)| (format!("material_{key}"), value)),
    );
    let mut scene_graph = scene_graph("editable_deferred_material_placeholder", vec![node]);
    scene_graph.metadata.insert(
        "material_export".to_owned(),
        serde_json::json!("deferred_placeholder"),
    );
    scene_graph.metadata.insert(
        "material_region_count".to_owned(),
        serde_json::json!(regions.len()),
    );

    Some(BaselineVectorization {
        svg,
        path_count: 1,
        node_count: shape.node_count,
        scene_graph,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ShadowMaterialFit {
    ellipse: Ellipse,
    color: [u8; 3],
    max_opacity: f64,
    pixel_count: u64,
    bbox: BoundingBox,
}

#[derive(Debug, Clone, PartialEq)]
struct GradientMaterialPaint {
    gradient_kind: &'static str,
    defs: String,
    fill_url: &'static str,
    sampled_stops: Vec<[u8; 3]>,
}

#[derive(Debug, Clone, PartialEq)]
struct MaterialShapeElement {
    element: String,
    node_count: u32,
    kind: &'static str,
    bbox: BoundingBox,
    metadata: Metadata,
}

fn shadow_material_vectorization_from_rgba(
    raw: &[u8],
    width: u32,
    height: u32,
    region: &MaterialRegion,
    material_region_count: usize,
) -> Option<BaselineVectorization> {
    let shadow = infer_shadow_material_fit(raw, width, height)?;
    let (foreground_mask, foreground_fill) = high_alpha_foreground_mask_and_fill(raw)?;
    let foreground_shape =
        detected_material_shape_element(foreground_fill, &foreground_mask, width, height)?;
    let defs = radial_alpha_gradient_defs("shadow_000", shadow.color, shadow.max_opacity);
    let shadow_element = shadow_ellipse_element("url(#shadow_000)", shadow.ellipse);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}"><defs>{defs}</defs>{shadow_element}{foreground_element}</svg>
"#,
        foreground_element = foreground_shape.element.as_str(),
    );
    let mut shadow_node = scene_node_with_metadata(
        "node_000",
        "shadow_material",
        [
            ("material_kind", serde_json::json!("shadow")),
            ("strategy", serde_json::json!("reconstruct_material")),
            ("shadow_kind", serde_json::json!("radial_alpha_ellipse")),
            ("bbox", serde_json::json!(shadow.bbox)),
            ("center_x", serde_json::json!(shadow.ellipse.cx)),
            ("center_y", serde_json::json!(shadow.ellipse.cy)),
            ("radius_x", serde_json::json!(shadow.ellipse.rx)),
            ("radius_y", serde_json::json!(shadow.ellipse.ry)),
            ("sampled_color", serde_json::json!(shadow.color)),
            ("max_opacity", serde_json::json!(shadow.max_opacity)),
            ("confidence", serde_json::json!(region.confidence)),
            ("pixel_count", serde_json::json!(shadow.pixel_count)),
            ("construction", serde_json::json!("shadow_reconstruction")),
            (
                "rejected_alternative",
                serde_json::json!("deferred_material_placeholder"),
            ),
        ],
    );
    shadow_node.metadata.extend(
        region
            .metadata
            .clone()
            .into_iter()
            .map(|(key, value)| (format!("material_{key}"), value)),
    );
    let mut foreground_node = scene_node_with_metadata(
        "node_001",
        foreground_shape.kind,
        [
            ("bbox", serde_json::json!(foreground_shape.bbox)),
            ("fill", serde_json::json!(rgba_to_css(foreground_fill))),
            (
                "construction",
                serde_json::json!("foreground_material_shape"),
            ),
        ],
    );
    foreground_node.metadata.extend(foreground_shape.metadata);
    let mut scene_graph = scene_graph(
        "editable_shadow_material_layers",
        vec![shadow_node, foreground_node],
    );
    scene_graph.metadata.insert(
        "material_export".to_owned(),
        serde_json::json!("shadow_reconstruction"),
    );
    scene_graph.metadata.insert(
        "material_region_count".to_owned(),
        serde_json::json!(material_region_count),
    );

    Some(BaselineVectorization {
        svg,
        path_count: 2,
        node_count: 4 + foreground_shape.node_count,
        scene_graph,
    })
}

fn transparency_material_vectorization_from_rgba(
    raw: &[u8],
    width: u32,
    height: u32,
    region: &MaterialRegion,
    material_region_count: usize,
) -> Option<BaselineVectorization> {
    let fill = average_visible_rgba(raw)?;
    if fill[3] == 255 {
        return None;
    }
    let (mask, _) = alpha_mask_and_dominant_fill(raw);
    let shape = detected_material_shape_element(fill, &mask, width, height)?;
    if shape.bbox != region.bbox {
        return None;
    }
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">{element}</svg>
"#,
        element = shape.element.as_str(),
    );
    let mut node = scene_node_with_metadata(
        "node_000",
        "transparency_material",
        [
            ("material_kind", serde_json::json!("transparency")),
            ("strategy", serde_json::json!("reconstruct_material")),
            ("transparency_kind", serde_json::json!("uniform_alpha")),
            ("shape_hint", serde_json::json!(shape.kind)),
            ("bbox", serde_json::json!(shape.bbox)),
            ("avg_fill", serde_json::json!(rgba_to_css(fill))),
            (
                "fill_opacity",
                serde_json::json!(f64::from(fill[3]) / 255.0),
            ),
            ("confidence", serde_json::json!(region.confidence)),
            ("pixel_count", serde_json::json!(region.pixel_count)),
            (
                "construction",
                serde_json::json!("transparency_reconstruction"),
            ),
            (
                "rejected_alternative",
                serde_json::json!("deferred_material_placeholder"),
            ),
        ],
    );
    node.metadata.extend(shape.metadata);
    node.metadata.extend(
        region
            .metadata
            .clone()
            .into_iter()
            .map(|(key, value)| (format!("material_{key}"), value)),
    );
    let mut scene_graph = scene_graph("editable_transparency_material", vec![node]);
    scene_graph.metadata.insert(
        "material_export".to_owned(),
        serde_json::json!("transparency_reconstruction"),
    );
    scene_graph.metadata.insert(
        "material_region_count".to_owned(),
        serde_json::json!(material_region_count),
    );

    Some(BaselineVectorization {
        svg,
        path_count: 1,
        node_count: shape.node_count,
        scene_graph,
    })
}

fn gradient_material_vectorization_from_rgba(
    raw: &[u8],
    width: u32,
    height: u32,
    region: &MaterialRegion,
    material_region_count: usize,
) -> Option<BaselineVectorization> {
    let (mask, _) = alpha_mask_and_dominant_fill(raw);
    let rect = detect_solid_axis_aligned_rectangle(&mask, width, height)?;
    if !rect_matches_bbox(rect, region.bbox) {
        return None;
    }
    let axis_hint = region.metadata.get("axis_hint")?.as_str()?;
    let paint = gradient_material_paint_for_rect(raw, width, rect, axis_hint)?;
    let element = format!(
        r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{fill_url}"/>"#,
        rect.x,
        rect.y,
        rect.width,
        rect.height,
        fill_url = paint.fill_url,
    );
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}"><defs>{defs}</defs>{element}</svg>
"#,
        defs = paint.defs,
    );
    let mut node = scene_node_with_metadata(
        "node_000",
        "gradient_material",
        [
            ("material_kind", serde_json::json!("gradient")),
            ("strategy", serde_json::json!("reconstruct_material")),
            ("gradient_kind", serde_json::json!(paint.gradient_kind)),
            ("shape_hint", serde_json::json!("rectangle")),
            ("bbox", serde_json::json!(rect_bbox(rect))),
            ("sampled_stops", serde_json::json!(paint.sampled_stops)),
            ("confidence", serde_json::json!(region.confidence)),
            ("pixel_count", serde_json::json!(region.pixel_count)),
            ("construction", serde_json::json!("gradient_reconstruction")),
            (
                "rejected_alternative",
                serde_json::json!("deferred_material_placeholder"),
            ),
        ],
    );
    node.metadata.extend(
        region
            .metadata
            .clone()
            .into_iter()
            .map(|(key, value)| (format!("material_{key}"), value)),
    );
    let mut scene_graph = scene_graph("editable_gradient_material", vec![node]);
    scene_graph.metadata.insert(
        "material_export".to_owned(),
        serde_json::json!("gradient_reconstruction"),
    );
    scene_graph.metadata.insert(
        "material_region_count".to_owned(),
        serde_json::json!(material_region_count),
    );

    Some(BaselineVectorization {
        svg,
        path_count: 1,
        node_count: 4,
        scene_graph,
    })
}

fn gradient_material_foreground_vectorization_from_rgba(
    raw: &[u8],
    width: u32,
    height: u32,
    region: &MaterialRegion,
    material_region_count: usize,
) -> Option<BaselineVectorization> {
    let base_rect = rect_from_bbox(region.bbox);
    let axis_hint = region.metadata.get("axis_hint")?.as_str()?;
    let (foreground_mask, foreground_fill, foreground_pixels) =
        dominant_opaque_foreground_mask(raw, width, region.bbox, region.pixel_count)?;
    let foreground_ratio = ratio_u64(foreground_pixels, region.pixel_count);
    if !(0.03..=0.35).contains(&foreground_ratio) {
        return None;
    }
    let foreground_shapes =
        detected_material_shape_elements(foreground_fill, &foreground_mask, width, height)?;
    if !foreground_shapes
        .iter()
        .all(|shape| bbox_inside_rect(shape.bbox, base_rect))
    {
        return None;
    }
    let paint = gradient_material_paint_for_rect(raw, width, base_rect, axis_hint)?;
    let base_element = format!(
        r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{}"/>"#,
        base_rect.x, base_rect.y, base_rect.width, base_rect.height, paint.fill_url,
    );
    let foreground_elements = foreground_shapes
        .iter()
        .map(|shape| shape.element.as_str())
        .collect::<Vec<_>>()
        .join("");
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}"><defs>{defs}</defs>{base_element}{foreground_elements}</svg>
"#,
        defs = paint.defs,
    );
    let mut gradient_node = scene_node_with_metadata(
        "node_000",
        "gradient_material",
        [
            ("material_kind", serde_json::json!("gradient")),
            ("strategy", serde_json::json!("reconstruct_material")),
            ("gradient_kind", serde_json::json!(paint.gradient_kind)),
            ("shape_hint", serde_json::json!("rectangle")),
            ("bbox", serde_json::json!(rect_bbox(base_rect))),
            ("sampled_stops", serde_json::json!(paint.sampled_stops)),
            ("confidence", serde_json::json!(region.confidence)),
            ("pixel_count", serde_json::json!(region.pixel_count)),
            ("construction", serde_json::json!("gradient_reconstruction")),
            (
                "rejected_alternative",
                serde_json::json!("deferred_material_placeholder"),
            ),
        ],
    );
    gradient_node.metadata.extend(
        region
            .metadata
            .clone()
            .into_iter()
            .map(|(key, value)| (format!("material_{key}"), value)),
    );
    let foreground_node_count = foreground_shapes
        .iter()
        .map(|shape| shape.node_count)
        .sum::<u32>();
    let foreground_shape_count = foreground_shapes.len() as u32;
    let mut nodes = vec![gradient_node];
    for (index, shape) in foreground_shapes.into_iter().enumerate() {
        let node_id = format!("node_{:03}", index + 1);
        let mut foreground_node = scene_node_with_metadata(
            &node_id,
            shape.kind,
            [
                ("bbox", serde_json::json!(shape.bbox)),
                ("fill", serde_json::json!(rgba_to_css(foreground_fill))),
                ("foreground_ratio", serde_json::json!(foreground_ratio)),
                (
                    "construction",
                    serde_json::json!("foreground_material_shape"),
                ),
            ],
        );
        foreground_node.metadata.extend(shape.metadata);
        nodes.push(foreground_node);
    }
    let mut scene_graph = scene_graph("editable_gradient_material_layers", nodes);
    scene_graph.metadata.insert(
        "material_export".to_owned(),
        serde_json::json!("gradient_reconstruction_with_foreground"),
    );
    scene_graph.metadata.insert(
        "material_region_count".to_owned(),
        serde_json::json!(material_region_count),
    );

    Some(BaselineVectorization {
        svg,
        path_count: 1 + foreground_shape_count,
        node_count: 4 + foreground_node_count,
        scene_graph,
    })
}

fn gradient_material_paint_for_rect(
    raw: &[u8],
    width: u32,
    rect: Rect,
    axis_hint: &str,
) -> Option<GradientMaterialPaint> {
    match axis_hint {
        "linear_x" => {
            let start = mean_visible_rgb_for_column(raw, width, rect, rect.x)?;
            let end = mean_visible_rgb_for_column(raw, width, rect, rect.x + rect.width - 1)?;
            let y = f64::from(rect.y) + f64::from(rect.height) / 2.0;
            let x1 = f64::from(rect.x) + 0.5;
            let x2 = f64::from(rect.x + rect.width) - 0.5;
            Some(GradientMaterialPaint {
                gradient_kind: "linear_x",
                defs: linear_gradient_defs("gradient_000", x1, y, x2, y, start, end),
                fill_url: "url(#gradient_000)",
                sampled_stops: vec![start, end],
            })
        }
        "linear_y" => {
            let start = mean_visible_rgb_for_row(raw, width, rect, rect.y)?;
            let end = mean_visible_rgb_for_row(raw, width, rect, rect.y + rect.height - 1)?;
            let x = f64::from(rect.x) + f64::from(rect.width) / 2.0;
            let y1 = f64::from(rect.y) + 0.5;
            let y2 = f64::from(rect.y + rect.height) - 0.5;
            Some(GradientMaterialPaint {
                gradient_kind: "linear_y",
                defs: linear_gradient_defs("gradient_000", x, y1, x, y2, start, end),
                fill_url: "url(#gradient_000)",
                sampled_stops: vec![start, end],
            })
        }
        "radial" => {
            let center = mean_visible_rgb_for_center_area(raw, width, rect, 2)?;
            let edge = mean_visible_rgb_for_corner_areas(raw, width, rect, 1)?;
            Some(GradientMaterialPaint {
                gradient_kind: "radial",
                defs: radial_gradient_defs("gradient_000", center, edge),
                fill_url: "url(#gradient_000)",
                sampled_stops: vec![center, edge],
            })
        }
        _ => None,
    }
}

fn linear_gradient_defs(
    id: &str,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    start: [u8; 3],
    end: [u8; 3],
) -> String {
    format!(
        r#"<linearGradient id="{id}" x1="{}" y1="{}" x2="{}" y2="{}" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="{}"/><stop offset="100%" stop-color="{}"/></linearGradient>"#,
        format_number(x1),
        format_number(y1),
        format_number(x2),
        format_number(y2),
        rgb_to_css(start),
        rgb_to_css(end),
    )
}

fn radial_gradient_defs(id: &str, center: [u8; 3], edge: [u8; 3]) -> String {
    format!(
        r#"<radialGradient id="{id}" cx="50%" cy="50%" r="70%"><stop offset="0%" stop-color="{}"/><stop offset="100%" stop-color="{}"/></radialGradient>"#,
        rgb_to_css(center),
        rgb_to_css(edge),
    )
}

fn radial_alpha_gradient_defs(id: &str, color: [u8; 3], opacity: f64) -> String {
    format!(
        r#"<radialGradient id="{id}" cx="50%" cy="50%" r="50%"><stop offset="0%" stop-color="{}" stop-opacity="{}"/><stop offset="100%" stop-color="{}" stop-opacity="0"/></radialGradient>"#,
        rgb_to_css(color),
        format_number(opacity),
        rgb_to_css(color),
    )
}

fn shadow_ellipse_element(fill_url: &str, ellipse: Ellipse) -> String {
    format!(
        r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" fill="{fill_url}"/>"#,
        format_number(ellipse.cx),
        format_number(ellipse.cy),
        format_number(ellipse.rx),
        format_number(ellipse.ry),
    )
}

fn mean_visible_rgb_for_column(raw: &[u8], width: u32, rect: Rect, x: u32) -> Option<[u8; 3]> {
    mean_visible_rgb_for_area(raw, width, x, rect.y, 1, rect.height)
}

fn mean_visible_rgb_for_row(raw: &[u8], width: u32, rect: Rect, y: u32) -> Option<[u8; 3]> {
    mean_visible_rgb_for_area(raw, width, rect.x, y, rect.width, 1)
}

fn mean_visible_rgb_for_center_area(
    raw: &[u8],
    width: u32,
    rect: Rect,
    size: u32,
) -> Option<[u8; 3]> {
    let area_width = size.min(rect.width).max(1);
    let area_height = size.min(rect.height).max(1);
    let x = rect.x + (rect.width - area_width) / 2;
    let y = rect.y + (rect.height - area_height) / 2;
    mean_visible_rgb_for_area(raw, width, x, y, area_width, area_height)
}

fn mean_visible_rgb_for_corner_areas(
    raw: &[u8],
    width: u32,
    rect: Rect,
    band: u32,
) -> Option<[u8; 3]> {
    let band = band.min(rect.width).min(rect.height).max(1);
    let areas = [
        (rect.x, rect.y),
        (rect.x + rect.width - band, rect.y),
        (rect.x, rect.y + rect.height - band),
        (rect.x + rect.width - band, rect.y + rect.height - band),
    ];
    let mut sums = [0_u64; 3];
    let mut count = 0_u64;
    for (x, y) in areas {
        accumulate_visible_rgb_area(
            raw,
            width,
            PixelArea {
                x,
                y,
                width: band,
                height: band,
            },
            &mut sums,
            &mut count,
        );
    }
    mean_rgb_from_sums(sums, count)
}

#[derive(Clone, Copy)]
struct PixelArea {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

fn mean_visible_rgb_for_area(
    raw: &[u8],
    width: u32,
    x: u32,
    y: u32,
    area_width: u32,
    area_height: u32,
) -> Option<[u8; 3]> {
    let mut sums = [0_u64; 3];
    let mut count = 0_u64;
    accumulate_visible_rgb_area(
        raw,
        width,
        PixelArea {
            x,
            y,
            width: area_width,
            height: area_height,
        },
        &mut sums,
        &mut count,
    );
    mean_rgb_from_sums(sums, count)
}

fn accumulate_visible_rgb_area(
    raw: &[u8],
    width: u32,
    area: PixelArea,
    sums: &mut [u64; 3],
    count: &mut u64,
) {
    for yy in area.y..(area.y + area.height) {
        for xx in area.x..(area.x + area.width) {
            let index = ((yy * width + xx) * 4) as usize;
            let Some(pixel) = raw.get(index..index + 4) else {
                continue;
            };
            if pixel[3] == 0 {
                continue;
            }
            sums[0] += u64::from(pixel[0]);
            sums[1] += u64::from(pixel[1]);
            sums[2] += u64::from(pixel[2]);
            *count += 1;
        }
    }
}

fn mean_rgb_from_sums(sums: [u64; 3], count: u64) -> Option<[u8; 3]> {
    (count != 0).then(|| {
        [
            ((sums[0] as f64 / count as f64).round()) as u8,
            ((sums[1] as f64 / count as f64).round()) as u8,
            ((sums[2] as f64 / count as f64).round()) as u8,
        ]
    })
}

fn rgb_to_css(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

fn infer_shadow_material_fit(raw: &[u8], width: u32, height: u32) -> Option<ShadowMaterialFit> {
    let mut min_x = width;
    let mut min_y = height;
    let mut max_x = 0_u32;
    let mut max_y = 0_u32;
    let mut count = 0_u64;
    let mut sums = [0_u64; 3];
    let mut max_alpha = 0_u8;
    let mut max_alpha_center_x_sum = 0.0;
    let mut max_alpha_center_y_sum = 0.0;
    let mut max_alpha_count = 0_u64;

    for y in 0..height {
        for x in 0..width {
            let index = ((y * width + x) * 4) as usize;
            let Some(pixel) = raw.get(index..index + 4) else {
                continue;
            };
            if !is_dark_partial_alpha_pixel(pixel) {
                continue;
            }
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
            sums[0] += u64::from(pixel[0]);
            sums[1] += u64::from(pixel[1]);
            sums[2] += u64::from(pixel[2]);
            count += 1;

            match pixel[3].cmp(&max_alpha) {
                std::cmp::Ordering::Greater => {
                    max_alpha = pixel[3];
                    max_alpha_center_x_sum = f64::from(x) + 0.5;
                    max_alpha_center_y_sum = f64::from(y) + 0.5;
                    max_alpha_count = 1;
                }
                std::cmp::Ordering::Equal => {
                    max_alpha_center_x_sum += f64::from(x) + 0.5;
                    max_alpha_center_y_sum += f64::from(y) + 0.5;
                    max_alpha_count += 1;
                }
                std::cmp::Ordering::Less => {}
            }
        }
    }

    if count < 1024 || max_alpha_count == 0 {
        return None;
    }
    let cx = max_alpha_center_x_sum / max_alpha_count as f64;
    let cy = max_alpha_center_y_sum / max_alpha_count as f64;
    let right = f64::from(max_x + 1);
    let bottom = f64::from(max_y + 1);
    let rx = (cx - f64::from(min_x)).max(right - cx) + 1.0;
    let ry = (cy - f64::from(min_y)).max(bottom - cy) + 1.0;
    if rx < 8.0 || ry < 8.0 {
        return None;
    }
    let color = mean_rgb_from_sums(sums, count)?;
    Some(ShadowMaterialFit {
        ellipse: Ellipse { cx, cy, rx, ry },
        color,
        max_opacity: f64::from(max_alpha) / 255.0,
        pixel_count: count,
        bbox: BoundingBox {
            x: min_x,
            y: min_y,
            width: max_x - min_x + 1,
            height: max_y - min_y + 1,
        },
    })
}

fn is_dark_partial_alpha_pixel(pixel: &[u8]) -> bool {
    pixel[3] != 0 && pixel[3] < 220 && pixel[0].max(pixel[1]).max(pixel[2]) <= 64
}

fn high_alpha_foreground_mask_and_fill(raw: &[u8]) -> Option<(Vec<u8>, [u8; 4])> {
    let mut mask = Vec::with_capacity(raw.len() / 4);
    let mut sums = [0_u64; 3];
    let mut count = 0_u64;
    for pixel in raw.chunks_exact(4) {
        if pixel[3] >= 220 {
            mask.push(255);
            sums[0] += u64::from(pixel[0]);
            sums[1] += u64::from(pixel[1]);
            sums[2] += u64::from(pixel[2]);
            count += 1;
        } else {
            mask.push(0);
        }
    }
    let rgb = mean_rgb_from_sums(sums, count)?;
    Some((mask, [rgb[0], rgb[1], rgb[2], 255]))
}

fn dominant_opaque_foreground_mask(
    raw: &[u8],
    width: u32,
    bbox: BoundingBox,
    material_pixels: u64,
) -> Option<(Vec<u8>, [u8; 4], u64)> {
    let mut counts: BTreeMap<[u8; 4], u64> = BTreeMap::new();
    let image_pixels = raw.len() / 4;
    for y in bbox.y..bbox.y + bbox.height {
        for x in bbox.x..bbox.x + bbox.width {
            let pixel_index = (y as usize * width as usize) + x as usize;
            let byte_index = pixel_index * 4;
            if pixel_index >= image_pixels {
                continue;
            }
            let pixel = &raw[byte_index..byte_index + 4];
            if pixel[3] != 255 {
                continue;
            }
            *counts
                .entry([pixel[0], pixel[1], pixel[2], pixel[3]])
                .or_default() += 1;
        }
    }
    let (foreground, foreground_pixels) =
        counts
            .into_iter()
            .max_by(|(left_color, left_count), (right_color, right_count)| {
                left_count
                    .cmp(right_count)
                    .then_with(|| right_color.cmp(left_color))
            })?;
    if foreground_pixels < 1024 || material_pixels == 0 {
        return None;
    }
    let mut mask = vec![0; image_pixels];
    for y in bbox.y..bbox.y + bbox.height {
        for x in bbox.x..bbox.x + bbox.width {
            let pixel_index = (y as usize * width as usize) + x as usize;
            let byte_index = pixel_index * 4;
            if pixel_index >= image_pixels {
                continue;
            }
            let pixel = &raw[byte_index..byte_index + 4];
            if pixel[3] == 255 && rgb_close_to(pixel, foreground, 80) {
                mask[pixel_index] = 255;
            }
        }
    }
    Some((mask, foreground, foreground_pixels))
}

fn rect_matches_bbox(rect: Rect, bbox: BoundingBox) -> bool {
    rect.x == bbox.x && rect.y == bbox.y && rect.width == bbox.width && rect.height == bbox.height
}

fn bbox_inside_rect(bbox: BoundingBox, rect: Rect) -> bool {
    bbox.x >= rect.x
        && bbox.y >= rect.y
        && bbox.x + bbox.width <= rect.x + rect.width
        && bbox.y + bbox.height <= rect.y + rect.height
}

fn detected_material_shape_element(
    fill: [u8; 4],
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<MaterialShapeElement> {
    if let Some(ellipse) = detect_solid_axis_aligned_ellipse(mask, width, height) {
        let (kind, metadata) = if circle_axis_mismatch(ellipse) <= 0.001 {
            (
                "circle",
                [
                    ("center_x".to_owned(), serde_json::json!(ellipse.cx)),
                    ("center_y".to_owned(), serde_json::json!(ellipse.cy)),
                    ("radius".to_owned(), serde_json::json!(ellipse.rx)),
                ]
                .into_iter()
                .collect(),
            )
        } else {
            (
                "ellipse",
                [
                    ("center_x".to_owned(), serde_json::json!(ellipse.cx)),
                    ("center_y".to_owned(), serde_json::json!(ellipse.cy)),
                    ("radius_x".to_owned(), serde_json::json!(ellipse.rx)),
                    ("radius_y".to_owned(), serde_json::json!(ellipse.ry)),
                ]
                .into_iter()
                .collect(),
            )
        };
        return Some(MaterialShapeElement {
            element: ellipse_element(fill, ellipse),
            node_count: 4,
            kind,
            bbox: bounding_box_from_ellipse(ellipse),
            metadata,
        });
    }
    if let Some(rounded_rect) = detect_solid_axis_aligned_rounded_rect(mask, width, height) {
        return Some(MaterialShapeElement {
            element: material_rounded_rect_element(fill, rounded_rect),
            node_count: 8,
            kind: "rounded_rectangle",
            bbox: bounding_box_from_rect(rounded_rect.rect),
            metadata: [
                ("rx".to_owned(), serde_json::json!(rounded_rect.rx)),
                ("ry".to_owned(), serde_json::json!(rounded_rect.ry)),
            ]
            .into_iter()
            .collect(),
        });
    }
    detect_solid_axis_aligned_rectangle(mask, width, height).map(|rect| MaterialShapeElement {
        element: material_rect_element(fill, rect),
        node_count: 4,
        kind: "rectangle",
        bbox: bounding_box_from_rect(rect),
        metadata: Metadata::new(),
    })
}

fn detected_material_shape_elements(
    fill: [u8; 4],
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<Vec<MaterialShapeElement>> {
    if let Some(rects) = detect_axis_aligned_rectangle_components(mask, width, height) {
        return Some(
            rects
                .into_iter()
                .map(|rect| MaterialShapeElement {
                    element: material_rect_element(fill, rect),
                    node_count: 4,
                    kind: "rectangle",
                    bbox: bounding_box_from_rect(rect),
                    metadata: Metadata::new(),
                })
                .collect(),
        );
    }
    if let Some(circles) = detect_axis_aligned_circle_components(mask, width, height) {
        return Some(
            circles
                .into_iter()
                .map(|circle| MaterialShapeElement {
                    element: ellipse_element(fill, circle),
                    node_count: 4,
                    kind: "circle",
                    bbox: bounding_box_from_ellipse(circle),
                    metadata: [
                        ("center_x".to_owned(), serde_json::json!(circle.cx)),
                        ("center_y".to_owned(), serde_json::json!(circle.cy)),
                        ("radius".to_owned(), serde_json::json!(circle.rx)),
                    ]
                    .into_iter()
                    .collect(),
                })
                .collect(),
        );
    }
    if let Some(ellipses) = detect_axis_aligned_ellipse_components(mask, width, height) {
        return Some(
            ellipses
                .into_iter()
                .map(|ellipse| MaterialShapeElement {
                    element: ellipse_element(fill, ellipse),
                    node_count: 4,
                    kind: "ellipse",
                    bbox: bounding_box_from_ellipse(ellipse),
                    metadata: [
                        ("center_x".to_owned(), serde_json::json!(ellipse.cx)),
                        ("center_y".to_owned(), serde_json::json!(ellipse.cy)),
                        ("radius_x".to_owned(), serde_json::json!(ellipse.rx)),
                        ("radius_y".to_owned(), serde_json::json!(ellipse.ry)),
                    ]
                    .into_iter()
                    .collect(),
                })
                .collect(),
        );
    }
    detected_material_shape_element(fill, mask, width, height).map(|shape| vec![shape])
}

fn count_visible_pixels(raw: &[u8]) -> u64 {
    raw.chunks_exact(4).filter(|pixel| pixel[3] != 0).count() as u64
}

fn ratio_u64(part: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        part as f64 / total as f64
    }
}

fn average_visible_rgba(raw: &[u8]) -> Option<[u8; 4]> {
    let mut sums = [0_u64; 4];
    let mut count = 0_u64;
    for pixel in raw.chunks_exact(4).filter(|pixel| pixel[3] != 0) {
        for channel in 0..4 {
            sums[channel] += u64::from(pixel[channel]);
        }
        count += 1;
    }
    (count != 0).then(|| {
        [
            (sums[0] / count) as u8,
            (sums[1] / count) as u8,
            (sums[2] / count) as u8,
            (sums[3] / count) as u8,
        ]
    })
}

fn material_rect_element(fill: [u8; 4], rect: Rect) -> String {
    format!(
        r#"<rect x="{}" y="{}" width="{}" height="{}" {}/>"#,
        rect.x,
        rect.y,
        rect.width,
        rect.height,
        svg_fill_attributes(fill),
    )
}

fn material_rounded_rect_element(fill: [u8; 4], rounded_rect: RoundedRect) -> String {
    format!(
        r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" ry="{}" {}/>"#,
        rounded_rect.rect.x,
        rounded_rect.rect.y,
        rounded_rect.rect.width,
        rounded_rect.rect.height,
        format_number(rounded_rect.rx),
        format_number(rounded_rect.ry),
        svg_fill_attributes(fill),
    )
}

fn svg_fill_attributes(fill: [u8; 4]) -> String {
    let color = format!("#{:02x}{:02x}{:02x}", fill[0], fill[1], fill[2]);
    if fill[3] == 255 {
        format!(r#"fill="{color}""#)
    } else {
        format!(
            r#"fill="{color}" fill-opacity="{}""#,
            format_number(f64::from(fill[3]) / 255.0)
        )
    }
}

fn rect_from_bbox(bbox: BoundingBox) -> Rect {
    Rect {
        x: bbox.x,
        y: bbox.y,
        width: bbox.width,
        height: bbox.height,
    }
}

fn rect_bbox(rect: Rect) -> serde_json::Value {
    serde_json::json!({
        "x": rect.x,
        "y": rect.y,
        "width": rect.width,
        "height": rect.height,
    })
}

fn bounding_box_from_rect(rect: Rect) -> BoundingBox {
    BoundingBox {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
    }
}

fn bounding_box_from_ellipse(ellipse: Ellipse) -> BoundingBox {
    BoundingBox {
        x: (ellipse.cx - ellipse.rx).round().max(0.0) as u32,
        y: (ellipse.cy - ellipse.ry).round().max(0.0) as u32,
        width: (ellipse.rx * 2.0).round() as u32,
        height: (ellipse.ry * 2.0).round() as u32,
    }
}

fn alpha_mask_and_dominant_fill(raw: &[u8]) -> (Vec<u8>, [u8; 4]) {
    let mask: Vec<u8> = raw
        .chunks_exact(4)
        .map(|pixel| if pixel[3] == 0 { 0 } else { 255 })
        .collect();
    let fill = dominant_visible_color(raw).unwrap_or([0, 0, 0, 255]);
    (mask, fill)
}

fn load_rgba_input(input_path: impl AsRef<Path>) -> Result<(u32, u32, Vec<u8>), VectorizeError> {
    let image = image::open(input_path.as_ref())
        .map_err(|err| VectorizeError::Image(err.to_string()))?
        .to_rgba8();
    let (width, height) = image.dimensions();
    Ok((width, height, image.into_raw()))
}

fn normalize_vectorize_input(mut raw: Vec<u8>, options: VectorizeOptions) -> Vec<u8> {
    if let Some(background) = options.background {
        apply_background_as_transparent(&mut raw, background, options.color_tolerance);
        recover_background_composited_alpha(&mut raw, background, options.color_tolerance);
    }
    raw
}

fn apply_background_as_transparent(raw: &mut [u8], background: [u8; 3], tolerance: u8) {
    for pixel in raw.chunks_exact_mut(4) {
        if pixel[3] != 0 && rgb_matches_background(pixel, background, tolerance) {
            pixel[3] = 0;
        }
    }
}

fn rgb_matches_background(pixel: &[u8], background: [u8; 3], tolerance: u8) -> bool {
    pixel[0].abs_diff(background[0]) <= tolerance
        && pixel[1].abs_diff(background[1]) <= tolerance
        && pixel[2].abs_diff(background[2]) <= tolerance
}

fn recover_background_composited_alpha(raw: &mut [u8], background: [u8; 3], tolerance: u8) {
    let Some(foreground) = dominant_visible_color(raw) else {
        return;
    };
    for pixel in raw.chunks_exact_mut(4) {
        if pixel[3] == 0 {
            continue;
        }
        if rgb_close_to(pixel, foreground, tolerance) {
            pixel[0] = foreground[0];
            pixel[1] = foreground[1];
            pixel[2] = foreground[2];
            pixel[3] = 255;
            continue;
        }
        let Some(alpha) = estimate_background_composite_alpha(pixel, foreground, background) else {
            continue;
        };
        pixel[0] = foreground[0];
        pixel[1] = foreground[1];
        pixel[2] = foreground[2];
        pixel[3] = alpha;
    }
}

fn rgb_close_to(pixel: &[u8], rgba: [u8; 4], tolerance: u8) -> bool {
    pixel[0].abs_diff(rgba[0]) <= tolerance
        && pixel[1].abs_diff(rgba[1]) <= tolerance
        && pixel[2].abs_diff(rgba[2]) <= tolerance
}

fn estimate_background_composite_alpha(
    pixel: &[u8],
    foreground: [u8; 4],
    background: [u8; 3],
) -> Option<u8> {
    let mut alphas = vec![];
    for channel in 0..3 {
        let foreground_delta = f64::from(foreground[channel]) - f64::from(background[channel]);
        if foreground_delta.abs() < 16.0 {
            if pixel[channel].abs_diff(background[channel]) > 16
                && pixel[channel].abs_diff(foreground[channel]) > 16
            {
                return None;
            }
            continue;
        }
        let composite_delta = f64::from(pixel[channel]) - f64::from(background[channel]);
        let alpha = composite_delta / foreground_delta;
        if !(-0.02..=1.02).contains(&alpha) {
            return None;
        }
        alphas.push(alpha.clamp(0.0, 1.0));
    }
    if alphas.is_empty() {
        return None;
    }

    let mean = alphas.iter().sum::<f64>() / alphas.len() as f64;
    if alphas.iter().any(|alpha| (alpha - mean).abs() > 0.08) {
        return None;
    }
    let alpha = (mean * 255.0).round().clamp(1.0, 255.0) as u8;
    Some(alpha)
}

fn color_segment_baseline_from_rgba(
    raw: &[u8],
    width: u32,
    height: u32,
    color_tolerance: u8,
) -> BaselineVectorization {
    let seeds = dominant_opaque_color_seeds(raw);
    if seeds.is_empty() {
        return BaselineVectorization {
            svg: format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}"></svg>
"#
            ),
            path_count: 0,
            node_count: 0,
            scene_graph: scene_graph("empty", vec![]),
        };
    }

    let mut elements = vec![];
    let mut path_count = 0_u32;
    let mut node_count = 0_u32;
    for seed in seeds {
        let mask = color_family_mask(raw, seed, color_tolerance);
        let paths = trace_mask_to_svg_paths(&mask, width, height);
        if paths.is_empty() {
            continue;
        }
        let path_data = paths
            .iter()
            .map(|path| path.data.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        elements.push(format!(
            r#"<path d="{path_data}" fill="{}" fill-rule="evenodd"/>"#,
            rgba_to_css(seed)
        ));
        path_count += 1;
        node_count += paths.iter().map(|path| path.node_count).sum::<u32>();
    }

    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">"#
    );
    svg.push_str(&elements.join(""));
    svg.push_str("</svg>\n");
    BaselineVectorization {
        svg,
        path_count,
        node_count,
        scene_graph: scene_graph(
            "faithful_color_segments",
            (0..path_count)
                .map(|index| scene_node(&format!("node_{index:03}"), "path"))
                .collect(),
        ),
    }
}

fn color_segment_editable_from_rgba(
    raw: &[u8],
    width: u32,
    height: u32,
    color_tolerance: u8,
    contour_simplification_tolerance: Option<f64>,
) -> BaselineVectorization {
    if let Some(overlay) =
        detect_rectangle_behind_rectangle_overlay(raw, width, height, color_tolerance)
    {
        return rectangle_behind_rectangle_overlay_vectorization(width, height, overlay);
    }
    if let Some(overlay) =
        detect_rectangle_behind_ellipse_overlay(raw, width, height, color_tolerance)
    {
        return rectangle_behind_ellipse_overlay_vectorization(width, height, overlay);
    }
    if let Some(overlay) =
        detect_circle_behind_axis_aligned_ellipse_occlusion(raw, width, height, color_tolerance)
    {
        return ellipse_behind_ellipse_overlay_vectorization(width, height, overlay);
    }
    if let Some(overlay) =
        detect_ellipse_behind_ellipse_overlay(raw, width, height, color_tolerance)
    {
        return ellipse_behind_ellipse_overlay_vectorization(width, height, overlay);
    }
    if let Some(overlay) =
        detect_ellipse_behind_rectangle_overlay(raw, width, height, color_tolerance)
    {
        return ellipse_behind_rectangle_overlay_vectorization(width, height, overlay);
    }
    if let Some(overlay) =
        detect_ellipse_behind_polygon_overlay(raw, width, height, color_tolerance)
    {
        return ellipse_behind_polygon_overlay_vectorization(width, height, overlay);
    }
    if let Some(overlay) =
        detect_rectangle_behind_polygon_overlay(raw, width, height, color_tolerance)
    {
        return rectangle_behind_polygon_overlay_vectorization(width, height, overlay);
    }
    if let Some(occlusion) =
        detect_ellipse_behind_rectangle_occlusion(raw, width, height, color_tolerance)
    {
        return ellipse_behind_rectangle_occlusion_vectorization(width, height, occlusion);
    }
    if let Some(occlusion) =
        best_ellipse_behind_rectangle_occlusion(raw, width, height, color_tolerance)
    {
        if occlusion.confidence >= 0.8 {
            return visible_remainder_occlusion_fallback_from_rgba(
                raw,
                width,
                height,
                color_tolerance,
                occlusion.confidence,
            );
        }
    }

    color_segment_editable_visible_regions_from_rgba(
        raw,
        width,
        height,
        color_tolerance,
        contour_simplification_tolerance,
    )
}

fn color_segment_editable_visible_regions_from_rgba(
    raw: &[u8],
    width: u32,
    height: u32,
    color_tolerance: u8,
    contour_simplification_tolerance: Option<f64>,
) -> BaselineVectorization {
    let seeds = dominant_opaque_color_seeds(raw);
    if seeds.is_empty() {
        return color_segment_baseline_from_rgba(raw, width, height, color_tolerance);
    }

    let mut elements = vec![];
    let mut nodes = vec![];
    let mut groups = vec![];
    let mut path_count = 0_u32;
    let mut node_count = 0_u32;
    let mut node_index = 0_u32;
    for seed in seeds {
        let mask = color_family_mask(raw, seed, color_tolerance);
        if let Some(components) = detect_lettering_component_primitives(&mask, width, height) {
            let group_id = format!("group_{:03}", groups.len());
            let mut child_ids = vec![];
            for component in &components {
                elements.push(component_primitive_element(seed, component));
                let node_id = format!("node_{node_index:03}");
                child_ids.push(node_id.clone());
                nodes.push(component_primitive_scene_node(
                    &node_id,
                    component,
                    Some(&group_id),
                ));
                node_index += 1;
                path_count += 1;
                node_count += component_primitive_node_count(component);
            }
            groups.push(lettering_component_group(&group_id, child_ids, &components));
            continue;
        }
        if let Some(rows) = detect_lettering_component_primitive_rows(&mask, width, height) {
            for components in rows {
                let group_id = format!("group_{:03}", groups.len());
                let mut child_ids = vec![];
                for component in &components {
                    elements.push(component_primitive_element(seed, component));
                    let node_id = format!("node_{node_index:03}");
                    child_ids.push(node_id.clone());
                    nodes.push(component_primitive_scene_node(
                        &node_id,
                        component,
                        Some(&group_id),
                    ));
                    node_index += 1;
                    path_count += 1;
                    node_count += component_primitive_node_count(component);
                }
                groups.push(lettering_component_group(&group_id, child_ids, &components));
            }
            continue;
        }
        if let Some(rects) = detect_axis_aligned_rectangle_components(&mask, width, height) {
            let group_id = format!("group_{:03}", groups.len());
            let mut child_ids = vec![];
            for rect in &rects {
                elements.push(rect_element(seed, *rect));
                let node_id = format!("node_{node_index:03}");
                child_ids.push(node_id.clone());
                nodes.push(scene_node_in_group(&node_id, "rectangle", &group_id));
                node_index += 1;
                path_count += 1;
                node_count += 4;
            }
            groups.push(rectangle_component_group(&group_id, child_ids, &rects));
            continue;
        }
        if let Some(circles) = detect_axis_aligned_circle_components(&mask, width, height) {
            let group_id = format!("group_{:03}", groups.len());
            let mut child_ids = vec![];
            for circle in &circles {
                elements.push(ellipse_element(seed, *circle));
                let node_id = format!("node_{node_index:03}");
                child_ids.push(node_id.clone());
                nodes.push(ellipse_scene_node(&node_id, *circle, Some(&group_id)));
                node_index += 1;
                path_count += 1;
                node_count += 4;
            }
            groups.push(circle_component_group(&group_id, child_ids, &circles));
            continue;
        }
        if let Some(ellipses) = detect_axis_aligned_ellipse_components(&mask, width, height) {
            let group_id = format!("group_{:03}", groups.len());
            let mut child_ids = vec![];
            for ellipse in &ellipses {
                elements.push(ellipse_element(seed, *ellipse));
                let node_id = format!("node_{node_index:03}");
                child_ids.push(node_id.clone());
                nodes.push(ellipse_scene_node(&node_id, *ellipse, Some(&group_id)));
                node_index += 1;
                path_count += 1;
                node_count += 4;
            }
            groups.push(ellipse_component_group(&group_id, child_ids, &ellipses));
            continue;
        }
        if let Some(polygons) = detect_polygon_components(&mask, width, height) {
            let group_id = format!("group_{:03}", groups.len());
            let mut child_ids = vec![];
            for polygon in &polygons {
                elements.push(polygon_element(seed, polygon));
                let node_id = format!("node_{node_index:03}");
                child_ids.push(node_id.clone());
                let mut node = scene_node_in_group(&node_id, "polygon", &group_id);
                node.metadata
                    .insert("point_count".to_owned(), serde_json::json!(polygon.len()));
                nodes.push(node);
                node_index += 1;
                path_count += 1;
                node_count += polygon.len() as u32;
            }
            groups.push(polygon_component_group(&group_id, child_ids, &polygons));
            continue;
        }
        if let Some(rect) = detect_solid_axis_aligned_rectangle(&mask, width, height) {
            elements.push(rect_element(seed, rect));
            nodes.push(scene_node(&format!("node_{node_index:03}"), "rectangle"));
            node_index += 1;
            path_count += 1;
            node_count += 4;
            continue;
        }
        if let Some(ellipse) = detect_solid_axis_aligned_ellipse(&mask, width, height) {
            let group_id = format!("group_{:03}", groups.len());
            let node_id = format!("node_{node_index:03}");
            elements.push(ellipse_element(seed, ellipse));
            nodes.push(ellipse_scene_node(&node_id, ellipse, Some(&group_id)));
            groups.push(scene_group_with_metadata(
                &group_id,
                vec![node_id],
                [
                    ("relationship", serde_json::json!("icon_group")),
                    ("grouping_confidence", serde_json::json!(0.7)),
                ],
            ));
            node_index += 1;
            path_count += 1;
            node_count += 4;
            continue;
        }

        let paths = trace_mask_to_svg_paths_with_simplification(
            &mask,
            width,
            height,
            contour_simplification_tolerance,
        );
        if paths.is_empty() {
            continue;
        }
        let path_data = paths
            .iter()
            .map(|path| path.data.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        elements.push(format!(
            r#"<path d="{path_data}" fill="{}" fill-rule="evenodd"/>"#,
            rgba_to_css(seed)
        ));
        for path in &paths {
            let node_id = format!("node_{node_index:03}");
            let mut node = scene_node(&node_id, "path");
            annotate_path_segment_path_metadata(&mut node, path, &mask, width, height);
            nodes.push(node);
            node_index += 1;
        }
        path_count += 1;
        node_count += paths.iter().map(|path| path.node_count).sum::<u32>();
    }

    if contour_simplification_tolerance.is_some() {
        annotate_logo_path_segment_groups(&mut nodes, &mut groups, width, height);
        annotate_logo_semantic_candidate_groups(&nodes, &mut groups);
    }

    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">"#
    );
    svg.push_str(&elements.join(""));
    svg.push_str("</svg>\n");
    BaselineVectorization {
        svg,
        path_count,
        node_count,
        scene_graph: scene_graph_with_groups("editable_color_segments", nodes, groups),
    }
}

fn visible_remainder_occlusion_fallback_from_rgba(
    raw: &[u8],
    width: u32,
    height: u32,
    color_tolerance: u8,
    confidence: f64,
) -> BaselineVectorization {
    let mut fallback =
        color_segment_editable_visible_regions_from_rgba(raw, width, height, color_tolerance, None);
    fallback.scene_graph.scene_id = "visible_remainder_occlusion_fallback".to_owned();
    fallback.scene_graph.metadata.insert(
        "amodal_reconstruction".to_owned(),
        serde_json::json!("fallback_visible_remainder"),
    );
    fallback
        .scene_graph
        .metadata
        .insert("amodal_uncertainty".to_owned(), serde_json::json!(true));
    fallback.scene_graph.metadata.insert(
        "amodal_confidence".to_owned(),
        serde_json::json!(confidence),
    );
    fallback
}

fn faithful_baseline_from_rgba(
    raw: &[u8],
    width: u32,
    height: u32,
    color_tolerance: u8,
) -> BaselineVectorization {
    let color_seeds = dominant_opaque_color_seeds(raw);
    if let Some(vectorization) =
        degraded_alpha_primitive_from_rgba(raw, width, height, &color_seeds)
    {
        return vectorization;
    }
    if color_seeds.len() <= 1 {
        let (mask, fill) = alpha_mask_and_dominant_fill(raw);
        contour_baseline_from_mask(&mask, width, height, fill)
    } else {
        color_segment_baseline_from_rgba(raw, width, height, color_tolerance)
    }
}

fn contour_baseline_from_mask(
    mask: &[u8],
    width: u32,
    height: u32,
    fill: [u8; 4],
) -> BaselineVectorization {
    let paths = trace_mask_to_svg_paths(mask, width, height);
    let path_count = u32::from(!paths.is_empty());
    let node_count = paths.iter().map(|path| path.node_count).sum();
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">"#
    );
    if !paths.is_empty() {
        let path_data = paths
            .iter()
            .map(|path| path.data.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        svg.push_str(&format!(
            r#"<path d="{}" fill="{}" fill-rule="evenodd"/>"#,
            path_data,
            rgba_to_css(fill)
        ));
    }
    svg.push_str("</svg>\n");
    let mut nodes = Vec::new();
    if !paths.is_empty() {
        let mut node = scene_node("node_000", "path");
        node.metadata
            .insert("editability_fallback".to_owned(), serde_json::json!(true));
        node.metadata.insert(
            "fallback_kind".to_owned(),
            serde_json::json!("filled_contour"),
        );
        node.metadata.insert(
            "fallback_reason".to_owned(),
            serde_json::json!("unsupported_geometry"),
        );
        nodes.push(node);
    }
    let mut scene_graph = scene_graph("faithful_contour", nodes);
    if !paths.is_empty() {
        scene_graph
            .metadata
            .insert("editability_fallback".to_owned(), serde_json::json!(true));
        scene_graph.metadata.insert(
            "fallback_kind".to_owned(),
            serde_json::json!("filled_contour"),
        );
        scene_graph.metadata.insert(
            "fallback_reason".to_owned(),
            serde_json::json!("unsupported_geometry"),
        );
    }

    BaselineVectorization {
        svg,
        path_count,
        node_count,
        scene_graph,
    }
}

fn same_color_overlap_ambiguity_fallback_from_mask(
    mask: &[u8],
    width: u32,
    height: u32,
    fill: [u8; 4],
) -> Option<BaselineVectorization> {
    let (rect, visible) = visible_bounding_rect(mask, width, height)?;
    if rect.width < 48 || rect.height < 48 {
        return None;
    }
    let bbox_area = u64::from(rect.width) * u64::from(rect.height);
    if bbox_area == 0 {
        return None;
    }
    let fill_ratio = visible as f64 / bbox_area as f64;
    if !(0.30..=0.90).contains(&fill_ratio) {
        return None;
    }

    let loops = trace_mask_to_point_loops(mask, width, height);
    let [outline] = loops.as_slice() else {
        return None;
    };
    let split_candidate = same_color_two_rectangle_split_candidate(mask, width, height)
        .or_else(|| same_color_three_rectangle_split_candidate(mask, width, height))
        .or_else(|| same_color_two_ellipse_split_candidate(mask, width, height))
        .or_else(|| same_color_two_orthogonal_polygon_split_candidate(mask, width, height));
    let simplified_union = split_candidate
        .is_none()
        .then(|| same_color_visible_union_outline(mask, width, height, outline))
        .flatten();
    if simplified_union.is_none() && simplify_polygon(outline.clone(), 1.0).len() < 8 {
        return None;
    }

    let paths = trace_mask_to_svg_paths(mask, width, height);
    let (path_data, node_count) = if let Some(points) = simplified_union {
        (point_loop_path_data(&points), points.len() as u32)
    } else {
        if paths.is_empty() {
            return None;
        }
        (
            paths
                .iter()
                .map(|path| path.data.as_str())
                .collect::<Vec<_>>()
                .join(" "),
            paths.iter().map(|path| path.node_count).sum(),
        )
    };
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}"><path d="{path_data}" fill="{}" fill-rule="evenodd"/></svg>
"#,
        rgba_to_css(fill)
    );
    let split_candidates = split_candidate
        .as_ref()
        .map(|candidate| serde_json::json!([same_color_split_candidate_metadata(candidate)]))
        .unwrap_or_else(|| serde_json::json!([]));
    let verified_split_candidate_count = split_candidates.as_array().map_or(0, Vec::len);
    let node = scene_node_with_metadata(
        "node_000",
        "path",
        [
            ("ambiguity", serde_json::json!(true)),
            ("ambiguity_kind", serde_json::json!("same_color_overlap")),
            ("construction", serde_json::json!("visible_union_fallback")),
            ("editability_fallback", serde_json::json!(true)),
            ("fallback_kind", serde_json::json!("filled_contour")),
            ("fallback_reason", serde_json::json!("unsupported_geometry")),
            (
                "rejected_alternative",
                serde_json::json!("split_same_color_amodal_rectangles"),
            ),
            ("x", serde_json::json!(rect.x)),
            ("y", serde_json::json!(rect.y)),
            ("width", serde_json::json!(rect.width)),
            ("height", serde_json::json!(rect.height)),
            ("fill_ratio", serde_json::json!(fill_ratio)),
            (
                "verified_split_candidate_count",
                serde_json::json!(verified_split_candidate_count),
            ),
            ("report_only_candidates", split_candidates.clone()),
        ],
    );
    let mut scene_graph = scene_graph("same_color_overlap_ambiguity_fallback", vec![node]);
    scene_graph
        .metadata
        .insert("same_color_ambiguity".to_owned(), serde_json::json!(true));
    scene_graph
        .metadata
        .insert("editability_fallback".to_owned(), serde_json::json!(true));
    scene_graph.metadata.insert(
        "fallback_kind".to_owned(),
        serde_json::json!("filled_contour"),
    );
    scene_graph.metadata.insert(
        "fallback_reason".to_owned(),
        serde_json::json!("unsupported_geometry"),
    );
    scene_graph.metadata.insert(
        "ambiguity_strategy".to_owned(),
        serde_json::json!("fallback_visible_union"),
    );
    scene_graph
        .metadata
        .insert("amodal_uncertainty".to_owned(), serde_json::json!(true));
    scene_graph.metadata.insert(
        "selected_construction".to_owned(),
        serde_json::json!("visible_union"),
    );
    scene_graph.metadata.insert(
        "rejected_alternative".to_owned(),
        serde_json::json!("split_same_color_amodal_rectangles"),
    );
    scene_graph.metadata.insert(
        "same_color_split_candidate_policy".to_owned(),
        serde_json::json!("report_only_visible_union_export"),
    );
    scene_graph.metadata.insert(
        "same_color_verified_split_candidate_count".to_owned(),
        serde_json::json!(verified_split_candidate_count),
    );
    scene_graph
        .metadata
        .insert("same_color_split_candidates".to_owned(), split_candidates);

    Some(BaselineVectorization {
        svg,
        path_count: 1,
        node_count,
        scene_graph,
    })
}

fn same_color_visible_union_outline(
    mask: &[u8],
    width: u32,
    height: u32,
    outline: &[Point],
) -> Option<Vec<Point>> {
    for tolerance in [
        1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0, 16.0, 20.0, 24.0,
    ] {
        let simplified = simplify_polygon(outline.to_vec(), tolerance);
        if (8..=64).contains(&simplified.len())
            && polygon_matches_mask(mask, width, height, &simplified, 0.25, 0.006)
        {
            return Some(simplified);
        }
    }
    None
}

fn point_loop_path_data(points: &[Point]) -> String {
    let Some(first) = points.first() else {
        return String::new();
    };
    let mut path_data = format!("M {} {}", first.x, first.y);
    for point in points.iter().skip(1) {
        path_data.push_str(&format!(" L {} {}", point.x, point.y));
    }
    path_data.push_str(" Z");
    path_data
}

fn same_color_split_candidate_metadata(candidate: &SameColorSplitCandidate) -> serde_json::Value {
    let all_rects = candidate
        .primitives
        .iter()
        .all(|primitive| matches!(primitive, SameColorSplitPrimitive::Rect(_)));
    let all_polygons = candidate
        .primitives
        .iter()
        .all(|primitive| matches!(primitive, SameColorSplitPrimitive::Polygon(_)));
    let candidate_kind = if all_rects && candidate.primitives.len() == 3 {
        "same_color_three_rectangle_split"
    } else if all_rects {
        "same_color_two_rectangle_split"
    } else if all_polygons {
        "same_color_two_orthogonal_polygon_split"
    } else {
        "same_color_two_ellipse_split"
    };
    let primitive_fit = if all_rects && candidate.primitives.len() == 3 {
        "three_axis_aligned_rectangles"
    } else if all_rects {
        "two_axis_aligned_rectangles"
    } else if all_polygons {
        "two_axis_aligned_orthogonal_polygons"
    } else if candidate.primitives.iter().all(|primitive| {
        matches!(
            primitive,
            SameColorSplitPrimitive::Ellipse(ellipse) if (ellipse.rx - ellipse.ry).abs() <= 0.001
        )
    }) {
        "two_axis_aligned_circles"
    } else {
        "two_axis_aligned_ellipses"
    };
    let primitives = candidate
        .primitives
        .iter()
        .map(same_color_split_primitive_metadata)
        .collect::<Vec<_>>();
    let evidence = if all_rects {
        vec![
            "exact_rectangular_union",
            "axis_alignment",
            "positive_overlap",
            "single_connected_component",
            "render_equivalent_candidate",
        ]
    } else if all_polygons {
        vec![
            "orthogonal_polygon_fit",
            "bridge_overlap_separates_two_lobes",
            "positive_overlap",
            "single_connected_component",
            "render_equivalent_candidate",
        ]
    } else {
        vec![
            "axis_aligned_ellipse_fit",
            "positive_overlap",
            "single_connected_component",
            "render_equivalent_candidate",
        ]
    };

    let mut metadata = serde_json::json!({
        "candidate_id": "same_color_split_candidate_000",
        "candidate_kind": candidate_kind,
        "status": "verified_report_only",
        "export_policy": "visible_union_until_gated",
        "selected_construction": "visible_union",
        "visible_alternative": "visible_union_fallback",
        "report_only_alternative": "same_color_split",
        "blocked_export_reason": "requires_blocking_render_topology_editability_gates",
        "required_export_gates": [
            "render_parity",
            "topology_parity",
            "editability_non_regression",
        ],
        "decision_rationale": "strong_evidence_candidate_export_deferred_until_blocking_gates",
        "primitive_fit": primitive_fit,
        "primitives": primitives,
        "overlap_area": candidate.overlap_area,
        "render_mismatch_ratio": candidate.render_mismatch_ratio,
        "confidence": candidate.confidence,
        "evidence": evidence,
    });
    if all_polygons {
        metadata["bridge_count"] = serde_json::json!(candidate.bridge_count.unwrap_or(1));
    }
    metadata
}

fn same_color_split_primitive_metadata(primitive: &SameColorSplitPrimitive) -> serde_json::Value {
    match primitive {
        SameColorSplitPrimitive::Rect(rect) => {
            serde_json::json!({
                "kind": "rectangle",
                "bbox": rect_bbox(*rect),
            })
        }
        SameColorSplitPrimitive::Ellipse(ellipse) => {
            serde_json::json!({
                "kind": if (ellipse.rx - ellipse.ry).abs() <= 0.001 { "circle" } else { "ellipse" },
                "cx": ellipse.cx,
                "cy": ellipse.cy,
                "rx": ellipse.rx,
                "ry": ellipse.ry,
            })
        }
        SameColorSplitPrimitive::Polygon(points) => {
            let points = points
                .iter()
                .map(|point| serde_json::json!({ "x": point.x, "y": point.y }))
                .collect::<Vec<_>>();
            serde_json::json!({
                "kind": "polygon",
                "point_count": points.len(),
                "points": points,
            })
        }
    }
}

fn same_color_two_rectangle_split_candidate(
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<SameColorSplitCandidate> {
    let horizontal = dominant_horizontal_rect(mask, width, height)?;
    let vertical = dominant_vertical_rect(mask, width, height)?;
    if horizontal == vertical {
        return None;
    }
    let overlap_area = rect_intersection_area(horizontal, vertical);
    if overlap_area == 0 {
        return None;
    }
    let primitives = vec![
        SameColorSplitPrimitive::Rect(horizontal),
        SameColorSplitPrimitive::Rect(vertical),
    ];
    let render_mismatch_ratio = primitive_union_mismatch_ratio(mask, width, height, &primitives)?;
    if render_mismatch_ratio > 0.0 {
        return None;
    }

    Some(SameColorSplitCandidate {
        primitives,
        overlap_area,
        render_mismatch_ratio,
        confidence: 1.0,
        bridge_count: None,
    })
}

fn same_color_three_rectangle_split_candidate(
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<SameColorSplitCandidate> {
    let horizontal = dominant_horizontal_rect(mask, width, height)?;
    let verticals = dominant_vertical_rects(mask, width, height)?;
    if verticals.len() != 2 {
        return None;
    }
    if verticals
        .iter()
        .any(|vertical| rect_intersection_area(horizontal, *vertical) == 0)
    {
        return None;
    }

    let mut primitives = vec![SameColorSplitPrimitive::Rect(horizontal)];
    primitives.extend(verticals.iter().copied().map(SameColorSplitPrimitive::Rect));
    let render_mismatch_ratio = primitive_union_mismatch_ratio(mask, width, height, &primitives)?;
    if render_mismatch_ratio > 0.0 {
        return None;
    }

    Some(SameColorSplitCandidate {
        primitives,
        overlap_area: verticals
            .iter()
            .map(|vertical| rect_intersection_area(horizontal, *vertical))
            .sum(),
        render_mismatch_ratio,
        confidence: 1.0,
        bridge_count: None,
    })
}

fn same_color_two_ellipse_split_candidate(
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<SameColorSplitCandidate> {
    let (rect, _visible) = visible_bounding_rect(mask, width, height)?;
    if rect.width < 48 || rect.height < 24 {
        return None;
    }

    let ry = f64::from(rect.height) / 2.0;
    let cy = f64::from(rect.y) + ry;
    let (left, right, render_mismatch_ratio) =
        best_two_horizontal_ellipse_fit(mask, width, height, rect, cy, ry)?;
    let overlap_area = ellipse_overlap_pixel_count(width, height, left, right);
    if overlap_area == 0 {
        return None;
    }

    let primitives = vec![
        SameColorSplitPrimitive::Ellipse(left),
        SameColorSplitPrimitive::Ellipse(right),
    ];
    Some(SameColorSplitCandidate {
        primitives,
        overlap_area,
        render_mismatch_ratio,
        confidence: 1.0 - render_mismatch_ratio,
        bridge_count: None,
    })
}

fn same_color_two_orthogonal_polygon_split_candidate(
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<SameColorSplitCandidate> {
    let (bounds, visible) = visible_bounding_rect(mask, width, height)?;
    if bounds.width < 96 || bounds.height < 80 || visible < 2048 {
        return None;
    }
    if mask_components(mask, width, height).len() != 1 {
        return None;
    }
    let union_polygon = orthogonal_polygon_from_mask(mask, width, height)?;
    if union_polygon.len() < 8 {
        return None;
    }

    let bridge_candidates =
        same_color_bridge_rect_candidates(mask, width, height, bounds, visible, &union_polygon);
    for bridge in bridge_candidates.iter().copied() {
        if let Some(candidate) = same_color_orthogonal_polygon_split_candidate_from_bridge(
            mask, width, height, visible, bridge,
        ) {
            return Some(candidate);
        }
    }

    None
}

fn same_color_orthogonal_polygon_split_candidate_from_bridge(
    mask: &[u8],
    width: u32,
    height: u32,
    visible: u64,
    bridge: Rect,
) -> Option<SameColorSplitCandidate> {
    let bridge_area = rect_area(bridge);
    if bridge_area == 0 || bridge_area > visible / 2 {
        return None;
    }

    let min_component_pixels = (visible / 8).max(256);
    let components = mask_components_excluding_rect(mask, width, height, bridge, 3);
    if components.len() != 2
        || components
            .iter()
            .any(|component| component.pixels.len() as u64 <= min_component_pixels)
    {
        return None;
    }

    let mut primitives = Vec::with_capacity(2);
    for component in components {
        let primitive_mask = mask_from_component_plus_rect(&component, bridge, width, height);
        let polygon = orthogonal_polygon_from_mask(&primitive_mask, width, height)?;
        primitives.push(SameColorSplitPrimitive::Polygon(polygon));
    }

    let render_mismatch_ratio = primitive_union_mismatch_ratio(mask, width, height, &primitives)?;
    if render_mismatch_ratio > 0.0 {
        return None;
    }
    let overlap_area = split_primitive_overlap_pixel_count(width, height, &primitives);
    if overlap_area == 0 {
        return None;
    }

    Some(SameColorSplitCandidate {
        primitives,
        overlap_area,
        render_mismatch_ratio,
        confidence: 1.0,
        bridge_count: Some(1),
    })
}

fn same_color_bridge_rect_candidates(
    mask: &[u8],
    width: u32,
    height: u32,
    bounds: Rect,
    visible: u64,
    union_polygon: &[Point],
) -> Vec<Rect> {
    const MAX_BRIDGE_CANDIDATES: usize = 96;
    const MIN_BRIDGE_THICKNESS: u32 = 8;
    const MAX_EDGE_COORDS: usize = 32;

    let (xs, ys) = polygon_edge_coordinates(union_polygon, bounds);
    if xs.len() > MAX_EDGE_COORDS || ys.len() > MAX_EDGE_COORDS {
        return Vec::new();
    }

    let max_bridge_area = (visible / 3).max(1);
    let min_bridge_area = u64::from(MIN_BRIDGE_THICKNESS * MIN_BRIDGE_THICKNESS);
    let mut candidates = Vec::new();
    for (left_index, &x1) in xs.iter().enumerate() {
        for &x2 in xs.iter().skip(left_index + 1) {
            if x1 == bounds.x || x2 == bounds.x + bounds.width {
                continue;
            }
            let rect_width = x2.saturating_sub(x1);
            if rect_width < MIN_BRIDGE_THICKNESS {
                continue;
            }
            for (top_index, &y1) in ys.iter().enumerate() {
                for &y2 in ys.iter().skip(top_index + 1) {
                    if y1 == bounds.y || y2 == bounds.y + bounds.height {
                        continue;
                    }
                    let rect_height = y2.saturating_sub(y1);
                    if rect_height < MIN_BRIDGE_THICKNESS {
                        continue;
                    }
                    let area = u64::from(rect_width) * u64::from(rect_height);
                    if area < min_bridge_area || area > max_bridge_area {
                        continue;
                    }
                    let rect = Rect {
                        x: x1,
                        y: y1,
                        width: rect_width,
                        height: rect_height,
                    };
                    if rect_is_filled(mask, width, height, rect)
                        && rect_has_bridge_contacts(mask, width, height, rect)
                    {
                        candidates.push(rect);
                    }
                }
            }
        }
    }

    candidates.sort_by_key(|rect| {
        (
            std::cmp::Reverse(u64::from(rect.width) * u64::from(rect.height)),
            rect.y,
            rect.x,
        )
    });
    candidates.truncate(MAX_BRIDGE_CANDIDATES);
    candidates
}

fn polygon_edge_coordinates(union_polygon: &[Point], bounds: Rect) -> (Vec<u32>, Vec<u32>) {
    let mut xs = BTreeSet::new();
    let mut ys = BTreeSet::new();
    xs.insert(bounds.x);
    xs.insert(bounds.x + bounds.width);
    ys.insert(bounds.y);
    ys.insert(bounds.y + bounds.height);
    for point in union_polygon {
        xs.insert(point.x);
        ys.insert(point.y);
    }

    (xs.into_iter().collect(), ys.into_iter().collect())
}

fn rect_is_filled(mask: &[u8], width: u32, height: u32, rect: Rect) -> bool {
    if rect.width == 0
        || rect.height == 0
        || rect.x + rect.width > width
        || rect.y + rect.height > height
    {
        return false;
    }
    for y in rect.y..(rect.y + rect.height) {
        for x in rect.x..(rect.x + rect.width) {
            if !is_on(mask, width, height, x, y) {
                return false;
            }
        }
    }
    true
}

fn rect_area(rect: Rect) -> u64 {
    u64::from(rect.width) * u64::from(rect.height)
}

fn rect_has_bridge_contacts(mask: &[u8], width: u32, height: u32, rect: Rect) -> bool {
    let left = rect.x > 0
        && (rect.y..(rect.y + rect.height)).any(|y| is_on(mask, width, height, rect.x - 1, y));
    let right = rect.x + rect.width < width
        && (rect.y..(rect.y + rect.height))
            .any(|y| is_on(mask, width, height, rect.x + rect.width, y));
    let top = rect.y > 0
        && (rect.x..(rect.x + rect.width)).any(|x| is_on(mask, width, height, x, rect.y - 1));
    let bottom = rect.y + rect.height < height
        && (rect.x..(rect.x + rect.width))
            .any(|x| is_on(mask, width, height, x, rect.y + rect.height));
    (left || right) && (top || bottom)
}

fn mask_components_excluding_rect(
    mask: &[u8],
    width: u32,
    height: u32,
    excluded: Rect,
    max_components: usize,
) -> Vec<MaskComponentPixels> {
    let width_usize = width as usize;
    let height_usize = height as usize;
    let mut visited = vec![false; width_usize * height_usize];
    let mut components = Vec::new();

    for y in 0..height_usize {
        for x in 0..width_usize {
            let start = y * width_usize + x;
            if visited[start]
                || rect_contains_pixel(excluded, x as u32, y as u32)
                || !is_on(mask, width, height, x as u32, y as u32)
            {
                continue;
            }

            let mut queue = std::collections::VecDeque::new();
            let mut pixels = Vec::new();
            visited[start] = true;
            queue.push_back((x, y));

            while let Some((cx, cy)) = queue.pop_front() {
                let pixel_index = cy * width_usize + cx;
                pixels.push(pixel_index);

                let neighbors = [
                    cx.checked_sub(1).map(|nx| (nx, cy)),
                    (cx + 1 < width_usize).then_some((cx + 1, cy)),
                    cy.checked_sub(1).map(|ny| (cx, ny)),
                    (cy + 1 < height_usize).then_some((cx, cy + 1)),
                ];

                for (nx, ny) in neighbors.into_iter().flatten() {
                    let index = ny * width_usize + nx;
                    if !visited[index]
                        && !rect_contains_pixel(excluded, nx as u32, ny as u32)
                        && is_on(mask, width, height, nx as u32, ny as u32)
                    {
                        visited[index] = true;
                        queue.push_back((nx, ny));
                    }
                }
            }

            components.push(MaskComponentPixels { pixels });
            if components.len() >= max_components {
                return components;
            }
        }
    }

    components
}

fn mask_from_component_plus_rect(
    component: &MaskComponentPixels,
    rect: Rect,
    width: u32,
    height: u32,
) -> Vec<u8> {
    let mut primitive_mask = vec![0; (width * height) as usize];
    for &index in &component.pixels {
        primitive_mask[index] = 255;
    }
    for y in rect.y..(rect.y + rect.height) {
        for x in rect.x..(rect.x + rect.width) {
            primitive_mask[(y * width + x) as usize] = 255;
        }
    }
    primitive_mask
}

fn orthogonal_polygon_from_mask(mask: &[u8], width: u32, height: u32) -> Option<Vec<Point>> {
    let loops = trace_mask_to_point_loops(mask, width, height);
    let [outline] = loops.as_slice() else {
        return None;
    };
    let polygon = simplify_polygon(outline.clone(), 1.0);
    if !(6..=64).contains(&polygon.len()) || !is_orthogonal_polygon(&polygon) {
        return None;
    }
    polygon_matches_mask(mask, width, height, &polygon, 0.25, 0.002).then_some(polygon)
}

fn is_orthogonal_polygon(points: &[Point]) -> bool {
    points.len() >= 4
        && points.iter().enumerate().all(|(index, point)| {
            let next = points[(index + 1) % points.len()];
            (point.x == next.x) ^ (point.y == next.y)
        })
}

fn split_primitive_overlap_pixel_count(
    width: u32,
    height: u32,
    primitives: &[SameColorSplitPrimitive],
) -> u64 {
    let mut overlap = 0_u64;
    for y in 0..height {
        for x in 0..width {
            let covering_primitives = primitives
                .iter()
                .filter(|primitive| split_primitive_contains_pixel(primitive, x, y))
                .take(2)
                .count();
            if covering_primitives > 1 {
                overlap += 1;
            }
        }
    }
    overlap
}

fn best_two_horizontal_ellipse_fit(
    mask: &[u8],
    width: u32,
    height: u32,
    rect: Rect,
    cy: f64,
    ry: f64,
) -> Option<(Ellipse, Ellipse, f64)> {
    let min_rx = (ry * 0.5).max(f64::from(rect.width) * 0.20).ceil() as u32;
    let max_rx = (f64::from(rect.width) * 0.49).floor() as u32;
    if min_rx > max_rx {
        return None;
    }

    let mut best = None::<(Ellipse, Ellipse, f64)>;
    for rx in min_rx..=max_rx {
        let rx = f64::from(rx);
        let left = Ellipse {
            cx: f64::from(rect.x) + rx,
            cy,
            rx,
            ry,
        };
        let right = Ellipse {
            cx: f64::from(rect.x + rect.width) - rx,
            cy,
            rx,
            ry,
        };
        if right.cx <= left.cx {
            continue;
        }
        let primitives = [
            SameColorSplitPrimitive::Ellipse(left),
            SameColorSplitPrimitive::Ellipse(right),
        ];
        let mismatch = primitive_union_mismatch_ratio(mask, width, height, &primitives)?;
        if mismatch <= 0.025
            && best
                .as_ref()
                .is_none_or(|(_, _, best_mismatch)| mismatch < *best_mismatch)
        {
            best = Some((left, right, mismatch));
        }
    }
    best
}

fn dominant_horizontal_rect(mask: &[u8], width: u32, height: u32) -> Option<Rect> {
    let mut best_span_width = 0;
    let mut rows = Vec::<(u32, u32, u32)>::new();
    for y in 0..height {
        let Some((min_x, max_x, visible)) = row_span(mask, width, height, y) else {
            continue;
        };
        let span_width = max_x - min_x + 1;
        if visible != u64::from(span_width) {
            continue;
        }
        if span_width > best_span_width {
            best_span_width = span_width;
            rows.clear();
        }
        if span_width == best_span_width {
            rows.push((y, min_x, max_x));
        }
    }

    band_rect_from_rows(&rows)
}

fn dominant_vertical_rect(mask: &[u8], width: u32, height: u32) -> Option<Rect> {
    let mut best_span_height = 0;
    let mut columns = Vec::<(u32, u32, u32)>::new();
    for x in 0..width {
        let Some((min_y, max_y, visible)) = column_span(mask, width, height, x) else {
            continue;
        };
        let span_height = max_y - min_y + 1;
        if visible != u64::from(span_height) {
            continue;
        }
        if span_height > best_span_height {
            best_span_height = span_height;
            columns.clear();
        }
        if span_height == best_span_height {
            columns.push((x, min_y, max_y));
        }
    }

    band_rect_from_columns(&columns)
}

fn dominant_vertical_rects(mask: &[u8], width: u32, height: u32) -> Option<Vec<Rect>> {
    let mut best_span_height = 0;
    let mut columns = Vec::<(u32, u32, u32)>::new();
    for x in 0..width {
        let Some((min_y, max_y, visible)) = column_span(mask, width, height, x) else {
            continue;
        };
        let span_height = max_y - min_y + 1;
        if visible != u64::from(span_height) {
            continue;
        }
        if span_height > best_span_height {
            best_span_height = span_height;
            columns.clear();
        }
        if span_height == best_span_height {
            columns.push((x, min_y, max_y));
        }
    }

    let rects = band_rects_from_columns(&columns)?;
    (rects.len() > 1).then_some(rects)
}

fn band_rect_from_rows(rows: &[(u32, u32, u32)]) -> Option<Rect> {
    const MIN_SPLIT_RECT_THICKNESS: u32 = 8;

    let (first_y, first_min_x, first_max_x) = *rows.first()?;
    let mut previous_y = first_y;
    for &(y, min_x, max_x) in rows.iter().skip(1) {
        if y != previous_y + 1 || min_x != first_min_x || max_x != first_max_x {
            return None;
        }
        previous_y = y;
    }
    let height = previous_y - first_y + 1;
    let width = first_max_x - first_min_x + 1;
    (width >= MIN_SPLIT_RECT_THICKNESS && height >= MIN_SPLIT_RECT_THICKNESS).then_some(Rect {
        x: first_min_x,
        y: first_y,
        width,
        height,
    })
}

fn band_rect_from_columns(columns: &[(u32, u32, u32)]) -> Option<Rect> {
    let rects = band_rects_from_columns(columns)?;
    (rects.len() == 1).then(|| rects[0])
}

fn band_rects_from_columns(columns: &[(u32, u32, u32)]) -> Option<Vec<Rect>> {
    const MIN_SPLIT_RECT_THICKNESS: u32 = 8;

    let (first_x, first_min_y, first_max_y) = *columns.first()?;
    let mut rects = Vec::new();
    let mut run_start_x = first_x;
    let mut run_end_x = first_x;
    let mut run_min_y = first_min_y;
    let mut run_max_y = first_max_y;
    let mut previous_x = first_x;
    for &(x, min_y, max_y) in columns.iter().skip(1) {
        if x == previous_x + 1 && min_y == run_min_y && max_y == run_max_y {
            run_end_x = x;
        } else {
            push_column_band_rect(
                &mut rects,
                run_start_x,
                run_end_x,
                run_min_y,
                run_max_y,
                MIN_SPLIT_RECT_THICKNESS,
            );
            run_start_x = x;
            run_end_x = x;
            run_min_y = min_y;
            run_max_y = max_y;
        }
        previous_x = x;
    }
    push_column_band_rect(
        &mut rects,
        run_start_x,
        run_end_x,
        run_min_y,
        run_max_y,
        MIN_SPLIT_RECT_THICKNESS,
    );
    (!rects.is_empty()).then_some(rects)
}

fn push_column_band_rect(
    rects: &mut Vec<Rect>,
    start_x: u32,
    end_x: u32,
    min_y: u32,
    max_y: u32,
    min_thickness: u32,
) {
    let width = end_x - start_x + 1;
    let height = max_y - min_y + 1;
    if width >= min_thickness && height >= min_thickness {
        rects.push(Rect {
            x: start_x,
            y: min_y,
            width,
            height,
        });
    }
}

fn row_span(mask: &[u8], width: u32, height: u32, y: u32) -> Option<(u32, u32, u64)> {
    debug_assert!(y < height);
    let mut min_x = width;
    let mut max_x = 0;
    let mut visible = 0_u64;
    for x in 0..width {
        if is_on(mask, width, height, x, y) {
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            visible += 1;
        }
    }
    (visible > 0).then_some((min_x, max_x, visible))
}

fn column_span(mask: &[u8], width: u32, height: u32, x: u32) -> Option<(u32, u32, u64)> {
    debug_assert!(x < width);
    let mut min_y = height;
    let mut max_y = 0;
    let mut visible = 0_u64;
    for y in 0..height {
        if is_on(mask, width, height, x, y) {
            min_y = min_y.min(y);
            max_y = max_y.max(y);
            visible += 1;
        }
    }
    (visible > 0).then_some((min_y, max_y, visible))
}

fn primitive_union_mismatch_ratio(
    mask: &[u8],
    width: u32,
    height: u32,
    primitives: &[SameColorSplitPrimitive],
) -> Option<f64> {
    let mut union = 0_u64;
    let mut mismatches = 0_u64;
    for y in 0..height {
        for x in 0..width {
            let actual = is_on(mask, width, height, x, y);
            let expected = primitives
                .iter()
                .any(|primitive| split_primitive_contains_pixel(primitive, x, y));
            if actual || expected {
                union += 1;
            }
            if actual != expected {
                mismatches += 1;
            }
        }
    }
    (union > 0).then_some(mismatches as f64 / union as f64)
}

fn split_primitive_contains_pixel(primitive: &SameColorSplitPrimitive, x: u32, y: u32) -> bool {
    match primitive {
        SameColorSplitPrimitive::Rect(rect) => rect_contains_pixel(*rect, x, y),
        SameColorSplitPrimitive::Ellipse(ellipse) => point_inside_ellipse(x, y, *ellipse, 0.0),
        SameColorSplitPrimitive::Polygon(points) => {
            point_inside_polygon(f64::from(x) + 0.5, f64::from(y) + 0.5, points)
        }
    }
}

fn ellipse_overlap_pixel_count(width: u32, height: u32, a: Ellipse, b: Ellipse) -> u64 {
    let mut overlap = 0_u64;
    for y in 0..height {
        for x in 0..width {
            if point_inside_ellipse(x, y, a, 0.06) && point_inside_ellipse(x, y, b, 0.06) {
                overlap += 1;
            }
        }
    }
    overlap
}

fn rect_contains_pixel(rect: Rect, x: u32, y: u32) -> bool {
    x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
}

fn rect_intersection_area(a: Rect, b: Rect) -> u64 {
    let x0 = a.x.max(b.x);
    let y0 = a.y.max(b.y);
    let x1 = (a.x + a.width).min(b.x + b.width);
    let y1 = (a.y + a.height).min(b.y + b.height);
    if x1 <= x0 || y1 <= y0 {
        0
    } else {
        u64::from(x1 - x0) * u64::from(y1 - y0)
    }
}

fn rect_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    fill: [u8; 4],
    rect: Rect,
) -> BaselineVectorization {
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}">{}</svg>
"#,
        rect_element(fill, rect),
    );
    BaselineVectorization {
        svg,
        path_count: 1,
        node_count: 4,
        scene_graph: scene_graph(
            "editable_rectangle",
            vec![scene_node("node_000", "rectangle")],
        ),
    }
}

fn rectangles_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    fill: [u8; 4],
    rects: &[Rect],
) -> BaselineVectorization {
    let symbol_id = "symbol_rect_000";
    let uses_instance_export = rectangle_instance_exportable(rects);
    let elements = if uses_instance_export {
        rectangle_instance_elements(fill, rects, symbol_id)
    } else {
        rects
            .iter()
            .map(|rect| rect_element(fill, *rect))
            .collect::<Vec<_>>()
            .join("")
    };
    let group_id = "group_000";
    let nodes = rects
        .iter()
        .enumerate()
        .map(|(index, _rect)| {
            scene_node_in_group(&format!("node_{index:03}"), "rectangle", group_id)
        })
        .collect::<Vec<_>>();
    let group = rectangle_component_group(
        group_id,
        nodes.iter().map(|node| node.node_id.clone()).collect(),
        rects,
    );
    let mut group = group;
    if uses_instance_export {
        annotate_instance_export(&mut group, symbol_id);
    }
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}">{elements}</svg>
"#,
    );
    BaselineVectorization {
        svg,
        path_count: rects.len() as u32,
        node_count: (rects.len() * 4) as u32,
        scene_graph: scene_graph_with_groups("editable_rectangle_components", nodes, vec![group]),
    }
}

fn rectangle_instance_exportable(rects: &[Rect]) -> bool {
    let Some(first) = rects.first() else {
        return false;
    };
    rects.len() > 1
        && rects
            .iter()
            .all(|rect| rect.width == first.width && rect.height == first.height)
        && rectangle_repetition_layout(rects).is_some()
}

fn rectangle_instance_elements(fill: [u8; 4], rects: &[Rect], symbol_id: &str) -> String {
    let Some(first) = rects.first() else {
        return String::new();
    };
    let mut elements = format!(
        r##"<defs><symbol id="{symbol_id}" viewBox="0 0 {} {}"><rect width="{}" height="{}" fill="{}"/></symbol></defs>"##,
        first.width,
        first.height,
        first.width,
        first.height,
        rgba_to_css(fill),
    );
    for rect in rects {
        elements.push_str(&format!(
            r##"<use href="#{symbol_id}" x="{}" y="{}" width="{}" height="{}"/>"##,
            rect.x, rect.y, rect.width, rect.height
        ));
    }
    elements
}

fn circle_components_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    fill: [u8; 4],
    circles: &[Ellipse],
) -> BaselineVectorization {
    let symbol_id = "symbol_circle_000";
    let uses_instance_export = circle_instance_exportable(circles);
    let elements = if uses_instance_export {
        circle_instance_elements(fill, circles, symbol_id)
    } else {
        circles
            .iter()
            .map(|circle| {
                format!(
                    r#"<circle cx="{}" cy="{}" r="{}" fill="{}"/>"#,
                    format_number(circle.cx),
                    format_number(circle.cy),
                    format_number(circle.rx),
                    rgba_to_css(fill),
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };
    let group_id = "group_000";
    let nodes = circles
        .iter()
        .enumerate()
        .map(|(index, circle)| {
            let mut node = scene_node_in_group(&format!("node_{index:03}"), "circle", group_id);
            node.metadata
                .insert("center_x".to_owned(), serde_json::json!(circle.cx));
            node.metadata
                .insert("center_y".to_owned(), serde_json::json!(circle.cy));
            node.metadata
                .insert("radius".to_owned(), serde_json::json!(circle.rx));
            node
        })
        .collect::<Vec<_>>();
    let mut group = scene_group_with_metadata(
        group_id,
        nodes.iter().map(|node| node.node_id.clone()).collect(),
        [
            ("relationship", serde_json::json!("same_color_repetition")),
            ("repeat_count", serde_json::json!(circles.len())),
        ],
    );
    annotate_circle_repetition_group(&mut group, circles);
    if uses_instance_export {
        annotate_instance_export(&mut group, symbol_id);
    }
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}">{elements}</svg>
"#,
    );
    BaselineVectorization {
        svg,
        path_count: circles.len() as u32,
        node_count: (circles.len() * 4) as u32,
        scene_graph: scene_graph_with_groups("editable_circle_components", nodes, vec![group]),
    }
}

fn circle_instance_exportable(circles: &[Ellipse]) -> bool {
    let Some(first) = circles.first() else {
        return false;
    };
    circles.len() > 1
        && circles.iter().all(|circle| {
            (circle.rx - first.rx).abs() <= 0.001 && (circle.ry - first.ry).abs() <= 0.001
        })
        && ellipse_repetition_layout(circles).is_some()
}

fn circle_instance_elements(fill: [u8; 4], circles: &[Ellipse], symbol_id: &str) -> String {
    let Some(first) = circles.first() else {
        return String::new();
    };
    let diameter = first.rx * 2.0;
    let mut elements = format!(
        r##"<defs><symbol id="{symbol_id}" viewBox="0 0 {} {}"><circle cx="{}" cy="{}" r="{}" fill="{}"/></symbol></defs>"##,
        format_number(diameter),
        format_number(diameter),
        format_number(first.rx),
        format_number(first.rx),
        format_number(first.rx),
        rgba_to_css(fill),
    );
    for circle in circles {
        elements.push_str(&format!(
            r##"<use href="#{symbol_id}" x="{}" y="{}" width="{}" height="{}"/>"##,
            format_number(circle.cx - circle.rx),
            format_number(circle.cy - circle.ry),
            format_number(circle.rx * 2.0),
            format_number(circle.ry * 2.0),
        ));
    }
    elements
}

fn ellipse_components_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    fill: [u8; 4],
    ellipses: &[Ellipse],
) -> BaselineVectorization {
    let symbol_id = "symbol_ellipse_000";
    let uses_instance_export = ellipse_instance_exportable(ellipses);
    let elements = if uses_instance_export {
        ellipse_instance_elements(fill, ellipses, symbol_id)
    } else {
        ellipses
            .iter()
            .map(|ellipse| ellipse_element(fill, *ellipse))
            .collect::<Vec<_>>()
            .join("")
    };
    let group_id = "group_000";
    let nodes = ellipses
        .iter()
        .enumerate()
        .map(|(index, ellipse)| {
            ellipse_scene_node(&format!("node_{index:03}"), *ellipse, Some(group_id))
        })
        .collect::<Vec<_>>();
    let mut group = ellipse_component_group(
        group_id,
        nodes.iter().map(|node| node.node_id.clone()).collect(),
        ellipses,
    );
    if uses_instance_export {
        annotate_instance_export(&mut group, symbol_id);
    }
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}">{elements}</svg>
"#,
    );
    BaselineVectorization {
        svg,
        path_count: ellipses.len() as u32,
        node_count: (ellipses.len() * 4) as u32,
        scene_graph: scene_graph_with_groups("editable_ellipse_components", nodes, vec![group]),
    }
}

fn ellipse_instance_exportable(ellipses: &[Ellipse]) -> bool {
    let Some(first) = ellipses.first() else {
        return false;
    };
    ellipses.len() > 1
        && ellipses.iter().all(|ellipse| {
            (ellipse.rx - first.rx).abs() <= 0.001 && (ellipse.ry - first.ry).abs() <= 0.001
        })
        && ellipse_repetition_layout(ellipses).is_some()
}

fn ellipse_instance_elements(fill: [u8; 4], ellipses: &[Ellipse], symbol_id: &str) -> String {
    let Some(first) = ellipses.first() else {
        return String::new();
    };
    let width = first.rx * 2.0;
    let height = first.ry * 2.0;
    let mut elements = format!(
        r##"<defs><symbol id="{symbol_id}" viewBox="0 0 {} {}"><ellipse cx="{}" cy="{}" rx="{}" ry="{}" fill="{}"/></symbol></defs>"##,
        format_number(width),
        format_number(height),
        format_number(first.rx),
        format_number(first.ry),
        format_number(first.rx),
        format_number(first.ry),
        rgba_to_css(fill),
    );
    for ellipse in ellipses {
        elements.push_str(&format!(
            r##"<use href="#{symbol_id}" x="{}" y="{}" width="{}" height="{}"/>"##,
            format_number(ellipse.cx - ellipse.rx),
            format_number(ellipse.cy - ellipse.ry),
            format_number(ellipse.rx * 2.0),
            format_number(ellipse.ry * 2.0),
        ));
    }
    elements
}

fn polygon_components_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    fill: [u8; 4],
    polygons: &[Vec<Point>],
) -> BaselineVectorization {
    let symbol_id = "symbol_polygon_000";
    let uses_instance_export = polygon_instance_exportable(polygons);
    let elements = if uses_instance_export {
        polygon_instance_elements(fill, polygons, symbol_id)
    } else {
        polygons
            .iter()
            .map(|polygon| polygon_element(fill, polygon))
            .collect::<Vec<_>>()
            .join("")
    };
    let group_id = "group_000";
    let nodes = polygons
        .iter()
        .enumerate()
        .map(|(index, polygon)| {
            let mut node = scene_node_in_group(&format!("node_{index:03}"), "polygon", group_id);
            node.metadata
                .insert("point_count".to_owned(), serde_json::json!(polygon.len()));
            node
        })
        .collect::<Vec<_>>();
    let mut group = polygon_component_group(
        group_id,
        nodes.iter().map(|node| node.node_id.clone()).collect(),
        polygons,
    );
    if uses_instance_export {
        annotate_instance_export(&mut group, symbol_id);
    }
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}">{elements}</svg>
"#,
    );
    BaselineVectorization {
        svg,
        path_count: polygons.len() as u32,
        node_count: polygons.iter().map(|polygon| polygon.len() as u32).sum(),
        scene_graph: scene_graph_with_groups("editable_polygon_components", nodes, vec![group]),
    }
}

fn polygon_instance_exportable(polygons: &[Vec<Point>]) -> bool {
    polygons.len() > 1
        && polygons_share_relative_shape(polygons)
        && polygon_repetition_layout(polygons).is_some()
}

fn polygon_instance_elements(fill: [u8; 4], polygons: &[Vec<Point>], symbol_id: &str) -> String {
    let Some(first) = polygons.first() else {
        return String::new();
    };
    let Some(first_bounds) = polygon_bounds(first) else {
        return String::new();
    };
    let prototype_points = first
        .iter()
        .map(|point| Point {
            x: point.x - first_bounds.x,
            y: point.y - first_bounds.y,
        })
        .collect::<Vec<_>>();
    let mut elements = format!(
        r##"<defs><symbol id="{symbol_id}" viewBox="0 0 {} {}">{}</symbol></defs>"##,
        first_bounds.width,
        first_bounds.height,
        polygon_element(fill, &prototype_points),
    );
    for polygon in polygons {
        if let Some(bounds) = polygon_bounds(polygon) {
            elements.push_str(&format!(
                r##"<use href="#{symbol_id}" x="{}" y="{}" width="{}" height="{}"/>"##,
                bounds.x, bounds.y, bounds.width, bounds.height
            ));
        }
    }
    elements
}

fn polygon_component_group(
    group_id: &str,
    children: Vec<String>,
    polygons: &[Vec<Point>],
) -> SceneGroup {
    let mut group = scene_group_with_metadata(
        group_id,
        children,
        [
            ("relationship", serde_json::json!("same_color_repetition")),
            ("repeat_count", serde_json::json!(polygons.len())),
        ],
    );
    annotate_polygon_repetition_group(&mut group, polygons);
    group.metadata.insert(
        "source_components".to_owned(),
        serde_json::json!("polygons"),
    );
    group
}

fn annotate_polygon_repetition_group(group: &mut SceneGroup, polygons: &[Vec<Point>]) {
    let Some(first_child) = group.children.first() else {
        return;
    };
    let uniform_shape = polygons_share_relative_shape(polygons);
    let spacing = polygon_repetition_layout(polygons);
    let instance_candidate = uniform_shape && spacing.is_some() && polygons.len() > 1;

    group.metadata.insert(
        "instance_candidate".to_owned(),
        serde_json::json!(instance_candidate),
    );
    group
        .metadata
        .insert("prototype_node".to_owned(), serde_json::json!(first_child));
    group.metadata.insert(
        "instance_count".to_owned(),
        serde_json::json!(polygons.len()),
    );
    group
        .metadata
        .insert("uniform_size".to_owned(), serde_json::json!(uniform_shape));

    annotate_repetition_spacing(group, spacing);
}

fn annotate_instance_export(group: &mut SceneGroup, symbol_id: &str) {
    group.metadata.insert(
        "export_strategy".to_owned(),
        serde_json::json!("svg_symbol_use_instances"),
    );
    group
        .metadata
        .insert("symbol_id".to_owned(), serde_json::json!(symbol_id));
    group
        .metadata
        .insert("symbol_element".to_owned(), serde_json::json!(true));
}

fn lettering_component_primitives_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    fill: [u8; 4],
    components: &[ComponentPrimitive],
) -> BaselineVectorization {
    let group_id = "group_000";
    let mut elements = vec![];
    let mut nodes = vec![];
    let mut child_ids = vec![];
    let mut node_count = 0_u32;

    for (index, component) in components.iter().enumerate() {
        let node_id = format!("node_{index:03}");
        elements.push(component_primitive_element(fill, component));
        nodes.push(component_primitive_scene_node(
            &node_id,
            component,
            Some(group_id),
        ));
        child_ids.push(node_id);
        node_count += component_primitive_node_count(component);
    }

    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}">"#
    );
    svg.push_str(&elements.join(""));
    svg.push_str("</svg>\n");

    BaselineVectorization {
        svg,
        path_count: components.len() as u32,
        node_count,
        scene_graph: scene_graph_with_groups(
            "editable_lettering_counter_components",
            nodes,
            vec![lettering_component_group(group_id, child_ids, components)],
        ),
    }
}

fn lettering_component_primitive_rows_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    fill: [u8; 4],
    rows: &[Vec<ComponentPrimitive>],
) -> BaselineVectorization {
    let mut elements = vec![];
    let mut nodes = vec![];
    let mut groups = vec![];
    let mut node_index = 0_u32;
    let mut node_count = 0_u32;
    let mut path_count = 0_u32;

    for (group_index, components) in rows.iter().enumerate() {
        let group_id = format!("group_{group_index:03}");
        let mut child_ids = vec![];
        for component in components {
            let node_id = format!("node_{node_index:03}");
            elements.push(component_primitive_element(fill, component));
            nodes.push(component_primitive_scene_node(
                &node_id,
                component,
                Some(&group_id),
            ));
            child_ids.push(node_id);
            node_count += component_primitive_node_count(component);
            node_index += 1;
            path_count += 1;
        }
        groups.push(lettering_component_group(&group_id, child_ids, components));
    }

    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}">"#
    );
    svg.push_str(&elements.join(""));
    svg.push_str("</svg>\n");

    BaselineVectorization {
        svg,
        path_count,
        node_count,
        scene_graph: scene_graph_with_groups(
            "editable_stacked_lettering_components",
            nodes,
            groups,
        ),
    }
}

fn rect_element(fill: [u8; 4], rect: Rect) -> String {
    format!(
        r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{}"/>"#,
        rect.x,
        rect.y,
        rect.width,
        rect.height,
        rgba_to_css(fill),
    )
}

fn polygon_element(fill: [u8; 4], points: &[Point]) -> String {
    format!(
        r#"<polygon points="{}" fill="{}"/>"#,
        polygon_points_data(points),
        rgba_to_css(fill),
    )
}

fn polygon_points_data(points: &[Point]) -> String {
    points
        .iter()
        .map(|point| format!("{},{}", point.x, point.y))
        .collect::<Vec<_>>()
        .join(" ")
}

fn component_primitive_element(fill: [u8; 4], component: &ComponentPrimitive) -> String {
    match component {
        ComponentPrimitive::Rectangle(rect) => rect_element(fill, *rect),
        ComponentPrimitive::RoundedRect(rounded_rect) => {
            material_rounded_rect_element(fill, *rounded_rect)
        }
        ComponentPrimitive::Ellipse(ellipse) => ellipse_element(fill, *ellipse),
        ComponentPrimitive::RectCircleCutout(cutout) => rect_circle_cutout_element(fill, *cutout),
        ComponentPrimitive::RectSingleRectCutout(cutout) => {
            rect_single_rect_cutout_element(fill, *cutout)
        }
        ComponentPrimitive::RectRoundedRectCutout(cutout) => {
            rect_rounded_rect_cutout_element(fill, *cutout)
        }
        ComponentPrimitive::RectPolygonCutout(cutout) => rect_polygon_cutout_element(fill, *cutout),
        ComponentPrimitive::RectCrossCutout(cutout) => rect_cross_cutout_element(fill, cutout),
        ComponentPrimitive::RectMixedCutout(cutout) => rect_mixed_cutout_element(fill, cutout),
        ComponentPrimitive::LobeBridge(lobe_bridge) => lobe_bridge_element(fill, *lobe_bridge),
        ComponentPrimitive::Polygon(polygon) => polygon_element(fill, polygon.points()),
    }
}

fn component_primitive_scene_node(
    node_id: &str,
    component: &ComponentPrimitive,
    parent_group: Option<&str>,
) -> SceneNode {
    match component {
        ComponentPrimitive::Rectangle(_) => {
            if let Some(parent_group) = parent_group {
                scene_node_in_group(node_id, "rectangle", parent_group)
            } else {
                scene_node(node_id, "rectangle")
            }
        }
        ComponentPrimitive::RoundedRect(rounded_rect) => {
            let mut node = if let Some(parent_group) = parent_group {
                scene_node_in_group(node_id, "rounded_rectangle", parent_group)
            } else {
                scene_node(node_id, "rounded_rectangle")
            };
            node.metadata
                .insert("rx".to_owned(), serde_json::json!(rounded_rect.rx));
            node.metadata
                .insert("ry".to_owned(), serde_json::json!(rounded_rect.ry));
            node
        }
        ComponentPrimitive::Ellipse(ellipse) => ellipse_scene_node(node_id, *ellipse, parent_group),
        ComponentPrimitive::RectCircleCutout(cutout) => {
            rect_circle_cutout_scene_node(node_id, *cutout, parent_group)
        }
        ComponentPrimitive::RectSingleRectCutout(cutout) => {
            rect_single_rect_cutout_scene_node(node_id, *cutout, parent_group)
        }
        ComponentPrimitive::RectRoundedRectCutout(cutout) => {
            rect_rounded_rect_cutout_scene_node(node_id, *cutout, parent_group)
        }
        ComponentPrimitive::RectPolygonCutout(cutout) => {
            rect_polygon_cutout_scene_node(node_id, *cutout, parent_group)
        }
        ComponentPrimitive::RectCrossCutout(cutout) => {
            rect_cross_cutout_scene_node(node_id, cutout, parent_group)
        }
        ComponentPrimitive::RectMixedCutout(cutout) => {
            rect_mixed_cutout_scene_node(node_id, cutout, parent_group)
        }
        ComponentPrimitive::LobeBridge(lobe_bridge) => {
            lobe_bridge_scene_node(node_id, *lobe_bridge, parent_group)
        }
        ComponentPrimitive::Polygon(polygon) => {
            let mut node = if let Some(parent_group) = parent_group {
                scene_node_in_group(node_id, "polygon", parent_group)
            } else {
                scene_node(node_id, "polygon")
            };
            node.metadata.insert(
                "point_count".to_owned(),
                serde_json::json!(polygon.point_count),
            );
            node
        }
    }
}

fn component_primitive_node_count(component: &ComponentPrimitive) -> u32 {
    match component {
        ComponentPrimitive::Rectangle(_) => 4,
        ComponentPrimitive::RoundedRect(_) => 4,
        ComponentPrimitive::Ellipse(_) => 4,
        ComponentPrimitive::RectCircleCutout(_) => 8,
        ComponentPrimitive::RectSingleRectCutout(_) => 8,
        ComponentPrimitive::RectRoundedRectCutout(_) => 12,
        ComponentPrimitive::RectPolygonCutout(cutout) => 4 + cutout.cutout.point_count as u32,
        ComponentPrimitive::RectCrossCutout(cutout) => 4 + cutout.cutout.len() as u32,
        ComponentPrimitive::RectMixedCutout(cutout) => 4 + (cutout.cutouts.len() as u32 * 4),
        ComponentPrimitive::LobeBridge(_) => 12,
        ComponentPrimitive::Polygon(polygon) => polygon.point_count as u32,
    }
}

fn ellipse_element(fill: [u8; 4], ellipse: Ellipse) -> String {
    if (ellipse.rx - ellipse.ry).abs() <= 0.001 {
        format!(
            r#"<circle cx="{}" cy="{}" r="{}" fill="{}"/>"#,
            format_number(ellipse.cx),
            format_number(ellipse.cy),
            format_number(ellipse.rx),
            rgba_to_css(fill),
        )
    } else {
        format!(
            r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" fill="{}"/>"#,
            format_number(ellipse.cx),
            format_number(ellipse.cy),
            format_number(ellipse.rx),
            format_number(ellipse.ry),
            rgba_to_css(fill),
        )
    }
}

fn lobe_bridge_element(fill: [u8; 4], lobe_bridge: LobeBridge) -> String {
    format!(
        "<g>{}{}{}</g>",
        ellipse_element(fill, lobe_bridge.left),
        rect_element(fill, lobe_bridge.bridge),
        ellipse_element(fill, lobe_bridge.right),
    )
}

fn ellipse_scene_node(node_id: &str, ellipse: Ellipse, parent_group: Option<&str>) -> SceneNode {
    let mut node = if (ellipse.rx - ellipse.ry).abs() <= 0.001 {
        scene_node_with_metadata(
            node_id,
            "circle",
            [
                ("center_x", serde_json::json!(ellipse.cx)),
                ("center_y", serde_json::json!(ellipse.cy)),
                ("radius", serde_json::json!(ellipse.rx)),
            ],
        )
    } else {
        scene_node_with_metadata(
            node_id,
            "ellipse",
            [
                ("center_x", serde_json::json!(ellipse.cx)),
                ("center_y", serde_json::json!(ellipse.cy)),
                ("radius_x", serde_json::json!(ellipse.rx)),
                ("radius_y", serde_json::json!(ellipse.ry)),
            ],
        )
    };
    if let Some(parent_group) = parent_group {
        node.parent_group = Some(parent_group.to_owned());
    }
    node
}

fn lobe_bridge_scene_node(
    node_id: &str,
    lobe_bridge: LobeBridge,
    parent_group: Option<&str>,
) -> SceneNode {
    let mut node = scene_node_with_metadata(
        node_id,
        "compound_shape",
        [
            ("compound_shape_kind", serde_json::json!("lobe_bridge")),
            ("construction", serde_json::json!("lobe_bridge")),
            ("subshape_count", serde_json::json!(3)),
            ("left_lobe_cx", serde_json::json!(lobe_bridge.left.cx)),
            ("left_lobe_cy", serde_json::json!(lobe_bridge.left.cy)),
            ("left_lobe_rx", serde_json::json!(lobe_bridge.left.rx)),
            ("left_lobe_ry", serde_json::json!(lobe_bridge.left.ry)),
            ("right_lobe_cx", serde_json::json!(lobe_bridge.right.cx)),
            ("right_lobe_cy", serde_json::json!(lobe_bridge.right.cy)),
            ("right_lobe_rx", serde_json::json!(lobe_bridge.right.rx)),
            ("right_lobe_ry", serde_json::json!(lobe_bridge.right.ry)),
            ("bridge_x", serde_json::json!(lobe_bridge.bridge.x)),
            ("bridge_y", serde_json::json!(lobe_bridge.bridge.y)),
            ("bridge_width", serde_json::json!(lobe_bridge.bridge.width)),
            (
                "bridge_height",
                serde_json::json!(lobe_bridge.bridge.height),
            ),
        ],
    );
    if let Some(parent_group) = parent_group {
        node.parent_group = Some(parent_group.to_owned());
    }
    node
}

fn rounded_rect_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    fill: [u8; 4],
    rounded_rect: RoundedRect,
) -> BaselineVectorization {
    let rect = rounded_rect.rect;
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}"><rect x="{}" y="{}" width="{}" height="{}" rx="{}" ry="{}" fill="{}"/></svg>
"#,
        rect.x,
        rect.y,
        rect.width,
        rect.height,
        format_number(rounded_rect.rx),
        format_number(rounded_rect.ry),
        rgba_to_css(fill),
    );
    BaselineVectorization {
        svg,
        path_count: 1,
        node_count: 8,
        scene_graph: scene_graph(
            "editable_rounded_rectangle",
            vec![scene_node("node_000", "rounded_rectangle")],
        ),
    }
}

fn line_stroke_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    stroke_color: [u8; 4],
    stroke: LineStroke,
) -> BaselineVectorization {
    let path_data = format!(
        "M {} {} L {} {}",
        format_number(stroke.x1),
        format_number(stroke.y1),
        format_number(stroke.x2),
        format_number(stroke.y2)
    );
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}"><path d="{path_data}" fill="none" stroke="{}" stroke-width="{}" stroke-linecap="{}"/></svg>
"#,
        rgba_to_css(stroke_color),
        format_number(stroke.width),
        stroke.linecap.as_str(),
    );
    BaselineVectorization {
        svg,
        path_count: 1,
        node_count: 2,
        scene_graph: scene_graph(
            "editable_stroke",
            vec![scene_node_with_metadata(
                "node_000",
                "stroke",
                [
                    ("point_count", serde_json::json!(2)),
                    ("stroke_width", serde_json::json!(stroke.width)),
                    ("linecap", serde_json::json!(stroke.linecap.as_str())),
                    (
                        "centerline_points",
                        serde_json::json!([[stroke.x1, stroke.y1], [stroke.x2, stroke.y2]]),
                    ),
                ],
            )],
        ),
    }
}

fn polyline_stroke_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    stroke_color: [u8; 4],
    stroke: &PolylineStroke,
) -> BaselineVectorization {
    let path_data = stroke
        .points
        .iter()
        .enumerate()
        .map(|(index, (x, y))| {
            let command = if index == 0 { "M" } else { "L" };
            format!("{command} {} {}", format_number(*x), format_number(*y))
        })
        .collect::<Vec<_>>()
        .join(" ");
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}"><path d="{path_data}" fill="none" stroke="{}" stroke-width="{}" stroke-linecap="{}" stroke-linejoin="{}"/></svg>
"#,
        rgba_to_css(stroke_color),
        format_number(stroke.width),
        stroke.linecap.as_str(),
        stroke.linejoin.as_str(),
    );
    let mut node = scene_node_with_metadata(
        "node_000",
        "stroke",
        [
            ("point_count", serde_json::json!(stroke.points.len())),
            ("stroke_width", serde_json::json!(stroke.width)),
            ("linecap", serde_json::json!(stroke.linecap.as_str())),
            ("linejoin", serde_json::json!(stroke.linejoin.as_str())),
            (
                "centerline_points",
                serde_json::json!(
                    stroke
                        .points
                        .iter()
                        .map(|(x, y)| serde_json::json!([x, y]))
                        .collect::<Vec<_>>()
                ),
            ),
        ],
    );
    if let Some(symmetry) = point_list_reflection_symmetry(&stroke.points) {
        node.metadata
            .insert("symmetry_candidate".to_owned(), serde_json::json!(true));
        node.metadata
            .insert("symmetry_kind".to_owned(), serde_json::json!(symmetry.kind));
        if let Some(axis_x) = symmetry.axis_x {
            node.metadata
                .insert("symmetry_axis_x".to_owned(), serde_json::json!(axis_x));
        }
        if let Some(axis_y) = symmetry.axis_y {
            node.metadata
                .insert("symmetry_axis_y".to_owned(), serde_json::json!(axis_y));
        }
        node.metadata.insert(
            "symmetry_point_pairs".to_owned(),
            serde_json::json!(symmetry.point_pairs),
        );
    }
    BaselineVectorization {
        svg,
        path_count: 1,
        node_count: stroke.points.len() as u32,
        scene_graph: scene_graph("editable_polyline_stroke", vec![node]),
    }
}

fn arc_stroke_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    stroke_color: [u8; 4],
    stroke: ArcStroke,
) -> BaselineVectorization {
    let start = arc_stroke_endpoint(stroke, 0.0);
    let end = arc_stroke_endpoint(stroke, 1.0);
    let path_data = format!(
        "M {} {} A {} {} 0 0 {} {} {}",
        format_number(start.0),
        format_number(start.1),
        format_number(stroke.radius),
        format_number(stroke.radius),
        stroke.direction.sweep_flag(),
        format_number(end.0),
        format_number(end.1)
    );
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}"><path d="{path_data}" fill="none" stroke="{}" stroke-width="{}" stroke-linecap="{}"/></svg>
"#,
        rgba_to_css(stroke_color),
        format_number(stroke.width),
        stroke.linecap.as_str(),
    );
    let centerline_points = arc_stroke_centerline_points(stroke);
    let mut node = scene_node_with_metadata(
        "node_000",
        "stroke",
        [
            ("centerline_kind", serde_json::json!("arc")),
            (
                "point_count",
                serde_json::json!(ARC_STROKE_CENTERLINE_SAMPLES),
            ),
            ("stroke_width", serde_json::json!(stroke.width)),
            ("linecap", serde_json::json!(stroke.linecap.as_str())),
            ("arc_center_x", serde_json::json!(stroke.cx)),
            ("arc_center_y", serde_json::json!(stroke.cy)),
            ("arc_radius", serde_json::json!(stroke.radius)),
            (
                "arc_direction",
                serde_json::json!(stroke.direction.as_str()),
            ),
            (
                "centerline_points",
                serde_json::json!(
                    centerline_points
                        .iter()
                        .map(|(x, y)| serde_json::json!([x, y]))
                        .collect::<Vec<_>>()
                ),
            ),
        ],
    );
    if let Some(symmetry) = point_list_reflection_symmetry(&centerline_points) {
        node.metadata
            .insert("symmetry_candidate".to_owned(), serde_json::json!(true));
        node.metadata
            .insert("symmetry_kind".to_owned(), serde_json::json!(symmetry.kind));
        if let Some(axis_x) = symmetry.axis_x {
            node.metadata
                .insert("symmetry_axis_x".to_owned(), serde_json::json!(axis_x));
        }
        if let Some(axis_y) = symmetry.axis_y {
            node.metadata
                .insert("symmetry_axis_y".to_owned(), serde_json::json!(axis_y));
        }
        node.metadata.insert(
            "symmetry_point_pairs".to_owned(),
            serde_json::json!(symmetry.point_pairs),
        );
    }
    BaselineVectorization {
        svg,
        path_count: 1,
        node_count: 3,
        scene_graph: scene_graph("editable_arc_stroke", vec![node]),
    }
}

fn arc_stroke_endpoint(stroke: ArcStroke, t: f64) -> (f64, f64) {
    let angle = stroke.direction.centerline_angle(t);
    (
        stroke.cx + stroke.radius * angle.cos(),
        stroke.cy - stroke.radius * angle.sin(),
    )
}

fn arc_stroke_centerline_points(stroke: ArcStroke) -> Vec<(f64, f64)> {
    (0..ARC_STROKE_CENTERLINE_SAMPLES)
        .map(|index| {
            let t = index as f64 / (ARC_STROKE_CENTERLINE_SAMPLES - 1) as f64;
            arc_stroke_endpoint(stroke, t)
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct PolylineSymmetry {
    axis_x: f64,
    point_pairs: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct PointListSymmetry {
    kind: &'static str,
    axis_x: Option<f64>,
    axis_y: Option<f64>,
    point_pairs: usize,
}

fn point_list_reflection_symmetry(points: &[(f64, f64)]) -> Option<PointListSymmetry> {
    point_list_vertical_reflection_symmetry(points)
        .map(|symmetry| PointListSymmetry {
            kind: "vertical_reflection",
            axis_x: Some(symmetry.axis_x),
            axis_y: None,
            point_pairs: symmetry.point_pairs,
        })
        .or_else(|| point_list_horizontal_reflection_symmetry(points))
}

fn point_list_vertical_reflection_symmetry(points: &[(f64, f64)]) -> Option<PolylineSymmetry> {
    if points.len() < 3 {
        return None;
    }

    let mut axis_x: Option<f64> = None;
    let point_pairs = points.len() / 2;
    for index in 0..point_pairs {
        let left = points[index];
        let right = points[points.len() - 1 - index];
        if (left.1 - right.1).abs() > 0.001 {
            return None;
        }
        let pair_axis = (left.0 + right.0) / 2.0;
        if let Some(axis_x) = axis_x {
            if (axis_x - pair_axis).abs() > 0.001 {
                return None;
            }
        } else {
            axis_x = Some(pair_axis);
        }
    }

    let axis_x = axis_x?;
    if points.len() % 2 == 1 {
        let center = points[points.len() / 2];
        if (center.0 - axis_x).abs() > 0.001 {
            return None;
        }
    }

    Some(PolylineSymmetry {
        axis_x,
        point_pairs,
    })
}

fn point_list_horizontal_reflection_symmetry(points: &[(f64, f64)]) -> Option<PointListSymmetry> {
    if points.len() < 3 {
        return None;
    }

    let mut axis_y: Option<f64> = None;
    let point_pairs = points.len() / 2;
    for index in 0..point_pairs {
        let top = points[index];
        let bottom = points[points.len() - 1 - index];
        if (top.0 - bottom.0).abs() > 0.001 {
            return None;
        }
        let pair_axis = (top.1 + bottom.1) / 2.0;
        if let Some(axis_y) = axis_y {
            if (axis_y - pair_axis).abs() > 0.001 {
                return None;
            }
        } else {
            axis_y = Some(pair_axis);
        }
    }

    let axis_y = axis_y?;
    if points.len() % 2 == 1 {
        let center = points[points.len() / 2];
        if (center.1 - axis_y).abs() > 0.001 {
            return None;
        }
    }

    Some(PointListSymmetry {
        kind: "horizontal_reflection",
        axis_x: None,
        axis_y: Some(axis_y),
        point_pairs,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Ellipse {
    cx: f64,
    cy: f64,
    rx: f64,
    ry: f64,
}

fn ellipse_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    fill: [u8; 4],
    ellipse: Ellipse,
) -> BaselineVectorization {
    let element = if (ellipse.rx - ellipse.ry).abs() < 0.001 {
        format!(
            r#"<circle cx="{}" cy="{}" r="{}" fill="{}"/>"#,
            format_number(ellipse.cx),
            format_number(ellipse.cy),
            format_number(ellipse.rx),
            rgba_to_css(fill),
        )
    } else {
        format!(
            r#"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" fill="{}"/>"#,
            format_number(ellipse.cx),
            format_number(ellipse.cy),
            format_number(ellipse.rx),
            format_number(ellipse.ry),
            rgba_to_css(fill),
        )
    };
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}">{element}</svg>
"#,
    );
    BaselineVectorization {
        svg,
        path_count: 1,
        node_count: 4,
        scene_graph: scene_graph(
            if (ellipse.rx - ellipse.ry).abs() < 0.001 {
                "editable_circle"
            } else {
                "editable_ellipse"
            },
            vec![scene_node(
                "node_000",
                if (ellipse.rx - ellipse.ry).abs() < 0.001 {
                    "circle"
                } else {
                    "ellipse"
                },
            )],
        ),
    }
}

fn circle_ring_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    fill: [u8; 4],
    ring: CircleRing,
) -> BaselineVectorization {
    let outer = ring.outer_r;
    let inner = ring.inner_r;
    let path_data = format!(
        "M {} {} A {} {} 0 1 0 {} {} A {} {} 0 1 0 {} {} Z M {} {} A {} {} 0 1 0 {} {} A {} {} 0 1 0 {} {} Z",
        format_number(ring.cx + outer),
        format_number(ring.cy),
        format_number(outer),
        format_number(outer),
        format_number(ring.cx - outer),
        format_number(ring.cy),
        format_number(outer),
        format_number(outer),
        format_number(ring.cx + outer),
        format_number(ring.cy),
        format_number(ring.cx + inner),
        format_number(ring.cy),
        format_number(inner),
        format_number(inner),
        format_number(ring.cx - inner),
        format_number(ring.cy),
        format_number(inner),
        format_number(inner),
        format_number(ring.cx + inner),
        format_number(ring.cy),
    );
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}"><path d="{path_data}" fill="{}" fill-rule="evenodd"/></svg>
"#,
        rgba_to_css(fill),
    );
    BaselineVectorization {
        svg,
        path_count: 1,
        node_count: 8,
        scene_graph: scene_graph(
            "editable_ring",
            vec![scene_node_with_metadata(
                "node_000",
                "ring",
                [
                    ("center_x", serde_json::json!(ring.cx)),
                    ("center_y", serde_json::json!(ring.cy)),
                    ("outer_radius", serde_json::json!(ring.outer_r)),
                    ("inner_radius", serde_json::json!(ring.inner_r)),
                    ("cutout_count", serde_json::json!(1)),
                    ("construction", serde_json::json!("compound_path_evenodd")),
                    (
                        "rejected_alternative",
                        serde_json::json!(BACKGROUND_OVERLAY_CUTOUT_ALTERNATIVE),
                    ),
                ],
            )],
        ),
    }
}

fn rect_circle_cutout_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    fill: [u8; 4],
    cutout: RectCircleCutout,
) -> BaselineVectorization {
    let element = rect_circle_cutout_element(fill, cutout);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}">{element}</svg>
"#,
    );
    let scene_id = if circle_axis_mismatch(cutout.circle) <= 0.001 {
        "editable_rect_circle_cutout"
    } else {
        "editable_rect_ellipse_cutout"
    };
    BaselineVectorization {
        svg,
        path_count: 1,
        node_count: 8,
        scene_graph: scene_graph(
            scene_id,
            vec![rect_circle_cutout_scene_node("node_000", cutout, None)],
        ),
    }
}

fn rect_circle_cutout_element(fill: [u8; 4], cutout: RectCircleCutout) -> String {
    format!(
        r#"<path d="{}" fill="{}" fill-rule="evenodd"/>"#,
        rect_circle_cutout_path_data(cutout),
        rgba_to_css(fill),
    )
}

fn rect_circle_cutout_path_data(cutout: RectCircleCutout) -> String {
    let rect = cutout.rect;
    let circle = cutout.circle;
    format!(
        "M {} {} H {} V {} H {} Z M {} {} A {} {} 0 1 0 {} {} A {} {} 0 1 0 {} {} Z",
        format_number(f64::from(rect.x)),
        format_number(f64::from(rect.y)),
        format_number(f64::from(rect.x + rect.width)),
        format_number(f64::from(rect.y + rect.height)),
        format_number(f64::from(rect.x)),
        format_number(circle.cx + circle.rx),
        format_number(circle.cy),
        format_number(circle.rx),
        format_number(circle.ry),
        format_number(circle.cx - circle.rx),
        format_number(circle.cy),
        format_number(circle.rx),
        format_number(circle.ry),
        format_number(circle.cx + circle.rx),
        format_number(circle.cy),
    )
}

fn rect_circle_cutout_scene_node(
    node_id: &str,
    cutout: RectCircleCutout,
    parent_group: Option<&str>,
) -> SceneNode {
    let rect = cutout.rect;
    let circle = cutout.circle;
    let mut node = if circle_axis_mismatch(circle) <= 0.001 {
        scene_node_with_metadata(
            node_id,
            "compound_path",
            [
                ("outer_shape", serde_json::json!("rectangle")),
                ("negative_shape_hint", serde_json::json!("circle")),
                ("cutout_count", serde_json::json!(1)),
                ("construction", serde_json::json!("compound_path_evenodd")),
                ("x", serde_json::json!(rect.x)),
                ("y", serde_json::json!(rect.y)),
                ("width", serde_json::json!(rect.width)),
                ("height", serde_json::json!(rect.height)),
                ("cutout_cx", serde_json::json!(circle.cx)),
                ("cutout_cy", serde_json::json!(circle.cy)),
                ("cutout_r", serde_json::json!(circle.rx)),
                (
                    "rejected_alternative",
                    serde_json::json!(BACKGROUND_OVERLAY_CUTOUT_ALTERNATIVE),
                ),
            ],
        )
    } else {
        scene_node_with_metadata(
            node_id,
            "compound_path",
            [
                ("outer_shape", serde_json::json!("rectangle")),
                ("negative_shape_hint", serde_json::json!("ellipse")),
                ("cutout_count", serde_json::json!(1)),
                ("construction", serde_json::json!("compound_path_evenodd")),
                ("x", serde_json::json!(rect.x)),
                ("y", serde_json::json!(rect.y)),
                ("width", serde_json::json!(rect.width)),
                ("height", serde_json::json!(rect.height)),
                ("cutout_cx", serde_json::json!(circle.cx)),
                ("cutout_cy", serde_json::json!(circle.cy)),
                ("cutout_rx", serde_json::json!(circle.rx)),
                ("cutout_ry", serde_json::json!(circle.ry)),
                (
                    "rejected_alternative",
                    serde_json::json!(BACKGROUND_OVERLAY_CUTOUT_ALTERNATIVE),
                ),
            ],
        )
    };
    if let Some(parent_group) = parent_group {
        node.parent_group = Some(parent_group.to_owned());
    }
    node
}

fn rect_rect_cutout_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    fill: [u8; 4],
    cutout: RectRectCutout,
) -> BaselineVectorization {
    let element = rect_rect_cutout_element(fill, &cutout);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}">{element}</svg>
"#,
    );
    let scene_id = if cutout.cutouts.len() == 1 {
        if rect_cutout_shape_hint(cutout.cutouts[0]) == "line" {
            "editable_rect_line_cutout"
        } else {
            "editable_rect_rect_cutout"
        }
    } else {
        "editable_rect_multi_rect_cutout"
    };
    BaselineVectorization {
        svg,
        path_count: 1,
        node_count: 4 + (cutout.cutouts.len() as u32 * 4),
        scene_graph: scene_graph(
            scene_id,
            vec![rect_rect_cutout_scene_node("node_000", &cutout, None)],
        ),
    }
}

fn rect_rect_cutout_element(fill: [u8; 4], cutout: &RectRectCutout) -> String {
    format!(
        r#"<path d="{}" fill="{}" fill-rule="evenodd"/>"#,
        rect_rect_cutout_path_data(cutout),
        rgba_to_css(fill),
    )
}

fn rect_single_rect_cutout_element(fill: [u8; 4], cutout: RectSingleRectCutout) -> String {
    rect_rect_cutout_element(
        fill,
        &RectRectCutout {
            rect: cutout.rect,
            cutouts: vec![cutout.cutout],
        },
    )
}

fn rect_rect_cutout_path_data(cutout: &RectRectCutout) -> String {
    let rect = cutout.rect;
    let mut path = format!(
        "M {} {} H {} V {} H {} Z",
        format_number(f64::from(rect.x)),
        format_number(f64::from(rect.y)),
        format_number(f64::from(rect.x + rect.width)),
        format_number(f64::from(rect.y + rect.height)),
        format_number(f64::from(rect.x)),
    );
    for hole in &cutout.cutouts {
        path.push_str(&format!(
            " M {} {} H {} V {} H {} Z",
            format_number(f64::from(hole.x)),
            format_number(f64::from(hole.y)),
            format_number(f64::from(hole.x + hole.width)),
            format_number(f64::from(hole.y + hole.height)),
            format_number(f64::from(hole.x)),
        ));
    }
    path
}

fn rect_rect_cutout_scene_node(
    node_id: &str,
    cutout: &RectRectCutout,
    parent_group: Option<&str>,
) -> SceneNode {
    let rect = cutout.rect;
    let mut node = scene_node(node_id, "compound_path");
    node.metadata
        .insert("outer_shape".to_owned(), serde_json::json!("rectangle"));
    node.metadata.insert(
        "negative_shape_hint".to_owned(),
        serde_json::json!(rect_rect_cutout_shape_hint(cutout)),
    );
    node.metadata.insert(
        "cutout_count".to_owned(),
        serde_json::json!(cutout.cutouts.len()),
    );
    node.metadata.insert(
        "construction".to_owned(),
        serde_json::json!("compound_path_evenodd"),
    );
    node.metadata
        .insert("x".to_owned(), serde_json::json!(rect.x));
    node.metadata
        .insert("y".to_owned(), serde_json::json!(rect.y));
    node.metadata
        .insert("width".to_owned(), serde_json::json!(rect.width));
    node.metadata
        .insert("height".to_owned(), serde_json::json!(rect.height));
    if let Some(first_cutout) = cutout.cutouts.first() {
        node.metadata
            .insert("cutout_x".to_owned(), serde_json::json!(first_cutout.x));
        node.metadata
            .insert("cutout_y".to_owned(), serde_json::json!(first_cutout.y));
        node.metadata.insert(
            "cutout_width".to_owned(),
            serde_json::json!(first_cutout.width),
        );
        node.metadata.insert(
            "cutout_height".to_owned(),
            serde_json::json!(first_cutout.height),
        );
    }
    let cutouts = cutout
        .cutouts
        .iter()
        .map(|hole| {
            serde_json::json!({
                "kind": rect_cutout_shape_hint(*hole),
                "x": hole.x,
                "y": hole.y,
                "width": hole.width,
                "height": hole.height,
            })
        })
        .collect::<Vec<_>>();
    node.metadata
        .insert("cutouts".to_owned(), serde_json::json!(cutouts));
    node.metadata.insert(
        "rejected_alternative".to_owned(),
        serde_json::json!(BACKGROUND_OVERLAY_CUTOUT_ALTERNATIVE),
    );
    if let Some(parent_group) = parent_group {
        node.parent_group = Some(parent_group.to_owned());
    }
    node
}

fn rect_single_rect_cutout_scene_node(
    node_id: &str,
    cutout: RectSingleRectCutout,
    parent_group: Option<&str>,
) -> SceneNode {
    rect_rect_cutout_scene_node(
        node_id,
        &RectRectCutout {
            rect: cutout.rect,
            cutouts: vec![cutout.cutout],
        },
        parent_group,
    )
}

fn rect_cutout_shape_hint(rect: Rect) -> &'static str {
    if rect.width >= rect.height.saturating_mul(4) || rect.height >= rect.width.saturating_mul(4) {
        "line"
    } else {
        "rectangle"
    }
}

fn rect_rect_cutout_shape_hint(cutout: &RectRectCutout) -> &'static str {
    if let [single] = cutout.cutouts.as_slice() {
        rect_cutout_shape_hint(*single)
    } else {
        "rectangle"
    }
}

fn rect_rounded_rect_cutout_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    fill: [u8; 4],
    cutout: RectRoundedRectCutout,
) -> BaselineVectorization {
    let element = rect_rounded_rect_cutout_element(fill, cutout);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}">{element}</svg>
"#,
    );
    BaselineVectorization {
        svg,
        path_count: 1,
        node_count: 12,
        scene_graph: scene_graph(
            "editable_rect_rounded_rect_cutout",
            vec![rect_rounded_rect_cutout_scene_node(
                "node_000", cutout, None,
            )],
        ),
    }
}

fn rect_rounded_rect_cutout_element(fill: [u8; 4], cutout: RectRoundedRectCutout) -> String {
    format!(
        r#"<path d="{}" fill="{}" fill-rule="evenodd"/>"#,
        rect_rounded_rect_cutout_path_data(cutout),
        rgba_to_css(fill),
    )
}

fn rect_rounded_rect_cutout_path_data(cutout: RectRoundedRectCutout) -> String {
    let rect = cutout.rect;
    format!(
        "M {} {} H {} V {} H {} Z {}",
        format_number(f64::from(rect.x)),
        format_number(f64::from(rect.y)),
        format_number(f64::from(rect.x + rect.width)),
        format_number(f64::from(rect.y + rect.height)),
        format_number(f64::from(rect.x)),
        rounded_rect_path_data(cutout.cutout),
    )
}

fn rounded_rect_path_data(rounded_rect: RoundedRect) -> String {
    let rect = rounded_rect.rect;
    let rx = rounded_rect.rx.min(f64::from(rect.width) / 2.0);
    let ry = rounded_rect.ry.min(f64::from(rect.height) / 2.0);
    let x = f64::from(rect.x);
    let y = f64::from(rect.y);
    let right = f64::from(rect.x + rect.width);
    let bottom = f64::from(rect.y + rect.height);
    format!(
        "M {} {} H {} A {} {} 0 0 1 {} {} V {} A {} {} 0 0 1 {} {} H {} A {} {} 0 0 1 {} {} V {} A {} {} 0 0 1 {} {} Z",
        format_number(x + rx),
        format_number(y),
        format_number(right - rx),
        format_number(rx),
        format_number(ry),
        format_number(right),
        format_number(y + ry),
        format_number(bottom - ry),
        format_number(rx),
        format_number(ry),
        format_number(right - rx),
        format_number(bottom),
        format_number(x + rx),
        format_number(rx),
        format_number(ry),
        format_number(x),
        format_number(bottom - ry),
        format_number(y + ry),
        format_number(rx),
        format_number(ry),
        format_number(x + rx),
        format_number(y),
    )
}

fn rect_rounded_rect_cutout_scene_node(
    node_id: &str,
    cutout: RectRoundedRectCutout,
    parent_group: Option<&str>,
) -> SceneNode {
    let rect = cutout.rect;
    let hole = cutout.cutout;
    let mut node = scene_node(node_id, "compound_path");
    node.metadata
        .insert("outer_shape".to_owned(), serde_json::json!("rectangle"));
    node.metadata.insert(
        "negative_shape_hint".to_owned(),
        serde_json::json!("rounded_rectangle"),
    );
    node.metadata
        .insert("cutout_count".to_owned(), serde_json::json!(1));
    node.metadata.insert(
        "construction".to_owned(),
        serde_json::json!("compound_path_evenodd"),
    );
    node.metadata
        .insert("x".to_owned(), serde_json::json!(rect.x));
    node.metadata
        .insert("y".to_owned(), serde_json::json!(rect.y));
    node.metadata
        .insert("width".to_owned(), serde_json::json!(rect.width));
    node.metadata
        .insert("height".to_owned(), serde_json::json!(rect.height));
    node.metadata
        .insert("cutout_x".to_owned(), serde_json::json!(hole.rect.x));
    node.metadata
        .insert("cutout_y".to_owned(), serde_json::json!(hole.rect.y));
    node.metadata.insert(
        "cutout_width".to_owned(),
        serde_json::json!(hole.rect.width),
    );
    node.metadata.insert(
        "cutout_height".to_owned(),
        serde_json::json!(hole.rect.height),
    );
    node.metadata
        .insert("cutout_rx".to_owned(), serde_json::json!(hole.rx));
    node.metadata
        .insert("cutout_ry".to_owned(), serde_json::json!(hole.ry));
    node.metadata.insert(
        "rejected_alternative".to_owned(),
        serde_json::json!(BACKGROUND_OVERLAY_CUTOUT_ALTERNATIVE),
    );
    if let Some(parent_group) = parent_group {
        node.parent_group = Some(parent_group.to_owned());
    }
    node
}

fn rect_polygon_cutout_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    fill: [u8; 4],
    cutout: RectPolygonCutout,
) -> BaselineVectorization {
    let element = rect_polygon_cutout_element(fill, cutout);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}">{element}</svg>
"#,
    );
    BaselineVectorization {
        svg,
        path_count: 1,
        node_count: 4 + cutout.cutout.point_count as u32,
        scene_graph: scene_graph(
            "editable_rect_polygon_cutout",
            vec![rect_polygon_cutout_scene_node("node_000", cutout, None)],
        ),
    }
}

fn rect_polygon_cutout_element(fill: [u8; 4], cutout: RectPolygonCutout) -> String {
    format!(
        r#"<path d="{}" fill="{}" fill-rule="evenodd"/>"#,
        rect_polygon_cutout_path_data(cutout),
        rgba_to_css(fill),
    )
}

fn rect_polygon_cutout_path_data(cutout: RectPolygonCutout) -> String {
    let rect = cutout.rect;
    format!(
        "M {} {} H {} V {} H {} Z {}",
        format_number(f64::from(rect.x)),
        format_number(f64::from(rect.y)),
        format_number(f64::from(rect.x + rect.width)),
        format_number(f64::from(rect.y + rect.height)),
        format_number(f64::from(rect.x)),
        polygon_path_data(cutout.cutout.points()),
    )
}

fn rect_cross_cutout_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    fill: [u8; 4],
    cutout: &RectCrossCutout,
) -> BaselineVectorization {
    let element = rect_cross_cutout_element(fill, cutout);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}">{element}</svg>
"#,
    );
    BaselineVectorization {
        svg,
        path_count: 1,
        node_count: 4 + cutout.cutout.len() as u32,
        scene_graph: scene_graph(
            "editable_rect_cross_cutout",
            vec![rect_cross_cutout_scene_node("node_000", cutout, None)],
        ),
    }
}

fn rect_cross_cutout_element(fill: [u8; 4], cutout: &RectCrossCutout) -> String {
    format!(
        r#"<path d="{}" fill="{}" fill-rule="evenodd"/>"#,
        rect_cross_cutout_path_data(cutout),
        rgba_to_css(fill),
    )
}

fn rect_cross_cutout_path_data(cutout: &RectCrossCutout) -> String {
    let rect = cutout.rect;
    format!(
        "M {} {} H {} V {} H {} Z {}",
        format_number(f64::from(rect.x)),
        format_number(f64::from(rect.y)),
        format_number(f64::from(rect.x + rect.width)),
        format_number(f64::from(rect.y + rect.height)),
        format_number(f64::from(rect.x)),
        polygon_path_data(&cutout.cutout),
    )
}

fn polygon_path_data(points: &[Point]) -> String {
    let Some(first) = points.first() else {
        return String::new();
    };
    let mut path = format!(
        "M {} {}",
        format_number(f64::from(first.x)),
        format_number(f64::from(first.y)),
    );
    for point in &points[1..] {
        path.push_str(&format!(
            " L {} {}",
            format_number(f64::from(point.x)),
            format_number(f64::from(point.y)),
        ));
    }
    path.push_str(" Z");
    path
}

fn polygon_path_bounds(points: &[Point]) -> Option<Rect> {
    let first = points.first()?;
    let mut min_x = first.x;
    let mut max_x = first.x;
    let mut min_y = first.y;
    let mut max_y = first.y;
    for point in points.iter().skip(1) {
        min_x = min_x.min(point.x);
        max_x = max_x.max(point.x);
        min_y = min_y.min(point.y);
        max_y = max_y.max(point.y);
    }
    Some(Rect {
        x: min_x,
        y: min_y,
        width: max_x - min_x,
        height: max_y - min_y,
    })
}

fn rect_cross_cutout_scene_node(
    node_id: &str,
    cutout: &RectCrossCutout,
    parent_group: Option<&str>,
) -> SceneNode {
    let rect = cutout.rect;
    let Some(cutout_bounds) = polygon_path_bounds(&cutout.cutout) else {
        return scene_node(node_id, "compound_path");
    };
    let cutout_points = cutout
        .cutout
        .iter()
        .map(|point| serde_json::json!([point.x, point.y]))
        .collect::<Vec<_>>();
    let mut node = scene_node(node_id, "compound_path");
    node.metadata
        .insert("outer_shape".to_owned(), serde_json::json!("rectangle"));
    node.metadata
        .insert("negative_shape_hint".to_owned(), serde_json::json!("cross"));
    node.metadata
        .insert("cutout_count".to_owned(), serde_json::json!(1));
    node.metadata.insert(
        "construction".to_owned(),
        serde_json::json!("compound_path_evenodd"),
    );
    node.metadata
        .insert("x".to_owned(), serde_json::json!(rect.x));
    node.metadata
        .insert("y".to_owned(), serde_json::json!(rect.y));
    node.metadata
        .insert("width".to_owned(), serde_json::json!(rect.width));
    node.metadata
        .insert("height".to_owned(), serde_json::json!(rect.height));
    node.metadata
        .insert("cutout_x".to_owned(), serde_json::json!(cutout_bounds.x));
    node.metadata
        .insert("cutout_y".to_owned(), serde_json::json!(cutout_bounds.y));
    node.metadata.insert(
        "cutout_width".to_owned(),
        serde_json::json!(cutout_bounds.width),
    );
    node.metadata.insert(
        "cutout_height".to_owned(),
        serde_json::json!(cutout_bounds.height),
    );
    node.metadata
        .insert("cutout_points".to_owned(), serde_json::json!(cutout_points));
    node.metadata.insert(
        "rejected_alternative".to_owned(),
        serde_json::json!(BACKGROUND_OVERLAY_CUTOUT_ALTERNATIVE),
    );
    if let Some(parent_group) = parent_group {
        node.parent_group = Some(parent_group.to_owned());
    }
    node
}

fn rect_polygon_cutout_scene_node(
    node_id: &str,
    cutout: RectPolygonCutout,
    parent_group: Option<&str>,
) -> SceneNode {
    let rect = cutout.rect;
    let cutout_bounds = cutout.cutout.bounds;
    let cutout_points = cutout
        .cutout
        .points()
        .iter()
        .map(|point| serde_json::json!([point.x, point.y]))
        .collect::<Vec<_>>();
    let mut node = scene_node(node_id, "compound_path");
    node.metadata
        .insert("outer_shape".to_owned(), serde_json::json!("rectangle"));
    node.metadata.insert(
        "negative_shape_hint".to_owned(),
        serde_json::json!("polygon"),
    );
    node.metadata
        .insert("cutout_count".to_owned(), serde_json::json!(1));
    node.metadata.insert(
        "construction".to_owned(),
        serde_json::json!("compound_path_evenodd"),
    );
    node.metadata
        .insert("x".to_owned(), serde_json::json!(rect.x));
    node.metadata
        .insert("y".to_owned(), serde_json::json!(rect.y));
    node.metadata
        .insert("width".to_owned(), serde_json::json!(rect.width));
    node.metadata
        .insert("height".to_owned(), serde_json::json!(rect.height));
    node.metadata
        .insert("cutout_x".to_owned(), serde_json::json!(cutout_bounds.x));
    node.metadata
        .insert("cutout_y".to_owned(), serde_json::json!(cutout_bounds.y));
    node.metadata.insert(
        "cutout_width".to_owned(),
        serde_json::json!(cutout_bounds.width),
    );
    node.metadata.insert(
        "cutout_height".to_owned(),
        serde_json::json!(cutout_bounds.height),
    );
    node.metadata.insert(
        "cutout_point_count".to_owned(),
        serde_json::json!(cutout.cutout.point_count),
    );
    node.metadata
        .insert("cutout_points".to_owned(), serde_json::json!(cutout_points));
    node.metadata.insert(
        "rejected_alternative".to_owned(),
        serde_json::json!(BACKGROUND_OVERLAY_CUTOUT_ALTERNATIVE),
    );
    if let Some(parent_group) = parent_group {
        node.parent_group = Some(parent_group.to_owned());
    }
    node
}

fn rect_mixed_cutout_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    fill: [u8; 4],
    cutout: RectMixedCutout,
) -> BaselineVectorization {
    let element = rect_mixed_cutout_element(fill, &cutout);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}">{element}</svg>
"#,
    );
    BaselineVectorization {
        svg,
        path_count: 1,
        node_count: 4 + (cutout.cutouts.len() as u32 * 4),
        scene_graph: scene_graph(
            "editable_rect_mixed_cutout",
            vec![rect_mixed_cutout_scene_node("node_000", &cutout, None)],
        ),
    }
}

fn rect_mixed_cutout_element(fill: [u8; 4], cutout: &RectMixedCutout) -> String {
    format!(
        r#"<path d="{}" fill="{}" fill-rule="evenodd"/>"#,
        rect_mixed_cutout_path_data(cutout),
        rgba_to_css(fill),
    )
}

fn rect_mixed_cutout_path_data(cutout: &RectMixedCutout) -> String {
    let rect = cutout.rect;
    let mut path = format!(
        "M {} {} H {} V {} H {} Z",
        format_number(f64::from(rect.x)),
        format_number(f64::from(rect.y)),
        format_number(f64::from(rect.x + rect.width)),
        format_number(f64::from(rect.y + rect.height)),
        format_number(f64::from(rect.x)),
    );
    for hole in &cutout.cutouts {
        match hole {
            CutoutShape::Rectangle(rect) => {
                path.push_str(&format!(
                    " M {} {} H {} V {} H {} Z",
                    format_number(f64::from(rect.x)),
                    format_number(f64::from(rect.y)),
                    format_number(f64::from(rect.x + rect.width)),
                    format_number(f64::from(rect.y + rect.height)),
                    format_number(f64::from(rect.x)),
                ));
            }
            CutoutShape::Ellipse(ellipse) => {
                path.push_str(&format!(
                    " M {} {} A {} {} 0 1 0 {} {} A {} {} 0 1 0 {} {} Z",
                    format_number(ellipse.cx + ellipse.rx),
                    format_number(ellipse.cy),
                    format_number(ellipse.rx),
                    format_number(ellipse.ry),
                    format_number(ellipse.cx - ellipse.rx),
                    format_number(ellipse.cy),
                    format_number(ellipse.rx),
                    format_number(ellipse.ry),
                    format_number(ellipse.cx + ellipse.rx),
                    format_number(ellipse.cy),
                ));
            }
        }
    }
    path
}

fn rect_mixed_cutout_scene_node(
    node_id: &str,
    cutout: &RectMixedCutout,
    parent_group: Option<&str>,
) -> SceneNode {
    let rect = cutout.rect;
    let mut node = scene_node(node_id, "compound_path");
    node.metadata
        .insert("outer_shape".to_owned(), serde_json::json!("rectangle"));
    node.metadata
        .insert("negative_shape_hint".to_owned(), serde_json::json!("mixed"));
    node.metadata.insert(
        "cutout_count".to_owned(),
        serde_json::json!(cutout.cutouts.len()),
    );
    node.metadata.insert(
        "construction".to_owned(),
        serde_json::json!("compound_path_evenodd"),
    );
    node.metadata
        .insert("x".to_owned(), serde_json::json!(rect.x));
    node.metadata
        .insert("y".to_owned(), serde_json::json!(rect.y));
    node.metadata
        .insert("width".to_owned(), serde_json::json!(rect.width));
    node.metadata
        .insert("height".to_owned(), serde_json::json!(rect.height));
    let cutouts = cutout
        .cutouts
        .iter()
        .map(|hole| match hole {
            CutoutShape::Rectangle(rect) => serde_json::json!({
                "kind": "rectangle",
                "x": rect.x,
                "y": rect.y,
                "width": rect.width,
                "height": rect.height,
            }),
            CutoutShape::Ellipse(ellipse) => serde_json::json!({
                "kind": "ellipse",
                "cx": ellipse.cx,
                "cy": ellipse.cy,
                "rx": ellipse.rx,
                "ry": ellipse.ry,
            }),
        })
        .collect::<Vec<_>>();
    node.metadata
        .insert("cutouts".to_owned(), serde_json::json!(cutouts));
    node.metadata.insert(
        "rejected_alternative".to_owned(),
        serde_json::json!(BACKGROUND_OVERLAY_CUTOUT_ALTERNATIVE),
    );
    if let Some(parent_group) = parent_group {
        node.parent_group = Some(parent_group.to_owned());
    }
    node
}

fn ellipse_behind_rectangle_occlusion_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    occlusion: EllipseBehindRectOcclusion,
) -> BaselineVectorization {
    let ellipse = occlusion.ellipse;
    let rect = occlusion.occluder;
    let ellipse_element = ellipse_element(occlusion.ellipse_fill, ellipse);
    let rect_element = rect_element(occlusion.occluder_fill, rect);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}">{ellipse_element}{rect_element}</svg>
"#,
    );
    let is_circle = (ellipse.rx - ellipse.ry).abs() <= 0.001;
    let mut occluded_node = if is_circle {
        scene_node_with_metadata(
            "node_000",
            "circle",
            [
                ("cx", serde_json::json!(ellipse.cx)),
                ("cy", serde_json::json!(ellipse.cy)),
                ("r", serde_json::json!(ellipse.rx)),
            ],
        )
    } else {
        scene_node_with_metadata(
            "node_000",
            "ellipse",
            [
                ("cx", serde_json::json!(ellipse.cx)),
                ("cy", serde_json::json!(ellipse.cy)),
                ("rx", serde_json::json!(ellipse.rx)),
                ("ry", serde_json::json!(ellipse.ry)),
            ],
        )
    };
    occluded_node
        .metadata
        .insert("amodal".to_owned(), serde_json::json!(true));
    occluded_node.metadata.insert(
        "amodal_confidence".to_owned(),
        serde_json::json!(occlusion.confidence),
    );
    occluded_node
        .metadata
        .insert("occluded_by".to_owned(), serde_json::json!("node_001"));
    occluded_node
        .metadata
        .insert("layer_index".to_owned(), serde_json::json!(0));
    occluded_node
        .metadata
        .insert("z_order".to_owned(), serde_json::json!(0));
    occluded_node.metadata.insert(
        "construction".to_owned(),
        serde_json::json!(if is_circle {
            "amodal_full_circle"
        } else {
            "amodal_full_ellipse"
        }),
    );
    let scene_graph = scene_graph(
        if is_circle {
            "editable_occluded_circle_layers"
        } else {
            "editable_occluded_ellipse_layers"
        },
        vec![
            occluded_node,
            scene_node_with_metadata(
                "node_001",
                "rectangle",
                [
                    ("x", serde_json::json!(rect.x)),
                    ("y", serde_json::json!(rect.y)),
                    ("width", serde_json::json!(rect.width)),
                    ("height", serde_json::json!(rect.height)),
                    ("occludes", serde_json::json!(["node_000"])),
                    ("layer_index", serde_json::json!(1)),
                    ("z_order", serde_json::json!(1)),
                    ("construction", serde_json::json!("foreground_rectangle")),
                ],
            ),
        ],
    );
    BaselineVectorization {
        svg,
        path_count: 2,
        node_count: 8,
        scene_graph,
    }
}

fn rectangle_behind_ellipse_overlay_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    overlay: RectangleBehindEllipseOverlay,
) -> BaselineVectorization {
    let rect = overlay.base_rect;
    let ellipse = overlay.foreground_ellipse;
    let rect_element = rect_element(overlay.base_fill, rect);
    let ellipse_element = ellipse_element(overlay.foreground_fill, ellipse);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}">{rect_element}{ellipse_element}</svg>
"#,
    );
    let foreground_is_circle = circle_axis_mismatch(ellipse) <= 0.001;
    let scene_id = if foreground_is_circle {
        "editable_rectangle_with_foreground_circle_layer"
    } else {
        "editable_rectangle_with_foreground_ellipse_layer"
    };
    let foreground_node = if foreground_is_circle {
        scene_node_with_metadata(
            "node_001",
            "circle",
            [
                ("cx", serde_json::json!(ellipse.cx)),
                ("cy", serde_json::json!(ellipse.cy)),
                ("r", serde_json::json!(ellipse.rx)),
                ("occludes", serde_json::json!(["node_000"])),
                ("layer_index", serde_json::json!(1)),
                ("z_order", serde_json::json!(1)),
                ("construction", serde_json::json!("foreground_circle")),
            ],
        )
    } else {
        scene_node_with_metadata(
            "node_001",
            "ellipse",
            [
                ("cx", serde_json::json!(ellipse.cx)),
                ("cy", serde_json::json!(ellipse.cy)),
                ("rx", serde_json::json!(ellipse.rx)),
                ("ry", serde_json::json!(ellipse.ry)),
                ("occludes", serde_json::json!(["node_000"])),
                ("layer_index", serde_json::json!(1)),
                ("z_order", serde_json::json!(1)),
                ("construction", serde_json::json!("foreground_ellipse")),
            ],
        )
    };
    let scene_graph = scene_graph(
        scene_id,
        vec![
            scene_node_with_metadata(
                "node_000",
                "rectangle",
                [
                    ("x", serde_json::json!(rect.x)),
                    ("y", serde_json::json!(rect.y)),
                    ("width", serde_json::json!(rect.width)),
                    ("height", serde_json::json!(rect.height)),
                    ("amodal", serde_json::json!(true)),
                    ("amodal_confidence", serde_json::json!(overlay.confidence)),
                    ("occluded_by", serde_json::json!("node_001")),
                    ("layer_index", serde_json::json!(0)),
                    ("z_order", serde_json::json!(0)),
                    ("construction", serde_json::json!("amodal_full_rectangle")),
                    (
                        "rejected_alternative",
                        serde_json::json!("compound_cutout_base_region"),
                    ),
                ],
            ),
            foreground_node,
        ],
    );
    BaselineVectorization {
        svg,
        path_count: 2,
        node_count: 8,
        scene_graph,
    }
}

fn rectangle_behind_rectangle_overlay_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    overlay: RectangleBehindRectangleOverlay,
) -> BaselineVectorization {
    let base_rect = overlay.base_rect;
    let foreground_rect = overlay.foreground_rect;
    let base_element = rect_element(overlay.base_fill, base_rect);
    let foreground_element = rect_element(overlay.foreground_fill, foreground_rect);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}">{base_element}{foreground_element}</svg>
"#,
    );
    let scene_graph = scene_graph(
        "editable_rectangle_with_foreground_rectangle_layer",
        vec![
            scene_node_with_metadata(
                "node_000",
                "rectangle",
                [
                    ("x", serde_json::json!(base_rect.x)),
                    ("y", serde_json::json!(base_rect.y)),
                    ("width", serde_json::json!(base_rect.width)),
                    ("height", serde_json::json!(base_rect.height)),
                    ("amodal", serde_json::json!(true)),
                    ("amodal_confidence", serde_json::json!(overlay.confidence)),
                    ("occluded_by", serde_json::json!("node_001")),
                    ("layer_index", serde_json::json!(0)),
                    ("z_order", serde_json::json!(0)),
                    ("construction", serde_json::json!("amodal_full_rectangle")),
                    (
                        "rejected_alternative",
                        serde_json::json!("compound_rect_cutout_base_region"),
                    ),
                ],
            ),
            scene_node_with_metadata(
                "node_001",
                "rectangle",
                [
                    ("x", serde_json::json!(foreground_rect.x)),
                    ("y", serde_json::json!(foreground_rect.y)),
                    ("width", serde_json::json!(foreground_rect.width)),
                    ("height", serde_json::json!(foreground_rect.height)),
                    ("occludes", serde_json::json!(["node_000"])),
                    ("layer_index", serde_json::json!(1)),
                    ("z_order", serde_json::json!(1)),
                    ("construction", serde_json::json!("foreground_rectangle")),
                ],
            ),
        ],
    );
    BaselineVectorization {
        svg,
        path_count: 2,
        node_count: 8,
        scene_graph,
    }
}

fn ellipse_behind_ellipse_overlay_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    overlay: EllipseBehindEllipseOverlay,
) -> BaselineVectorization {
    let base = overlay.base_ellipse;
    let foreground = overlay.foreground_ellipse;
    let base_element = ellipse_element(overlay.base_fill, base);
    let foreground_element = ellipse_element(overlay.foreground_fill, foreground);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}">{base_element}{foreground_element}</svg>
"#,
    );
    let base_is_circle = circle_axis_mismatch(base) <= 0.001;
    let foreground_is_circle = circle_axis_mismatch(foreground) <= 0.001;
    let scene_id = match (base_is_circle, foreground_is_circle) {
        (true, true) => "editable_circle_with_foreground_circle_layer",
        (true, false) => "editable_circle_with_foreground_ellipse_layer",
        (false, true) => "editable_ellipse_with_foreground_circle_layer",
        (false, false) => "editable_ellipse_with_foreground_ellipse_layer",
    };
    let base_node = if base_is_circle {
        scene_node_with_metadata(
            "node_000",
            "circle",
            [
                ("cx", serde_json::json!(base.cx)),
                ("cy", serde_json::json!(base.cy)),
                ("r", serde_json::json!(base.rx)),
                ("amodal", serde_json::json!(true)),
                ("amodal_confidence", serde_json::json!(overlay.confidence)),
                ("occluded_by", serde_json::json!("node_001")),
                ("layer_index", serde_json::json!(0)),
                ("z_order", serde_json::json!(0)),
                ("construction", serde_json::json!("amodal_full_circle")),
                (
                    "rejected_alternative",
                    serde_json::json!("compound_ellipse_cutout_base_region"),
                ),
            ],
        )
    } else {
        scene_node_with_metadata(
            "node_000",
            "ellipse",
            [
                ("cx", serde_json::json!(base.cx)),
                ("cy", serde_json::json!(base.cy)),
                ("rx", serde_json::json!(base.rx)),
                ("ry", serde_json::json!(base.ry)),
                ("amodal", serde_json::json!(true)),
                ("amodal_confidence", serde_json::json!(overlay.confidence)),
                ("occluded_by", serde_json::json!("node_001")),
                ("layer_index", serde_json::json!(0)),
                ("z_order", serde_json::json!(0)),
                ("construction", serde_json::json!("amodal_full_ellipse")),
                (
                    "rejected_alternative",
                    serde_json::json!("compound_ellipse_cutout_base_region"),
                ),
            ],
        )
    };
    let foreground_node = if foreground_is_circle {
        scene_node_with_metadata(
            "node_001",
            "circle",
            [
                ("cx", serde_json::json!(foreground.cx)),
                ("cy", serde_json::json!(foreground.cy)),
                ("r", serde_json::json!(foreground.rx)),
                ("occludes", serde_json::json!(["node_000"])),
                ("layer_index", serde_json::json!(1)),
                ("z_order", serde_json::json!(1)),
                ("construction", serde_json::json!("foreground_circle")),
            ],
        )
    } else {
        scene_node_with_metadata(
            "node_001",
            "ellipse",
            [
                ("cx", serde_json::json!(foreground.cx)),
                ("cy", serde_json::json!(foreground.cy)),
                ("rx", serde_json::json!(foreground.rx)),
                ("ry", serde_json::json!(foreground.ry)),
                ("occludes", serde_json::json!(["node_000"])),
                ("layer_index", serde_json::json!(1)),
                ("z_order", serde_json::json!(1)),
                ("construction", serde_json::json!("foreground_ellipse")),
            ],
        )
    };
    BaselineVectorization {
        svg,
        path_count: 2,
        node_count: 8,
        scene_graph: scene_graph(scene_id, vec![base_node, foreground_node]),
    }
}

fn ellipse_behind_rectangle_overlay_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    overlay: EllipseBehindRectangleOverlay,
) -> BaselineVectorization {
    let base = overlay.base_ellipse;
    let foreground = overlay.foreground_rect;
    let base_element = ellipse_element(overlay.base_fill, base);
    let foreground_element = rect_element(overlay.foreground_fill, foreground);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}">{base_element}{foreground_element}</svg>
"#,
    );
    let base_is_circle = circle_axis_mismatch(base) <= 0.001;
    let base_node = if base_is_circle {
        scene_node_with_metadata(
            "node_000",
            "circle",
            [
                ("cx", serde_json::json!(base.cx)),
                ("cy", serde_json::json!(base.cy)),
                ("r", serde_json::json!(base.rx)),
                ("amodal", serde_json::json!(true)),
                ("amodal_confidence", serde_json::json!(overlay.confidence)),
                ("occluded_by", serde_json::json!("node_001")),
                ("layer_index", serde_json::json!(0)),
                ("z_order", serde_json::json!(0)),
                ("construction", serde_json::json!("amodal_full_circle")),
                (
                    "rejected_alternative",
                    serde_json::json!("compound_ellipse_cutout_base_region"),
                ),
            ],
        )
    } else {
        scene_node_with_metadata(
            "node_000",
            "ellipse",
            [
                ("cx", serde_json::json!(base.cx)),
                ("cy", serde_json::json!(base.cy)),
                ("rx", serde_json::json!(base.rx)),
                ("ry", serde_json::json!(base.ry)),
                ("amodal", serde_json::json!(true)),
                ("amodal_confidence", serde_json::json!(overlay.confidence)),
                ("occluded_by", serde_json::json!("node_001")),
                ("layer_index", serde_json::json!(0)),
                ("z_order", serde_json::json!(0)),
                ("construction", serde_json::json!("amodal_full_ellipse")),
                (
                    "rejected_alternative",
                    serde_json::json!("compound_ellipse_cutout_base_region"),
                ),
            ],
        )
    };
    let scene_id = if base_is_circle {
        "editable_circle_with_foreground_rectangle_layer"
    } else {
        "editable_ellipse_with_foreground_rectangle_layer"
    };
    let scene_graph = scene_graph(
        scene_id,
        vec![
            base_node,
            scene_node_with_metadata(
                "node_001",
                "rectangle",
                [
                    ("x", serde_json::json!(foreground.x)),
                    ("y", serde_json::json!(foreground.y)),
                    ("width", serde_json::json!(foreground.width)),
                    ("height", serde_json::json!(foreground.height)),
                    ("occludes", serde_json::json!(["node_000"])),
                    ("layer_index", serde_json::json!(1)),
                    ("z_order", serde_json::json!(1)),
                    ("construction", serde_json::json!("foreground_rectangle")),
                ],
            ),
        ],
    );
    BaselineVectorization {
        svg,
        path_count: 2,
        node_count: 8,
        scene_graph,
    }
}

fn ellipse_behind_polygon_overlay_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    overlay: EllipseBehindPolygonOverlay,
) -> BaselineVectorization {
    let base = overlay.base_ellipse;
    let foreground_polygon = overlay.foreground_polygon;
    let base_element = ellipse_element(overlay.base_fill, base);
    let foreground_element = polygon_element(overlay.foreground_fill, &foreground_polygon);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}">{base_element}{foreground_element}</svg>
"#,
    );
    let base_is_circle = circle_axis_mismatch(base) <= 0.001;
    let base_node = if base_is_circle {
        scene_node_with_metadata(
            "node_000",
            "circle",
            [
                ("cx", serde_json::json!(base.cx)),
                ("cy", serde_json::json!(base.cy)),
                ("r", serde_json::json!(base.rx)),
                ("amodal", serde_json::json!(true)),
                ("amodal_confidence", serde_json::json!(overlay.confidence)),
                ("occluded_by", serde_json::json!("node_001")),
                ("layer_index", serde_json::json!(0)),
                ("z_order", serde_json::json!(0)),
                ("construction", serde_json::json!("amodal_full_circle")),
                (
                    "rejected_alternative",
                    serde_json::json!("compound_ellipse_cutout_base_region"),
                ),
            ],
        )
    } else {
        scene_node_with_metadata(
            "node_000",
            "ellipse",
            [
                ("cx", serde_json::json!(base.cx)),
                ("cy", serde_json::json!(base.cy)),
                ("rx", serde_json::json!(base.rx)),
                ("ry", serde_json::json!(base.ry)),
                ("amodal", serde_json::json!(true)),
                ("amodal_confidence", serde_json::json!(overlay.confidence)),
                ("occluded_by", serde_json::json!("node_001")),
                ("layer_index", serde_json::json!(0)),
                ("z_order", serde_json::json!(0)),
                ("construction", serde_json::json!("amodal_full_ellipse")),
                (
                    "rejected_alternative",
                    serde_json::json!("compound_ellipse_cutout_base_region"),
                ),
            ],
        )
    };
    let point_metadata = foreground_polygon
        .iter()
        .map(|point| serde_json::json!({ "x": point.x, "y": point.y }))
        .collect::<Vec<_>>();
    let scene_id = if base_is_circle {
        "editable_circle_with_foreground_polygon_layer"
    } else {
        "editable_ellipse_with_foreground_polygon_layer"
    };
    let scene_graph = scene_graph(
        scene_id,
        vec![
            base_node,
            scene_node_with_metadata(
                "node_001",
                "polygon",
                [
                    ("points", serde_json::json!(point_metadata)),
                    ("point_count", serde_json::json!(foreground_polygon.len())),
                    ("occludes", serde_json::json!(["node_000"])),
                    ("layer_index", serde_json::json!(1)),
                    ("z_order", serde_json::json!(1)),
                    ("construction", serde_json::json!("foreground_polygon")),
                ],
            ),
        ],
    );
    BaselineVectorization {
        svg,
        path_count: 2,
        node_count: 4 + foreground_polygon.len() as u32,
        scene_graph,
    }
}

fn rectangle_behind_polygon_overlay_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    overlay: RectangleBehindPolygonOverlay,
) -> BaselineVectorization {
    let base_rect = overlay.base_rect;
    let foreground_polygon = overlay.foreground_polygon;
    let base_element = rect_element(overlay.base_fill, base_rect);
    let foreground_element = polygon_element(overlay.foreground_fill, &foreground_polygon);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}">{base_element}{foreground_element}</svg>
"#,
    );
    let point_metadata = foreground_polygon
        .iter()
        .map(|point| serde_json::json!({ "x": point.x, "y": point.y }))
        .collect::<Vec<_>>();
    let scene_graph = scene_graph(
        "editable_rectangle_with_foreground_polygon_layer",
        vec![
            scene_node_with_metadata(
                "node_000",
                "rectangle",
                [
                    ("x", serde_json::json!(base_rect.x)),
                    ("y", serde_json::json!(base_rect.y)),
                    ("width", serde_json::json!(base_rect.width)),
                    ("height", serde_json::json!(base_rect.height)),
                    ("amodal", serde_json::json!(true)),
                    ("amodal_confidence", serde_json::json!(overlay.confidence)),
                    ("occluded_by", serde_json::json!("node_001")),
                    ("layer_index", serde_json::json!(0)),
                    ("z_order", serde_json::json!(0)),
                    ("construction", serde_json::json!("amodal_full_rectangle")),
                    (
                        "rejected_alternative",
                        serde_json::json!("compound_polygon_cutout_base_region"),
                    ),
                ],
            ),
            scene_node_with_metadata(
                "node_001",
                "polygon",
                [
                    ("points", serde_json::json!(point_metadata)),
                    ("point_count", serde_json::json!(foreground_polygon.len())),
                    ("occludes", serde_json::json!(["node_000"])),
                    ("layer_index", serde_json::json!(1)),
                    ("z_order", serde_json::json!(1)),
                    ("construction", serde_json::json!("foreground_polygon")),
                ],
            ),
        ],
    );
    BaselineVectorization {
        svg,
        path_count: 2,
        node_count: 4 + foreground_polygon.len() as u32,
        scene_graph,
    }
}

fn polygon_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    fill: [u8; 4],
    points: &[Point],
) -> BaselineVectorization {
    let kind = if is_rotated_rectangle(points) {
        "rotated_rectangle"
    } else {
        "polygon"
    };
    let scene_id = if is_rotated_rectangle(points) {
        "editable_rotated_rectangle"
    } else {
        "editable_polygon"
    };
    named_polygon_vectorization(canvas_width, canvas_height, fill, points, kind, scene_id)
}

fn named_polygon_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    fill: [u8; 4],
    points: &[Point],
    kind: &str,
    scene_id: &str,
) -> BaselineVectorization {
    let point_data = points
        .iter()
        .map(|point| format!("{},{}", point.x, point.y))
        .collect::<Vec<_>>()
        .join(" ");
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}"><polygon points="{point_data}" fill="{}"/></svg>
"#,
        rgba_to_css(fill),
    );
    BaselineVectorization {
        svg,
        path_count: 1,
        node_count: points.len() as u32,
        scene_graph: scene_graph(scene_id, vec![scene_node("node_000", kind)]),
    }
}

fn is_rotated_rectangle(points: &[Point]) -> bool {
    if points.len() != 4 {
        return false;
    }

    (0..4).all(|index| {
        let previous = points[(index + 3) % 4];
        let corner = points[index];
        let next = points[(index + 1) % 4];
        let ux = f64::from(previous.x) - f64::from(corner.x);
        let uy = f64::from(previous.y) - f64::from(corner.y);
        let vx = f64::from(next.x) - f64::from(corner.x);
        let vy = f64::from(next.y) - f64::from(corner.y);
        let dot = ux * vx + uy * vy;
        let lengths = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt();
        lengths > 0.0 && (dot.abs() / lengths) <= 0.02
    })
}

fn scene_graph(scene_id: &str, nodes: Vec<SceneNode>) -> SceneGraph {
    scene_graph_with_groups(scene_id, nodes, vec![])
}

fn scene_graph_with_groups(
    scene_id: &str,
    nodes: Vec<SceneNode>,
    groups: Vec<SceneGroup>,
) -> SceneGraph {
    SceneGraph {
        schema_version: default_schema_version(),
        scene_id: scene_id.to_owned(),
        nodes,
        groups,
        metadata: Metadata::new(),
    }
}

fn scene_node(node_id: &str, kind: &str) -> SceneNode {
    scene_node_with_metadata(node_id, kind, [])
}

fn scene_node_in_group(node_id: &str, kind: &str, group_id: &str) -> SceneNode {
    let mut node = scene_node(node_id, kind);
    node.parent_group = Some(group_id.to_owned());
    node
}

fn scene_node_with_metadata<const N: usize>(
    node_id: &str,
    kind: &str,
    metadata: [(&str, serde_json::Value); N],
) -> SceneNode {
    SceneNode {
        node_id: node_id.to_owned(),
        kind: kind.to_owned(),
        parent_group: None,
        metadata: metadata
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    }
}

#[cfg(test)]
fn annotate_path_segment_mask_metadata(node: &mut SceneNode, mask: &[u8], width: u32, height: u32) {
    let Some(bounds) = mask_bounding_box(mask, width, height) else {
        return;
    };
    annotate_path_segment_bounds_metadata(node, bounds);
    node.metadata.insert(
        "segment_pixel_count".to_owned(),
        serde_json::json!(mask_foreground_pixel_count(mask)),
    );
}

fn annotate_path_segment_path_metadata(
    node: &mut SceneNode,
    path: &TracedPath,
    mask: &[u8],
    width: u32,
    height: u32,
) {
    annotate_path_segment_bounds_metadata(node, path.bounds);
    if let Some(color_family_bounds) = mask_bounding_box(mask, width, height) {
        node.metadata.insert(
            "color_family_bounds".to_owned(),
            serde_json::json!({
                "x": color_family_bounds.x,
                "y": color_family_bounds.y,
                "width": color_family_bounds.width,
                "height": color_family_bounds.height,
            }),
        );
        node.metadata.insert(
            "color_family_pixel_count".to_owned(),
            serde_json::json!(mask_foreground_pixel_count(mask)),
        );
    }
    node.metadata.insert(
        "segment_node_count".to_owned(),
        serde_json::json!(path.node_count),
    );
}

fn annotate_path_segment_bounds_metadata(node: &mut SceneNode, bounds: Rect) {
    node.metadata.insert(
        "segment_bounds".to_owned(),
        serde_json::json!({
            "x": bounds.x,
            "y": bounds.y,
            "width": bounds.width,
            "height": bounds.height,
        }),
    );
}

fn annotate_logo_path_segment_groups(
    nodes: &mut [SceneNode],
    groups: &mut Vec<SceneGroup>,
    width: u32,
    height: u32,
) {
    let child_indices = nodes
        .iter()
        .enumerate()
        .filter_map(|(index, node)| {
            (node.kind == "path"
                && node.parent_group.is_none()
                && node.metadata.contains_key("segment_bounds"))
            .then_some(index)
        })
        .collect::<Vec<_>>();
    if child_indices.len() < 2 {
        return;
    }

    let group_id = format!("group_{:03}", groups.len());
    let children = child_indices
        .iter()
        .map(|index| nodes[*index].node_id.clone())
        .collect::<Vec<_>>();
    let path_segment_count = children.len();
    for index in child_indices {
        nodes[index].parent_group = Some(group_id.clone());
    }

    let mut group = scene_group_with_metadata(
        &group_id,
        children,
        [
            ("relationship", serde_json::json!("logo_path_segments")),
            ("segment_kind", serde_json::json!("color_family_paths")),
            ("canvas_width", serde_json::json!(width)),
            ("canvas_height", serde_json::json!(height)),
            ("grouping_confidence", serde_json::json!(0.58)),
        ],
    );
    group.metadata.insert(
        "path_segment_count".to_owned(),
        serde_json::json!(path_segment_count),
    );
    group
        .metadata
        .insert("ocr_text".to_owned(), serde_json::Value::Null);
    groups.push(group);
}

#[derive(Debug, Clone)]
struct LogoPathCandidate {
    index: usize,
    bounds: Rect,
}

#[derive(Debug, Clone, Copy)]
enum LogoLayoutAxis {
    Horizontal,
    Vertical,
}

#[derive(Debug)]
struct LogoLayoutSplit {
    axis: LogoLayoutAxis,
    icon_indices: Vec<usize>,
    lettering_indices: Vec<usize>,
    normalized_gap: f64,
}

fn annotate_logo_semantic_candidate_groups(nodes: &[SceneNode], groups: &mut Vec<SceneGroup>) {
    let candidates = logo_path_candidates(nodes);
    if candidates.len() < 4 {
        return;
    }
    let Some(split) = best_logo_layout_split(&candidates) else {
        return;
    };
    if split.icon_indices.is_empty() || split.lettering_indices.len() < 2 {
        return;
    }

    let icon_group_id = format!("group_{:03}", groups.len());
    let icon_children = split
        .icon_indices
        .iter()
        .map(|index| nodes[*index].node_id.clone())
        .collect::<Vec<_>>();
    let mut icon_group = scene_group_with_metadata(
        &icon_group_id,
        icon_children,
        [
            ("relationship", serde_json::json!("icon_group")),
            ("grouping_confidence", serde_json::json!(0.62)),
            (
                "semantic_source",
                serde_json::json!("logo_layout_path_segments"),
            ),
            ("candidate_group", serde_json::json!(true)),
            ("ocr_text", serde_json::Value::Null),
        ],
    );
    annotate_logo_layout_group(
        &mut icon_group,
        "icon_candidate",
        split.axis,
        split.normalized_gap,
    );
    groups.push(icon_group);

    let lettering_group_id = format!("group_{:03}", groups.len());
    let lettering_children = split
        .lettering_indices
        .iter()
        .map(|index| nodes[*index].node_id.clone())
        .collect::<Vec<_>>();
    let mut lettering_group = scene_group_with_metadata(
        &lettering_group_id,
        lettering_children,
        [
            ("relationship", serde_json::json!("lettering_like_group")),
            (
                "lettering_group_kind",
                serde_json::json!("generated_logo_wordmark_candidate"),
            ),
            (
                "glyph_component_count",
                serde_json::json!(split.lettering_indices.len()),
            ),
            ("grouping_confidence", serde_json::json!(0.62)),
            (
                "semantic_source",
                serde_json::json!("logo_layout_path_segments"),
            ),
            ("candidate_group", serde_json::json!(true)),
            ("ocr_text", serde_json::Value::Null),
        ],
    );
    annotate_logo_layout_group(
        &mut lettering_group,
        "wordmark_candidate",
        split.axis,
        split.normalized_gap,
    );
    groups.push(lettering_group);
}

fn logo_path_candidates(nodes: &[SceneNode]) -> Vec<LogoPathCandidate> {
    nodes
        .iter()
        .enumerate()
        .filter_map(|(index, node)| {
            if node.kind != "path" {
                return None;
            }
            let bounds = scene_node_segment_bounds(node)?;
            let area = u64::from(bounds.width) * u64::from(bounds.height);
            (bounds.width >= 3 && bounds.height >= 3 && area >= 16)
                .then_some(LogoPathCandidate { index, bounds })
        })
        .collect()
}

fn scene_node_segment_bounds(node: &SceneNode) -> Option<Rect> {
    let bounds = node.metadata.get("segment_bounds")?;
    let x = bounds.get("x")?.as_u64()? as u32;
    let y = bounds.get("y")?.as_u64()? as u32;
    let width = bounds.get("width")?.as_u64()? as u32;
    let height = bounds.get("height")?.as_u64()? as u32;
    Some(Rect {
        x,
        y,
        width,
        height,
    })
}

fn best_logo_layout_split(candidates: &[LogoPathCandidate]) -> Option<LogoLayoutSplit> {
    let foreground = rect_union(candidates.iter().map(|candidate| candidate.bounds))?;
    let horizontal = horizontal_logo_layout_split(candidates, foreground);
    let vertical = vertical_logo_layout_split(candidates, foreground);
    match (horizontal, vertical) {
        (Some(left), Some(right)) => {
            if left.normalized_gap >= right.normalized_gap {
                Some(left)
            } else {
                Some(right)
            }
        }
        (Some(split), None) | (None, Some(split)) => Some(split),
        (None, None) => None,
    }
}

fn horizontal_logo_layout_split(
    candidates: &[LogoPathCandidate],
    foreground: Rect,
) -> Option<LogoLayoutSplit> {
    let mut ordered = candidates.to_vec();
    ordered.sort_by_key(|candidate| candidate.bounds.x);
    let min_gap = (f64::from(foreground.width) * 0.025).round().max(12.0) as i64;
    let mut best: Option<LogoLayoutSplit> = None;
    for split_at in 1..ordered.len() {
        let left = &ordered[..split_at];
        let right = &ordered[split_at..];
        let Some(left_bounds) = rect_union(left.iter().map(|candidate| candidate.bounds)) else {
            continue;
        };
        let Some(right_bounds) = rect_union(right.iter().map(|candidate| candidate.bounds)) else {
            continue;
        };
        let gap = i64::from(right_bounds.x) - i64::from(left_bounds.x + left_bounds.width);
        if gap < min_gap {
            continue;
        }
        if left_bounds.width > foreground.width.saturating_mul(45) / 100 {
            continue;
        }
        if right.len() < 2 || right_bounds.width < foreground.width.saturating_mul(35) / 100 {
            continue;
        }
        let normalized_gap = gap as f64 / f64::from(foreground.width.max(1));
        let split = LogoLayoutSplit {
            axis: LogoLayoutAxis::Horizontal,
            icon_indices: left.iter().map(|candidate| candidate.index).collect(),
            lettering_indices: right.iter().map(|candidate| candidate.index).collect(),
            normalized_gap,
        };
        if best
            .as_ref()
            .is_none_or(|existing| split.normalized_gap > existing.normalized_gap)
        {
            best = Some(split);
        }
    }
    best
}

fn vertical_logo_layout_split(
    candidates: &[LogoPathCandidate],
    foreground: Rect,
) -> Option<LogoLayoutSplit> {
    let mut ordered = candidates.to_vec();
    ordered.sort_by_key(|candidate| candidate.bounds.y);
    let min_gap = logo_layout_standard_gap(foreground.height);
    let relaxed_gap = logo_layout_relaxed_gap(foreground.height);
    let mut best: Option<LogoLayoutSplit> = None;
    for split_at in 1..ordered.len() {
        let top = &ordered[..split_at];
        let bottom = &ordered[split_at..];
        let Some(top_bounds) = rect_union(top.iter().map(|candidate| candidate.bounds)) else {
            continue;
        };
        let Some(bottom_bounds) = rect_union(bottom.iter().map(|candidate| candidate.bounds))
        else {
            continue;
        };
        let gap = i64::from(bottom_bounds.y) - i64::from(top_bounds.y + top_bounds.height);
        let standard_gap = gap >= min_gap;
        let tight_wordmark_gap = gap >= relaxed_gap
            && bottom.len() >= 4
            && bottom_bounds.width >= foreground.width.saturating_mul(55) / 100
            && bottom_bounds.height <= foreground.height.saturating_mul(35) / 100;
        if !standard_gap && !tight_wordmark_gap {
            continue;
        }
        if bottom.len() < 2 || bottom_bounds.width < foreground.width.saturating_mul(40) / 100 {
            continue;
        }
        if bottom_bounds.height > foreground.height.saturating_mul(45) / 100 {
            continue;
        }
        let normalized_gap = gap as f64 / f64::from(foreground.height.max(1));
        let split = LogoLayoutSplit {
            axis: LogoLayoutAxis::Vertical,
            icon_indices: top.iter().map(|candidate| candidate.index).collect(),
            lettering_indices: bottom.iter().map(|candidate| candidate.index).collect(),
            normalized_gap,
        };
        if best
            .as_ref()
            .is_none_or(|existing| split.normalized_gap > existing.normalized_gap)
        {
            best = Some(split);
        }
    }
    best
}

fn logo_layout_standard_gap(span: u32) -> i64 {
    (f64::from(span) * 0.025).round().max(12.0) as i64
}

fn logo_layout_relaxed_gap(span: u32) -> i64 {
    (f64::from(span) * 0.01).round().max(8.0) as i64
}

fn annotate_logo_layout_group(
    group: &mut SceneGroup,
    semantic_kind: &str,
    axis: LogoLayoutAxis,
    normalized_gap: f64,
) {
    group.metadata.insert(
        "logo_semantic_kind".to_owned(),
        serde_json::json!(semantic_kind),
    );
    group.metadata.insert(
        "layout_axis".to_owned(),
        serde_json::json!(match axis {
            LogoLayoutAxis::Horizontal => "horizontal",
            LogoLayoutAxis::Vertical => "vertical",
        }),
    );
    group.metadata.insert(
        "layout_gap_ratio".to_owned(),
        serde_json::json!(round_ratio(normalized_gap)),
    );
}

fn rect_union(rects: impl IntoIterator<Item = Rect>) -> Option<Rect> {
    let mut iter = rects.into_iter();
    let first = iter.next()?;
    let mut min_x = first.x;
    let mut min_y = first.y;
    let mut max_x = first.x + first.width;
    let mut max_y = first.y + first.height;
    for rect in iter {
        min_x = min_x.min(rect.x);
        min_y = min_y.min(rect.y);
        max_x = max_x.max(rect.x + rect.width);
        max_y = max_y.max(rect.y + rect.height);
    }
    Some(Rect {
        x: min_x,
        y: min_y,
        width: max_x - min_x,
        height: max_y - min_y,
    })
}

fn round_ratio(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

fn mask_bounding_box(mask: &[u8], width: u32, height: u32) -> Option<Rect> {
    debug_assert_eq!(mask.len(), (width * height) as usize);
    let mut min_x = width;
    let mut min_y = height;
    let mut max_x = 0;
    let mut max_y = 0;
    let mut any = false;

    for y in 0..height {
        for x in 0..width {
            if mask[(y * width + x) as usize] == 0 {
                continue;
            }
            any = true;
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x + 1);
            max_y = max_y.max(y + 1);
        }
    }

    any.then_some(Rect {
        x: min_x,
        y: min_y,
        width: max_x - min_x,
        height: max_y - min_y,
    })
}

fn mask_foreground_pixel_count(mask: &[u8]) -> usize {
    mask.iter().filter(|value| **value != 0).count()
}

fn scene_group_with_metadata<const N: usize>(
    group_id: &str,
    children: Vec<String>,
    metadata: [(&str, serde_json::Value); N],
) -> SceneGroup {
    SceneGroup {
        group_id: group_id.to_owned(),
        children,
        metadata: metadata
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    }
}

fn annotate_rectangle_repetition_group(group: &mut SceneGroup, rects: &[Rect]) {
    let Some(first_rect) = rects.first() else {
        return;
    };
    let Some(first_child) = group.children.first() else {
        return;
    };

    let uniform_size = rects
        .iter()
        .all(|rect| rect.width == first_rect.width && rect.height == first_rect.height);
    let spacing = rectangle_repetition_layout(rects);
    let instance_candidate = uniform_size && spacing.is_some() && rects.len() > 1;

    group.metadata.insert(
        "instance_candidate".to_owned(),
        serde_json::json!(instance_candidate),
    );
    group
        .metadata
        .insert("prototype_node".to_owned(), serde_json::json!(first_child));
    group
        .metadata
        .insert("instance_count".to_owned(), serde_json::json!(rects.len()));
    group
        .metadata
        .insert("uniform_size".to_owned(), serde_json::json!(uniform_size));

    annotate_repetition_spacing(group, spacing);
}

fn rectangle_component_group(group_id: &str, children: Vec<String>, rects: &[Rect]) -> SceneGroup {
    let mut group = if is_lettering_like_rectangle_group(rects) {
        let mut group = scene_group_with_metadata(
            group_id,
            children,
            [
                ("relationship", serde_json::json!("lettering_like_group")),
                ("glyph_component_count", serde_json::json!(rects.len())),
            ],
        );
        annotate_lettering_like_group(&mut group, rects);
        if is_segmented_logotype_rectangle_group(rects) {
            group.metadata.insert(
                "lettering_group_kind".to_owned(),
                serde_json::json!("segmented_logotype"),
            );
        }
        group
    } else {
        let mut group = scene_group_with_metadata(
            group_id,
            children,
            [
                ("relationship", serde_json::json!("same_color_repetition")),
                ("repeat_count", serde_json::json!(rects.len())),
            ],
        );
        annotate_rectangle_repetition_group(&mut group, rects);
        group
    };
    group.metadata.insert(
        "source_components".to_owned(),
        serde_json::json!("axis_aligned_rectangles"),
    );
    group
}

fn lettering_component_group(
    group_id: &str,
    children: Vec<String>,
    components: &[ComponentPrimitive],
) -> SceneGroup {
    let bounds = components
        .iter()
        .map(|component| component.bounds())
        .collect::<Vec<_>>();
    let counter_count = components
        .iter()
        .filter(|component| {
            matches!(
                component,
                ComponentPrimitive::RectCircleCutout(_)
                    | ComponentPrimitive::RectSingleRectCutout(_)
                    | ComponentPrimitive::RectRoundedRectCutout(_)
                    | ComponentPrimitive::RectPolygonCutout(_)
                    | ComponentPrimitive::RectCrossCutout(_)
                    | ComponentPrimitive::RectMixedCutout(_)
            )
        })
        .count();
    let polygon_counter_count = components
        .iter()
        .filter(|component| matches!(component, ComponentPrimitive::RectPolygonCutout(_)))
        .count();
    let star_counter_count = components
        .iter()
        .filter(|component| match component {
            ComponentPrimitive::RectPolygonCutout(cutout) => cutout.cutout.point_count == 10,
            _ => false,
        })
        .count();
    let mixed_counter_count = components
        .iter()
        .filter(|component| matches!(component, ComponentPrimitive::RectMixedCutout(_)))
        .count();
    let cross_counter_count = components
        .iter()
        .filter(|component| matches!(component, ComponentPrimitive::RectCrossCutout(_)))
        .count();
    let ellipse_counter_count = components
        .iter()
        .filter(|component| match component {
            ComponentPrimitive::RectCircleCutout(cutout) => {
                circle_axis_mismatch(cutout.circle) > 0.001
            }
            _ => false,
        })
        .count();
    let curved_component_count = components
        .iter()
        .filter(|component| {
            matches!(
                component,
                ComponentPrimitive::RoundedRect(_) | ComponentPrimitive::Ellipse(_)
            )
        })
        .count();
    let polygon_component_count = components
        .iter()
        .filter(|component| matches!(component, ComponentPrimitive::Polygon(_)))
        .count();
    let lobe_bridge_component_count = components
        .iter()
        .filter(|component| matches!(component, ComponentPrimitive::LobeBridge(_)))
        .count();
    let (baseline_component_count, accent_component_count) =
        lettering_baseline_and_accent_counts(&bounds);
    let diagonal_component_count = components
        .iter()
        .filter(|component| match component {
            ComponentPrimitive::Polygon(polygon) => polygon_has_diagonal_edge(*polygon),
            _ => false,
        })
        .count();
    let tapered_component_count = components
        .iter()
        .filter(|component| match component {
            ComponentPrimitive::Polygon(polygon) => polygon_is_tapered(*polygon),
            _ => false,
        })
        .count();
    let mut group = scene_group_with_metadata(
        group_id,
        children,
        [
            ("relationship", serde_json::json!("lettering_like_group")),
            ("glyph_component_count", serde_json::json!(components.len())),
            ("counter_count", serde_json::json!(counter_count)),
        ],
    );
    annotate_lettering_like_group(&mut group, &bounds);
    if accent_component_count > 0 {
        group.metadata.insert(
            "accent_component_count".to_owned(),
            serde_json::json!(accent_component_count),
        );
        group.metadata.insert(
            "baseline_component_count".to_owned(),
            serde_json::json!(baseline_component_count),
        );
        group.metadata.insert(
            "accented_baseline_group".to_owned(),
            serde_json::json!(true),
        );
    }
    if polygon_counter_count > 0 {
        group.metadata.insert(
            "polygon_counter_count".to_owned(),
            serde_json::json!(polygon_counter_count),
        );
    }
    if star_counter_count > 0 {
        group.metadata.insert(
            "star_counter_count".to_owned(),
            serde_json::json!(star_counter_count),
        );
    }
    if ellipse_counter_count > 0 {
        group.metadata.insert(
            "ellipse_counter_count".to_owned(),
            serde_json::json!(ellipse_counter_count),
        );
    }
    if mixed_counter_count > 0 {
        group.metadata.insert(
            "mixed_counter_count".to_owned(),
            serde_json::json!(mixed_counter_count),
        );
    }
    if cross_counter_count > 0 {
        group.metadata.insert(
            "cross_counter_count".to_owned(),
            serde_json::json!(cross_counter_count),
        );
    }
    if polygon_component_count > 0 {
        group.metadata.insert(
            "lettering_group_kind".to_owned(),
            serde_json::json!("mixed_component_logotype"),
        );
        group.metadata.insert(
            "polygon_component_count".to_owned(),
            serde_json::json!(polygon_component_count),
        );
        group.metadata.insert(
            "diagonal_component_count".to_owned(),
            serde_json::json!(diagonal_component_count),
        );
        group.metadata.insert(
            "tapered_component_count".to_owned(),
            serde_json::json!(tapered_component_count),
        );
        group.metadata.insert(
            "curved_component_count".to_owned(),
            serde_json::json!(curved_component_count),
        );
    } else if curved_component_count > 0 && counter_count > 0 {
        group.metadata.insert(
            "lettering_group_kind".to_owned(),
            serde_json::json!("curved_logotype"),
        );
        group.metadata.insert(
            "curved_component_count".to_owned(),
            serde_json::json!(curved_component_count),
        );
    }
    if lobe_bridge_component_count > 0 {
        group.metadata.insert(
            "lobe_bridge_component_count".to_owned(),
            serde_json::json!(lobe_bridge_component_count),
        );
        group.metadata.insert(
            "stroke_contrast_component_count".to_owned(),
            serde_json::json!(lobe_bridge_component_count),
        );
    }
    group.metadata.insert(
        "source_components".to_owned(),
        serde_json::json!(if polygon_component_count > 0 {
            "mixed_lettering_components"
        } else {
            "axis_aligned_lettering_components"
        }),
    );
    group
}

fn lettering_baseline_and_accent_counts(rects: &[Rect]) -> (usize, usize) {
    if rects.is_empty() {
        return (0, 0);
    }
    let Some(baseline) = dominant_component_baseline(rects) else {
        return (0, 0);
    };
    let baseline_count = rects
        .iter()
        .filter(|rect| (rect.y + rect.height).abs_diff(baseline) <= 4)
        .count();
    let accent_count = rects
        .iter()
        .filter(|rect| (rect.y + rect.height).abs_diff(baseline) > 4)
        .count();
    (baseline_count, accent_count)
}

fn circle_component_group(
    group_id: &str,
    children: Vec<String>,
    circles: &[Ellipse],
) -> SceneGroup {
    let mut group = scene_group_with_metadata(
        group_id,
        children,
        [
            ("relationship", serde_json::json!("same_color_repetition")),
            ("repeat_count", serde_json::json!(circles.len())),
        ],
    );
    annotate_circle_repetition_group(&mut group, circles);
    group.metadata.insert(
        "source_components".to_owned(),
        serde_json::json!("axis_aligned_circles"),
    );
    group
}

fn ellipse_component_group(
    group_id: &str,
    children: Vec<String>,
    ellipses: &[Ellipse],
) -> SceneGroup {
    let mut group = scene_group_with_metadata(
        group_id,
        children,
        [
            ("relationship", serde_json::json!("same_color_repetition")),
            ("repeat_count", serde_json::json!(ellipses.len())),
        ],
    );
    annotate_circle_repetition_group(&mut group, ellipses);
    group.metadata.insert(
        "source_components".to_owned(),
        serde_json::json!("axis_aligned_ellipses"),
    );
    group
}

fn annotate_lettering_like_group(group: &mut SceneGroup, rects: &[Rect]) {
    let ordered_all = rects_ordered_by_x(rects);
    let ordered = lettering_annotation_rects(&ordered_all);
    let Some(first_rect) = ordered.first() else {
        return;
    };
    let baseline_y = ordered
        .iter()
        .map(|rect| rect.y + rect.height)
        .max()
        .unwrap_or(first_rect.y + first_rect.height);
    let gaps = ordered
        .windows(2)
        .map(|pair| i64::from(pair[1].x) - i64::from(pair[0].x + pair[0].width))
        .collect::<Vec<_>>();
    let min_gap = gaps.iter().copied().min().unwrap_or(0);
    let max_gap = gaps.iter().copied().max().unwrap_or(0);
    let mut distinct_gaps = gaps.clone();
    distinct_gaps.sort_unstable();
    distinct_gaps.dedup();

    group
        .metadata
        .insert("baseline_y".to_owned(), serde_json::json!(baseline_y));
    group.metadata.insert(
        "baseline_aligned".to_owned(),
        serde_json::json!(rects_share_baseline(&ordered, 4)),
    );
    group
        .metadata
        .insert("min_gap".to_owned(), serde_json::json!(min_gap));
    group
        .metadata
        .insert("max_gap".to_owned(), serde_json::json!(max_gap));
    group
        .metadata
        .insert("gap_count".to_owned(), serde_json::json!(gaps.len()));
    group.metadata.insert(
        "gap_variation_count".to_owned(),
        serde_json::json!(distinct_gaps.len()),
    );
    group.metadata.insert(
        "nonuniform_spacing".to_owned(),
        serde_json::json!(distinct_gaps.len() > 1),
    );
    group
        .metadata
        .insert("grouping_confidence".to_owned(), serde_json::json!(0.72));
    group
        .metadata
        .insert("ocr_text".to_owned(), serde_json::Value::Null);
}

fn lettering_annotation_rects(rects: &[Rect]) -> Vec<Rect> {
    let Some(baseline) = dominant_component_baseline(rects) else {
        return rects.to_vec();
    };
    let baseline_rects = rects
        .iter()
        .copied()
        .filter(|rect| (rect.y + rect.height).abs_diff(baseline) <= 4)
        .collect::<Vec<_>>();
    if baseline_rects.len() >= 4 && baseline_rects.len() < rects.len() {
        rects_ordered_by_x(&baseline_rects)
    } else {
        rects.to_vec()
    }
}

fn dominant_component_baseline(rects: &[Rect]) -> Option<u32> {
    let mut baseline_counts = BTreeMap::<u32, usize>::new();
    for rect in rects {
        *baseline_counts.entry(rect.y + rect.height).or_default() += 1;
    }
    baseline_counts
        .into_iter()
        .max_by_key(|(baseline, count)| (*count, *baseline))
        .map(|(baseline, _count)| baseline)
}

fn is_lettering_like_rectangle_group(rects: &[Rect]) -> bool {
    if rects.len() < 4 {
        return false;
    }
    if is_segmented_logotype_rectangle_group(rects) {
        return true;
    }
    let ordered = rects_ordered_by_x(rects);
    if !rects_share_baseline(&ordered, 4) {
        return false;
    }
    if ordered.windows(2).any(|pair| pair[0].x >= pair[1].x) {
        return false;
    }

    let first = ordered[0];
    let uniform_size = ordered
        .iter()
        .all(|rect| rect.width == first.width && rect.height == first.height);
    let uniform_spacing = uniform_spacing(&ordered).is_some();
    !uniform_size || !uniform_spacing
}

fn is_segmented_logotype_rectangle_group(rects: &[Rect]) -> bool {
    if rects.len() < 8 {
        return false;
    }
    if rectangle_instance_exportable(rects) {
        return false;
    }

    let Some(bounds) = rects_bounding_box(rects) else {
        return false;
    };
    if bounds.width < bounds.height.saturating_mul(2) {
        return false;
    }

    let vertical_stems = rects
        .iter()
        .filter(|rect| {
            rect.height >= rect.width.saturating_mul(2) && rect.height >= bounds.height / 2
        })
        .count();
    let horizontal_bars = rects
        .iter()
        .filter(|rect| {
            rect.width >= rect.height.saturating_mul(2) && rect.width >= bounds.width / 18
        })
        .count();

    vertical_stems >= 3 && horizontal_bars >= 2
}

fn rects_bounding_box(rects: &[Rect]) -> Option<Rect> {
    let first = *rects.first()?;
    let (mut min_x, mut min_y) = (first.x, first.y);
    let (mut max_x, mut max_y) = (first.x + first.width, first.y + first.height);
    for rect in &rects[1..] {
        min_x = min_x.min(rect.x);
        min_y = min_y.min(rect.y);
        max_x = max_x.max(rect.x + rect.width);
        max_y = max_y.max(rect.y + rect.height);
    }
    Some(Rect {
        x: min_x,
        y: min_y,
        width: max_x - min_x,
        height: max_y - min_y,
    })
}

fn rects_ordered_by_x(rects: &[Rect]) -> Vec<Rect> {
    let mut ordered = rects.to_vec();
    ordered.sort_by_key(|rect| (rect.x, rect.y));
    ordered
}

fn rects_share_baseline(rects: &[Rect], tolerance: u32) -> bool {
    let Some(first) = rects.first() else {
        return false;
    };
    let baseline = first.y + first.height;
    rects
        .iter()
        .all(|rect| (rect.y + rect.height).abs_diff(baseline) <= tolerance)
}

fn annotate_circle_repetition_group(group: &mut SceneGroup, circles: &[Ellipse]) {
    let Some(first_circle) = circles.first() else {
        return;
    };
    let Some(first_child) = group.children.first() else {
        return;
    };

    let uniform_size = circles.iter().all(|circle| {
        (circle.rx - first_circle.rx).abs() <= 0.001 && (circle.ry - first_circle.ry).abs() <= 0.001
    });
    let spacing = ellipse_repetition_layout(circles);
    let instance_candidate = uniform_size && spacing.is_some() && circles.len() > 1;

    group.metadata.insert(
        "instance_candidate".to_owned(),
        serde_json::json!(instance_candidate),
    );
    group
        .metadata
        .insert("prototype_node".to_owned(), serde_json::json!(first_child));
    group.metadata.insert(
        "instance_count".to_owned(),
        serde_json::json!(circles.len()),
    );
    group
        .metadata
        .insert("uniform_size".to_owned(), serde_json::json!(uniform_size));

    annotate_repetition_spacing(group, spacing);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RepetitionSpacing {
    Linear {
        dx: i64,
        dy: i64,
    },
    Grid {
        columns: usize,
        rows: usize,
        dx: i64,
        dy: i64,
    },
}

impl RepetitionSpacing {
    fn kind(self) -> &'static str {
        match self {
            RepetitionSpacing::Linear { .. } => "linear",
            RepetitionSpacing::Grid { .. } => "grid",
        }
    }

    fn spacing_delta(self) -> (i64, i64) {
        match self {
            RepetitionSpacing::Linear { dx, dy } | RepetitionSpacing::Grid { dx, dy, .. } => {
                (dx, dy)
            }
        }
    }
}

fn annotate_repetition_spacing(group: &mut SceneGroup, spacing: Option<RepetitionSpacing>) {
    if let Some(spacing) = spacing {
        let (dx, dy) = spacing.spacing_delta();
        group
            .metadata
            .insert("uniform_spacing".to_owned(), serde_json::json!(true));
        group
            .metadata
            .insert("spacing_dx".to_owned(), serde_json::json!(dx));
        group
            .metadata
            .insert("spacing_dy".to_owned(), serde_json::json!(dy));
        group
            .metadata
            .insert("spacing_kind".to_owned(), serde_json::json!(spacing.kind()));
        if let RepetitionSpacing::Grid { columns, rows, .. } = spacing {
            group
                .metadata
                .insert("grid_columns".to_owned(), serde_json::json!(columns));
            group
                .metadata
                .insert("grid_rows".to_owned(), serde_json::json!(rows));
        }
    } else {
        group
            .metadata
            .insert("uniform_spacing".to_owned(), serde_json::json!(false));
    }
}

fn rectangle_repetition_layout(rects: &[Rect]) -> Option<RepetitionSpacing> {
    uniform_spacing(rects)
        .map(|(dx, dy)| RepetitionSpacing::Linear { dx, dy })
        .or_else(|| {
            let points = rects
                .iter()
                .map(|rect| (i64::from(rect.x), i64::from(rect.y)))
                .collect::<Vec<_>>();
            uniform_grid_spacing(&points)
        })
}

fn ellipse_repetition_layout(ellipses: &[Ellipse]) -> Option<RepetitionSpacing> {
    uniform_circle_spacing(ellipses)
        .map(|(dx, dy)| RepetitionSpacing::Linear { dx, dy })
        .or_else(|| {
            let points = ellipses
                .iter()
                .map(|ellipse| (ellipse.cx.round() as i64, ellipse.cy.round() as i64))
                .collect::<Vec<_>>();
            uniform_grid_spacing(&points)
        })
}

fn polygon_repetition_layout(polygons: &[Vec<Point>]) -> Option<RepetitionSpacing> {
    uniform_polygon_spacing(polygons)
        .map(|(dx, dy)| RepetitionSpacing::Linear { dx, dy })
        .or_else(|| {
            let points = polygon_origins(polygons)?
                .into_iter()
                .map(|(x, y)| (i64::from(x), i64::from(y)))
                .collect::<Vec<_>>();
            uniform_grid_spacing(&points)
        })
}

fn uniform_spacing(rects: &[Rect]) -> Option<(i64, i64)> {
    if rects.len() < 2 {
        return None;
    }

    let first = rects[0];
    let second = rects[1];
    let dx = i64::from(second.x) - i64::from(first.x);
    let dy = i64::from(second.y) - i64::from(first.y);

    rects
        .windows(2)
        .all(|pair| {
            i64::from(pair[1].x) - i64::from(pair[0].x) == dx
                && i64::from(pair[1].y) - i64::from(pair[0].y) == dy
        })
        .then_some((dx, dy))
}

fn uniform_grid_spacing(points: &[(i64, i64)]) -> Option<RepetitionSpacing> {
    if points.len() < 4 {
        return None;
    }

    let xs = sorted_unique_positions(points.iter().map(|(x, _)| *x));
    let ys = sorted_unique_positions(points.iter().map(|(_, y)| *y));
    if xs.len() < 2 || ys.len() < 2 || xs.len() * ys.len() != points.len() {
        return None;
    }

    let dx = uniform_position_delta(&xs)?;
    let dy = uniform_position_delta(&ys)?;
    let covers_grid = ys
        .iter()
        .all(|y| xs.iter().all(|x| points.contains(&(*x, *y))));
    covers_grid.then_some(RepetitionSpacing::Grid {
        columns: xs.len(),
        rows: ys.len(),
        dx,
        dy,
    })
}

fn sorted_unique_positions(values: impl Iterator<Item = i64>) -> Vec<i64> {
    let mut values = values.collect::<Vec<_>>();
    values.sort_unstable();
    values.dedup();
    values
}

fn uniform_position_delta(values: &[i64]) -> Option<i64> {
    if values.len() < 2 {
        return None;
    }

    let delta = values[1] - values[0];
    if delta <= 0 {
        return None;
    }
    values
        .windows(2)
        .all(|pair| pair[1] - pair[0] == delta)
        .then_some(delta)
}

fn uniform_circle_spacing(circles: &[Ellipse]) -> Option<(i64, i64)> {
    if circles.len() < 2 {
        return None;
    }

    let dx = (circles[1].cx - circles[0].cx).round() as i64;
    let dy = (circles[1].cy - circles[0].cy).round() as i64;

    circles
        .windows(2)
        .all(|pair| {
            (pair[1].cx - pair[0].cx - dx as f64).abs() <= 0.001
                && (pair[1].cy - pair[0].cy - dy as f64).abs() <= 0.001
        })
        .then_some((dx, dy))
}

fn detect_solid_axis_aligned_rectangle(mask: &[u8], width: u32, height: u32) -> Option<Rect> {
    let (rect, visible) = visible_bounding_rect(mask, width, height)?;

    if visible != u64::from(rect.width) * u64::from(rect.height) {
        return None;
    }

    Some(rect)
}

fn detect_axis_aligned_rectangle_components(
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<Vec<Rect>> {
    let components = mask_components(mask, width, height);
    if components.len() <= 1 {
        return None;
    }

    let mut rects = Vec::with_capacity(components.len());
    for (rect, visible) in components {
        if visible != u64::from(rect.width) * u64::from(rect.height) {
            return None;
        }
        rects.push(rect);
    }
    rects.sort_by_key(|rect| (rect.y, rect.x));
    Some(rects)
}

fn detect_axis_aligned_circle_components(
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<Vec<Ellipse>> {
    let components = mask_components(mask, width, height);
    if components.len() <= 1 {
        return None;
    }

    let mut circles = Vec::with_capacity(components.len());
    for (rect, _visible) in components {
        let component_mask = mask_for_rect(mask, width, height, rect);
        let circle = detect_solid_axis_aligned_ellipse(&component_mask, width, height)?;
        if (circle.rx - circle.ry).abs() > 0.001 {
            return None;
        }
        circles.push(circle);
    }
    circles.sort_by(|a, b| a.cy.total_cmp(&b.cy).then_with(|| a.cx.total_cmp(&b.cx)));
    Some(circles)
}

fn detect_axis_aligned_ellipse_components(
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<Vec<Ellipse>> {
    let components = mask_components(mask, width, height);
    if components.len() <= 1 {
        return None;
    }

    let mut ellipses = Vec::with_capacity(components.len());
    let mut has_non_circle = false;
    for (rect, _visible) in components {
        let component_mask = mask_for_rect(mask, width, height, rect);
        let ellipse = detect_solid_axis_aligned_ellipse(&component_mask, width, height)?;
        has_non_circle |= (ellipse.rx - ellipse.ry).abs() > 0.001;
        ellipses.push(ellipse);
    }
    if !has_non_circle {
        return None;
    }

    ellipses.sort_by(|a, b| a.cy.total_cmp(&b.cy).then_with(|| a.cx.total_cmp(&b.cx)));
    Some(ellipses)
}

fn detect_polygon_components(mask: &[u8], width: u32, height: u32) -> Option<Vec<Vec<Point>>> {
    let components = mask_components(mask, width, height);
    if components.len() <= 1 {
        return None;
    }

    let mut polygons = Vec::with_capacity(components.len());
    for (rect, _visible) in components {
        let component_mask = mask_for_rect(mask, width, height, rect);
        let polygon = detect_upright_triangle(&component_mask, width, height)
            .or_else(|| detect_upright_pentagon(&component_mask, width, height))
            .or_else(|| detect_upright_hexagon(&component_mask, width, height))
            .or_else(|| detect_upright_star(&component_mask, width, height))?;
        polygons.push(polygon);
    }

    polygons.sort_by_key(|polygon| {
        polygon_bounds(polygon)
            .map(|bounds| (bounds.y, bounds.x))
            .unwrap_or((u32::MAX, u32::MAX))
    });
    Some(polygons)
}

fn polygon_bounds(points: &[Point]) -> Option<Rect> {
    let first = points.first()?;
    let mut min_x = first.x;
    let mut max_x = first.x;
    let mut min_y = first.y;
    let mut max_y = first.y;
    for point in points.iter().skip(1) {
        min_x = min_x.min(point.x);
        max_x = max_x.max(point.x);
        min_y = min_y.min(point.y);
        max_y = max_y.max(point.y);
    }
    Some(Rect {
        x: min_x,
        y: min_y,
        width: max_x - min_x + 1,
        height: max_y - min_y + 1,
    })
}

fn polygons_share_relative_shape(polygons: &[Vec<Point>]) -> bool {
    let Some(first) = polygons.first() else {
        return false;
    };
    let Some(first_relative) = relative_polygon_points(first) else {
        return false;
    };
    polygons
        .iter()
        .all(|polygon| relative_polygon_points(polygon).as_ref() == Some(&first_relative))
}

fn relative_polygon_points(points: &[Point]) -> Option<Vec<Point>> {
    let bounds = polygon_bounds(points)?;
    Some(
        points
            .iter()
            .map(|point| Point {
                x: point.x - bounds.x,
                y: point.y - bounds.y,
            })
            .collect(),
    )
}

fn uniform_polygon_spacing(polygons: &[Vec<Point>]) -> Option<(i64, i64)> {
    if polygons.len() < 2 {
        return None;
    }

    let origins = polygon_origins(polygons)?;
    let first = origins[0];
    let second = origins[1];
    let dx = i64::from(second.0) - i64::from(first.0);
    let dy = i64::from(second.1) - i64::from(first.1);

    origins
        .windows(2)
        .all(|pair| {
            i64::from(pair[1].0) - i64::from(pair[0].0) == dx
                && i64::from(pair[1].1) - i64::from(pair[0].1) == dy
        })
        .then_some((dx, dy))
}

fn polygon_origins(polygons: &[Vec<Point>]) -> Option<Vec<(u32, u32)>> {
    polygons
        .iter()
        .map(|polygon| polygon_bounds(polygon).map(|bounds| (bounds.x, bounds.y)))
        .collect()
}

fn detect_lettering_component_primitives(
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<Vec<ComponentPrimitive>> {
    let mut primitives = detect_lettering_component_primitive_candidates(mask, width, height)?;
    primitives.sort_by_key(|component| {
        let rect = component.bounds();
        (rect.x, rect.y)
    });
    let bounds = primitives
        .iter()
        .map(|component| component.bounds())
        .collect::<Vec<_>>();
    if is_lettering_like_rectangle_group(&bounds) {
        return Some(primitives);
    }
    detect_accented_lettering_components(primitives)
}

fn detect_lettering_component_primitive_rows(
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<Vec<Vec<ComponentPrimitive>>> {
    let mut primitives = detect_lettering_component_primitive_candidates(mask, width, height)?;
    primitives.sort_by_key(|component| {
        let rect = component.bounds();
        (rect.y + rect.height, rect.x)
    });

    let mut rows: Vec<Vec<ComponentPrimitive>> = vec![];
    for primitive in primitives {
        let bounds = primitive.bounds();
        let baseline = bounds.y + bounds.height;
        if let Some(row) = rows.iter_mut().find(|row| {
            row.first()
                .map(|first| {
                    let first_bounds = first.bounds();
                    (first_bounds.y + first_bounds.height).abs_diff(baseline) <= 4
                })
                .unwrap_or(false)
        }) {
            row.push(primitive);
        } else {
            rows.push(vec![primitive]);
        }
    }

    if rows.len() < 2 {
        return None;
    }

    for row in &mut rows {
        row.sort_by_key(|component| {
            let rect = component.bounds();
            (rect.x, rect.y)
        });
        let bounds = row
            .iter()
            .map(|component| component.bounds())
            .collect::<Vec<_>>();
        if !is_lettering_like_rectangle_group(&bounds) || !row_has_expressive_component(row) {
            return None;
        }
    }

    Some(rows)
}

fn row_has_expressive_component(components: &[ComponentPrimitive]) -> bool {
    components.iter().any(|component| {
        matches!(
            component,
            ComponentPrimitive::RoundedRect(_)
                | ComponentPrimitive::Ellipse(_)
                | ComponentPrimitive::RectCircleCutout(_)
                | ComponentPrimitive::RectSingleRectCutout(_)
                | ComponentPrimitive::RectRoundedRectCutout(_)
                | ComponentPrimitive::RectCrossCutout(_)
                | ComponentPrimitive::RectMixedCutout(_)
                | ComponentPrimitive::LobeBridge(_)
                | ComponentPrimitive::Polygon(_)
        )
    })
}

fn detect_accented_lettering_components(
    mut primitives: Vec<ComponentPrimitive>,
) -> Option<Vec<ComponentPrimitive>> {
    if primitives.len() < 5 {
        return None;
    }
    primitives.sort_by_key(|component| {
        let rect = component.bounds();
        (rect.y + rect.height, rect.x)
    });

    let mut baseline_counts = BTreeMap::<u32, usize>::new();
    for component in &primitives {
        let rect = component.bounds();
        *baseline_counts.entry(rect.y + rect.height).or_default() += 1;
    }
    let baseline = baseline_counts
        .into_iter()
        .max_by_key(|(baseline, count)| (*count, *baseline))
        .map(|(baseline, _count)| baseline)?;

    let mut baseline_components = Vec::new();
    let mut accent_components = Vec::new();
    for component in &primitives {
        let rect = component.bounds();
        if (rect.y + rect.height).abs_diff(baseline) <= 4 {
            baseline_components.push(component.clone());
        } else {
            accent_components.push(component.clone());
        }
    }

    if baseline_components.len() < 4 || accent_components.is_empty() {
        return None;
    }

    let baseline_bounds = baseline_components
        .iter()
        .map(|component| component.bounds())
        .collect::<Vec<_>>();
    if !is_lettering_like_rectangle_group(&baseline_bounds)
        || !row_has_expressive_component(&baseline_components)
    {
        return None;
    }

    let baseline_box = rects_bounding_box(&baseline_bounds)?;
    let max_accent_height = baseline_box.height.saturating_mul(2) / 5;
    for accent in &accent_components {
        let rect = accent.bounds();
        if rect.y + rect.height >= baseline_box.y {
            return None;
        }
        if rect.height > max_accent_height || rect.width > baseline_box.height / 2 {
            return None;
        }
        let center_x = rect.x + rect.width / 2;
        let inside_horizontal_range =
            center_x >= baseline_box.x && center_x <= baseline_box.x + baseline_box.width;
        let near_enough_to_baseline = baseline_box.y.saturating_sub(rect.y + rect.height)
            <= baseline_box.height.saturating_mul(3) / 4;
        if !inside_horizontal_range || !near_enough_to_baseline {
            return None;
        }
        if !matches!(
            accent,
            ComponentPrimitive::Ellipse(_)
                | ComponentPrimitive::RoundedRect(_)
                | ComponentPrimitive::Rectangle(_)
                | ComponentPrimitive::RectSingleRectCutout(_)
                | ComponentPrimitive::RectRoundedRectCutout(_)
                | ComponentPrimitive::RectPolygonCutout(_)
                | ComponentPrimitive::RectCrossCutout(_)
                | ComponentPrimitive::RectMixedCutout(_)
                | ComponentPrimitive::LobeBridge(_)
                | ComponentPrimitive::Polygon(_)
        ) {
            return None;
        }
    }

    primitives.sort_by_key(|component| {
        let rect = component.bounds();
        (rect.x, rect.y)
    });
    Some(primitives)
}

fn detect_lettering_component_primitive_candidates(
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<Vec<ComponentPrimitive>> {
    let mut components = mask_components(mask, width, height);
    if components.len() < 4 {
        return None;
    }
    components.sort_by_key(|(rect, _)| (rect.x, rect.y));

    let mut primitives = Vec::with_capacity(components.len());
    let mut has_expressive_component = false;
    for (rect, visible) in components {
        if visible == u64::from(rect.width) * u64::from(rect.height) {
            primitives.push(ComponentPrimitive::Rectangle(rect));
            continue;
        }

        let component_mask = mask_for_rect(mask, width, height, rect);
        if let Some(rounded_rect) =
            detect_solid_axis_aligned_rounded_rect(&component_mask, width, height)
        {
            has_expressive_component = true;
            primitives.push(ComponentPrimitive::RoundedRect(rounded_rect));
            continue;
        }
        if let Some(ellipse) = detect_solid_axis_aligned_ellipse(&component_mask, width, height) {
            has_expressive_component = true;
            primitives.push(ComponentPrimitive::Ellipse(ellipse));
            continue;
        }
        if let Some(polygon) = detect_lettering_polygon_component(&component_mask, width, height) {
            has_expressive_component = true;
            primitives.push(ComponentPrimitive::Polygon(polygon));
            continue;
        }
        if let Some(lobe_bridge) = detect_lobe_bridge_component(&component_mask, width, height) {
            has_expressive_component = true;
            primitives.push(ComponentPrimitive::LobeBridge(lobe_bridge));
            continue;
        }
        if let Some(cutout) = detect_rect_with_cross_cutout(&component_mask, width, height) {
            has_expressive_component = true;
            primitives.push(ComponentPrimitive::RectCrossCutout(cutout));
            continue;
        }
        if let Some(cutout) = detect_rect_with_circle_cutout(&component_mask, width, height) {
            has_expressive_component = true;
            primitives.push(ComponentPrimitive::RectCircleCutout(cutout));
            continue;
        }
        if let Some(cutout) = detect_rect_with_rect_cutout(&component_mask, width, height)
            .and_then(rect_single_rect_cutout_from_rect_rect)
        {
            has_expressive_component = true;
            primitives.push(ComponentPrimitive::RectSingleRectCutout(cutout));
            continue;
        }
        if let Some(cutout) =
            detect_rect_with_rounded_rect_cutout_from_binary_mask(&component_mask, width, height)
        {
            has_expressive_component = true;
            primitives.push(ComponentPrimitive::RectRoundedRectCutout(cutout));
            continue;
        }
        if let Some(cutout) = detect_rect_with_polygon_cutout(&component_mask, width, height) {
            has_expressive_component = true;
            primitives.push(ComponentPrimitive::RectPolygonCutout(cutout));
            continue;
        }
        if let Some(cutout) = detect_rect_with_mixed_cutouts(&component_mask, width, height) {
            has_expressive_component = true;
            primitives.push(ComponentPrimitive::RectMixedCutout(cutout));
            continue;
        }
        return None;
    }

    if !has_expressive_component {
        return None;
    }

    Some(primitives)
}

fn detect_lettering_polygon_component(
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<PolygonPrimitive> {
    let points = detect_upright_triangle(mask, width, height)
        .or_else(|| detect_upright_pentagon(mask, width, height))
        .or_else(|| detect_upright_hexagon(mask, width, height))
        .or_else(|| detect_upright_star(mask, width, height))
        .or_else(|| detect_simple_polygon(mask, width, height, 6))
        .or_else(|| detect_small_diamond_polygon(mask, width, height))?;
    polygon_primitive_from_points(&points)
}

fn detect_lobe_bridge_component(mask: &[u8], width: u32, height: u32) -> Option<LobeBridge> {
    let (bounds, visible) = visible_bounding_rect(mask, width, height)?;
    if bounds.width < 48 || bounds.height < 24 {
        return None;
    }
    if mask_components(mask, width, height).len() != 1 {
        return None;
    }

    let fill_ratio = visible as f64 / f64::from(bounds.width * bounds.height);
    if !(0.40..=0.82).contains(&fill_ratio) {
        return None;
    }

    let column_counts = (bounds.x..(bounds.x + bounds.width))
        .map(|x| {
            (
                x,
                (bounds.y..(bounds.y + bounds.height))
                    .filter(|&y| is_on(mask, width, height, x, y))
                    .count() as u32,
            )
        })
        .collect::<Vec<_>>();
    let max_column = column_counts
        .iter()
        .map(|(_, count)| *count)
        .max()
        .unwrap_or_default();
    if max_column < bounds.height.saturating_mul(7) / 10 {
        return None;
    }

    let center_start = bounds.x + bounds.width / 3;
    let center_end = bounds.x + (bounds.width * 2) / 3;
    let bridge_min = (f64::from(max_column) * 0.18).ceil() as u32;
    let bridge_max = (f64::from(max_column) * 0.42).floor() as u32;
    let bridge_candidates = column_counts
        .iter()
        .filter_map(|(x, count)| {
            (*x >= center_start && *x < center_end && *count >= bridge_min && *count <= bridge_max)
                .then_some(*x)
        })
        .collect::<Vec<_>>();
    let (bridge_x, bridge_end) = longest_contiguous_run(&bridge_candidates)?;
    let bridge_width = bridge_end - bridge_x;
    if bridge_width < 6 || bridge_width > bounds.width / 2 {
        return None;
    }

    let bridge_rows = (bounds.y..(bounds.y + bounds.height))
        .filter(|&y| {
            let row_visible = (bridge_x..bridge_end)
                .filter(|&x| is_on(mask, width, height, x, y))
                .count() as u32;
            row_visible.saturating_mul(2) >= bridge_width
        })
        .collect::<Vec<_>>();
    let (bridge_y, bridge_bottom) = contiguous_span(&bridge_rows)?;
    let bridge_height = bridge_bottom - bridge_y;
    if bridge_height < 6 || bridge_height >= bounds.height.saturating_mul(2) / 3 {
        return None;
    }

    let left_width = bridge_x.saturating_sub(bounds.x);
    let right_width = bounds.x + bounds.width - bridge_end;
    let min_lobe_width = bounds.height.saturating_mul(45) / 100;
    if left_width < min_lobe_width || right_width < min_lobe_width {
        return None;
    }

    let center_y = f64::from(bounds.y) + f64::from(bounds.height) / 2.0;
    let lobe_bridge = LobeBridge {
        bounds,
        left: Ellipse {
            cx: f64::from(bounds.x) + f64::from(left_width) / 2.0,
            cy: center_y,
            rx: f64::from(left_width) / 2.0,
            ry: f64::from(bounds.height) / 2.0,
        },
        bridge: Rect {
            x: bridge_x,
            y: bridge_y,
            width: bridge_width,
            height: bridge_height,
        },
        right: Ellipse {
            cx: f64::from(bridge_end) + f64::from(right_width) / 2.0,
            cy: center_y,
            rx: f64::from(right_width) / 2.0,
            ry: f64::from(bounds.height) / 2.0,
        },
    };

    lobe_bridge_matches_mask(mask, width, height, lobe_bridge).then_some(lobe_bridge)
}

fn longest_contiguous_run(values: &[u32]) -> Option<(u32, u32)> {
    let mut best: Option<(u32, u32)> = None;
    let mut start = *values.first()?;
    let mut previous = start;
    for &value in values.iter().skip(1) {
        if value == previous + 1 {
            previous = value;
            continue;
        }
        if best
            .map(|(best_start, best_end)| previous + 1 - start > best_end - best_start)
            .unwrap_or(true)
        {
            best = Some((start, previous + 1));
        }
        start = value;
        previous = value;
    }
    if best
        .map(|(best_start, best_end)| previous + 1 - start > best_end - best_start)
        .unwrap_or(true)
    {
        best = Some((start, previous + 1));
    }
    best
}

fn lobe_bridge_matches_mask(mask: &[u8], width: u32, height: u32, lobe_bridge: LobeBridge) -> bool {
    let mut mismatches = 0_u64;
    let mut union = 0_u64;
    for y in lobe_bridge.bounds.y..(lobe_bridge.bounds.y + lobe_bridge.bounds.height) {
        for x in lobe_bridge.bounds.x..(lobe_bridge.bounds.x + lobe_bridge.bounds.width) {
            let actual = is_on(mask, width, height, x, y);
            let expected = point_inside_ellipse(x, y, lobe_bridge.left, 0.08)
                || point_in_rect(x, y, lobe_bridge.bridge)
                || point_inside_ellipse(x, y, lobe_bridge.right, 0.08);
            if actual || expected {
                union += 1;
            }
            if actual != expected {
                mismatches += 1;
            }
        }
    }

    union > 0 && mismatches as f64 / union as f64 <= 0.13
}

fn detect_small_diamond_polygon(mask: &[u8], width: u32, height: u32) -> Option<Vec<Point>> {
    let (rect, visible) = visible_bounding_rect(mask, width, height)?;
    if rect.width < 6 || rect.height < 6 || rect.width > 32 || rect.height > 32 {
        return None;
    }

    let aspect = f64::from(rect.width) / f64::from(rect.height);
    let fill_ratio = visible as f64 / (f64::from(rect.width) * f64::from(rect.height));
    if !(0.50..=1.65).contains(&aspect) || !(0.35..=0.68).contains(&fill_ratio) {
        return None;
    }

    let left = f64::from(rect.x);
    let top = f64::from(rect.y);
    let right = f64::from(rect.x + rect.width - 1);
    let bottom = f64::from(rect.y + rect.height - 1);
    let center_x = (left + right) / 2.0;
    let center_y = (top + bottom) / 2.0;
    let points = vec![
        point_from_f64(center_x, top),
        point_from_f64(right, center_y),
        point_from_f64(center_x, bottom),
        point_from_f64(left, center_y),
    ];

    if polygon_matches_mask(mask, width, height, &points, 0.75, 0.08) {
        Some(points)
    } else {
        None
    }
}

fn polygon_primitive_from_points(points: &[Point]) -> Option<PolygonPrimitive> {
    if points.is_empty() || points.len() > 10 {
        return None;
    }
    let bounds = polygon_bounds(points)?;
    let mut polygon_points = [Point { x: 0, y: 0 }; 10];
    polygon_points[..points.len()].copy_from_slice(points);
    Some(PolygonPrimitive {
        bounds,
        points: polygon_points,
        point_count: points.len(),
    })
}

fn polygon_has_diagonal_edge(polygon: PolygonPrimitive) -> bool {
    let points = polygon.points();
    points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .take(points.len())
        .any(|(start, end)| start.x != end.x && start.y != end.y)
}

fn polygon_is_tapered(polygon: PolygonPrimitive) -> bool {
    let mut horizontal_widths = polygon
        .points()
        .iter()
        .zip(polygon.points().iter().cycle().skip(1))
        .take(polygon.point_count)
        .filter_map(|(start, end)| {
            (start.y.abs_diff(end.y) <= 1 && start.x.abs_diff(end.x) >= 4)
                .then_some(start.x.abs_diff(end.x))
        })
        .collect::<Vec<_>>();
    if horizontal_widths.len() < 2 {
        return false;
    }
    horizontal_widths.sort_unstable();
    let min_width = horizontal_widths[0];
    let max_width = *horizontal_widths.last().unwrap_or(&min_width);
    max_width >= min_width + 10 && max_width.saturating_mul(3) >= min_width.saturating_mul(4)
}

fn mask_for_rect(mask: &[u8], width: u32, height: u32, rect: Rect) -> Vec<u8> {
    let mut component = vec![0; mask.len()];
    for y in rect.y..(rect.y + rect.height) {
        for x in rect.x..(rect.x + rect.width) {
            let index = (y * width + x) as usize;
            component[index] = mask[index];
        }
    }
    debug_assert_eq!(component.len(), (width * height) as usize);
    component
}

fn mask_components(mask: &[u8], width: u32, height: u32) -> Vec<(Rect, u64)> {
    let width_usize = width as usize;
    let height_usize = height as usize;
    let mut visited = vec![false; width_usize * height_usize];
    let mut components = vec![];

    for y in 0..height_usize {
        for x in 0..width_usize {
            let start = y * width_usize + x;
            if visited[start] || !is_on(mask, width, height, x as u32, y as u32) {
                continue;
            }

            let mut queue = std::collections::VecDeque::new();
            let mut min_x = x as u32;
            let mut max_x = x as u32;
            let mut min_y = y as u32;
            let mut max_y = y as u32;
            let mut visible = 0_u64;
            visited[start] = true;
            queue.push_back((x, y));

            while let Some((cx, cy)) = queue.pop_front() {
                visible += 1;
                min_x = min_x.min(cx as u32);
                max_x = max_x.max(cx as u32);
                min_y = min_y.min(cy as u32);
                max_y = max_y.max(cy as u32);

                let neighbors = [
                    cx.checked_sub(1).map(|nx| (nx, cy)),
                    (cx + 1 < width_usize).then_some((cx + 1, cy)),
                    cy.checked_sub(1).map(|ny| (cx, ny)),
                    (cy + 1 < height_usize).then_some((cx, cy + 1)),
                ];

                for (nx, ny) in neighbors.into_iter().flatten() {
                    let index = ny * width_usize + nx;
                    if !visited[index] && is_on(mask, width, height, nx as u32, ny as u32) {
                        visited[index] = true;
                        queue.push_back((nx, ny));
                    }
                }
            }

            components.push((
                Rect {
                    x: min_x,
                    y: min_y,
                    width: max_x - min_x + 1,
                    height: max_y - min_y + 1,
                },
                visible,
            ));
        }
    }

    components
}

fn detect_solid_axis_aligned_rounded_rect(
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<RoundedRect> {
    let (rect, visible) = visible_bounding_rect(mask, width, height)?;
    if rect.width < 8 || rect.height < 8 {
        return None;
    }

    let full_area = f64::from(rect.width) * f64::from(rect.height);
    let missing_area = full_area - visible as f64;
    if missing_area <= 0.0 {
        return None;
    }
    let radius = (missing_area / (4.0 - std::f64::consts::PI)).sqrt();
    let radius = radius.min(f64::from(rect.width.min(rect.height)) / 2.0);
    if radius < 2.0 {
        return None;
    }
    let rx = radius;
    let ry = radius;

    let rounded_rect = RoundedRect { rect, rx, ry };
    let mut mismatches = 0_u64;
    let mut union = 0_u64;
    for y in rect.y..(rect.y + rect.height) {
        for x in rect.x..(rect.x + rect.width) {
            let actual = is_on(mask, width, height, x, y);
            let expected = point_inside_rounded_rect(x, y, rounded_rect, 0.08);
            if actual || expected {
                union += 1;
            }
            if actual != expected {
                mismatches += 1;
            }
        }
    }

    if union == 0 {
        return None;
    }

    let mismatch_ratio = mismatches as f64 / union as f64;
    let fill_ratio = visible as f64 / (f64::from(rect.width) * f64::from(rect.height));
    let short_axis = rect.width.min(rect.height);
    let long_axis = rect.width.max(rect.height);
    let is_small_capsule = short_axis <= 24
        && long_axis >= short_axis.saturating_mul(2)
        && mismatch_ratio <= 0.08
        && fill_ratio >= 0.82;
    if (mismatch_ratio <= 0.04 && fill_ratio >= 0.85) || is_small_capsule {
        Some(rounded_rect)
    } else {
        None
    }
}

fn axis_aligned_stroke_from_rounded_rect(rounded_rect: RoundedRect) -> Option<LineStroke> {
    let rect = rounded_rect.rect;
    let width = f64::from(rect.width);
    let height = f64::from(rect.height);
    let center_x = f64::from(rect.x) + width / 2.0;
    let center_y = f64::from(rect.y) + height / 2.0;

    if width >= height * 4.0 && rounded_rect.rx >= height * 0.4 {
        let radius = height / 2.0;
        return Some(LineStroke {
            x1: f64::from(rect.x) + radius,
            y1: center_y,
            x2: f64::from(rect.x) + width - radius,
            y2: center_y,
            width: height,
            linecap: StrokeLineCap::Round,
        });
    }

    if height >= width * 4.0 && rounded_rect.ry >= width * 0.4 {
        let radius = width / 2.0;
        return Some(LineStroke {
            x1: center_x,
            y1: f64::from(rect.y) + radius,
            x2: center_x,
            y2: f64::from(rect.y) + height - radius,
            width,
            linecap: StrokeLineCap::Round,
        });
    }

    None
}

fn axis_aligned_butt_cap_stroke_from_rect(rect: Rect) -> Option<LineStroke> {
    let width = f64::from(rect.width);
    let height = f64::from(rect.height);
    let center_x = f64::from(rect.x) + width / 2.0;
    let center_y = f64::from(rect.y) + height / 2.0;

    if width >= height * 6.0 {
        return Some(LineStroke {
            x1: f64::from(rect.x),
            y1: center_y,
            x2: f64::from(rect.x) + width,
            y2: center_y,
            width: height,
            linecap: StrokeLineCap::Butt,
        });
    }

    if height >= width * 6.0 {
        return Some(LineStroke {
            x1: center_x,
            y1: f64::from(rect.y),
            x2: center_x,
            y2: f64::from(rect.y) + height,
            width,
            linecap: StrokeLineCap::Butt,
        });
    }

    None
}

fn detect_diagonal_butt_cap_stroke(mask: &[u8], width: u32, height: u32) -> Option<LineStroke> {
    let (rect, visible) = visible_bounding_rect(mask, width, height)?;
    if rect.width < 96 || rect.height < 96 {
        return None;
    }

    let rect_width = f64::from(rect.width);
    let rect_height = f64::from(rect.height);
    let aspect = rect_width / rect_height;
    if !(0.85..=1.15).contains(&aspect) {
        return None;
    }

    let fill_ratio = visible as f64 / (rect_width * rect_height);
    if !(0.15..=0.25).contains(&fill_ratio) {
        return None;
    }

    let stroke_width = estimate_diagonal_butt_cap_stroke_width(rect_width, rect_height, visible)?;
    if stroke_width < 8.0 || stroke_width > rect_width.min(rect_height) * 0.35 {
        return None;
    }

    let half_axis = stroke_width / (2.0 * std::f64::consts::SQRT_2);
    let left = f64::from(rect.x);
    let right = f64::from(rect.x) + rect_width;
    let top = f64::from(rect.y);
    let bottom = f64::from(rect.y) + rect_height;
    let mut best: Option<(LineStroke, f64)> = None;

    for ((x1, y1), (x2, y2)) in [
        (
            (left + half_axis, bottom - half_axis),
            (right - half_axis, top + half_axis),
        ),
        (
            (left + half_axis, top + half_axis),
            (right - half_axis, bottom - half_axis),
        ),
    ] {
        if x2 <= x1 {
            continue;
        }
        let stroke = LineStroke {
            x1,
            y1,
            x2,
            y2,
            width: stroke_width,
            linecap: StrokeLineCap::Butt,
        };
        let mismatch = line_stroke_mismatch_ratio(mask, width, height, rect, stroke);
        let is_better = match best {
            Some((_, best_mismatch)) => mismatch < best_mismatch,
            None => true,
        };
        if is_better {
            best = Some((stroke, mismatch));
        }
    }

    best.and_then(|(stroke, mismatch)| {
        if mismatch <= 0.075 {
            Some(stroke)
        } else {
            None
        }
    })
}

fn detect_diagonal_round_cap_stroke(mask: &[u8], width: u32, height: u32) -> Option<LineStroke> {
    let (rect, visible) = visible_bounding_rect(mask, width, height)?;
    if rect.width < 96 || rect.height < 96 {
        return None;
    }

    let rect_width = f64::from(rect.width);
    let rect_height = f64::from(rect.height);
    let aspect = rect_width / rect_height;
    if !(0.85..=1.15).contains(&aspect) {
        return None;
    }

    let fill_ratio = visible as f64 / (rect_width * rect_height);
    if !(0.12..=0.26).contains(&fill_ratio) {
        return None;
    }

    let stroke_width = estimate_diagonal_round_cap_stroke_width(rect_width, rect_height, visible)?;
    if stroke_width < 8.0 || stroke_width > rect_width.min(rect_height) * 0.35 {
        return None;
    }

    let radius = stroke_width / 2.0;
    let x_min = f64::from(rect.x) + radius;
    let x_max = f64::from(rect.x) + rect_width - radius;
    let y_min = f64::from(rect.y) + radius;
    let y_max = f64::from(rect.y) + rect_height - radius;
    if x_max <= x_min || y_max <= y_min {
        return None;
    }

    let mut best: Option<(LineStroke, f64)> = None;

    for ((x1, y1), (x2, y2)) in [
        ((x_min, y_max), (x_max, y_min)),
        ((x_min, y_min), (x_max, y_max)),
    ] {
        let stroke = LineStroke {
            x1,
            y1,
            x2,
            y2,
            width: stroke_width,
            linecap: StrokeLineCap::Round,
        };
        let mismatch = line_stroke_mismatch_ratio(mask, width, height, rect, stroke);
        let is_better = match best {
            Some((_, best_mismatch)) => mismatch < best_mismatch,
            None => true,
        };
        if is_better {
            best = Some((stroke, mismatch));
        }
    }

    best.and_then(|(stroke, mismatch)| {
        if mismatch <= 0.085 {
            Some(stroke)
        } else {
            None
        }
    })
}

fn detect_arc_round_cap_stroke(mask: &[u8], width: u32, height: u32) -> Option<ArcStroke> {
    detect_quarter_arc_round_cap_stroke(mask, width, height)
        .or_else(|| detect_semicircle_arc_round_cap_stroke(mask, width, height))
}

fn detect_semicircle_arc_round_cap_stroke(
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<ArcStroke> {
    let (rect, visible) = visible_bounding_rect(mask, width, height)?;
    if rect.width < 48 || rect.height < 48 {
        return None;
    }

    let rect_width = f64::from(rect.width);
    let rect_height = f64::from(rect.height);
    let visible_ratio = visible as f64 / (rect_width * rect_height);
    if !(0.22..=0.42).contains(&visible_ratio) {
        return None;
    }

    let mut best: Option<(ArcStroke, f64)> = None;

    if rect_width > rect_height {
        let stroke_width = 2.0 * rect_height - rect_width;
        if stroke_width >= 8.0 && stroke_width <= rect_height * 0.45 {
            let radius = (rect_width - stroke_width) / 2.0;
            if radius >= 24.0 && radius > stroke_width {
                let cx = f64::from(rect.x) + rect_width / 2.0;
                for direction in [ArcStrokeDirection::Upper, ArcStrokeDirection::Lower] {
                    let cy = match direction {
                        ArcStrokeDirection::Upper => {
                            f64::from(rect.y) + rect_height - stroke_width / 2.0
                        }
                        ArcStrokeDirection::Lower => f64::from(rect.y) + stroke_width / 2.0,
                        _ => unreachable!(),
                    };
                    consider_arc_stroke_candidate(
                        &mut best,
                        mask,
                        width,
                        height,
                        rect,
                        ArcStroke {
                            cx,
                            cy,
                            radius,
                            width: stroke_width,
                            linecap: StrokeLineCap::Round,
                            direction,
                        },
                    );
                }
            }
        }
    } else if rect_height > rect_width {
        let stroke_width = 2.0 * rect_width - rect_height;
        if stroke_width >= 8.0 && stroke_width <= rect_width * 0.45 {
            let radius = (rect_height - stroke_width) / 2.0;
            if radius >= 24.0 && radius > stroke_width {
                let cy = f64::from(rect.y) + rect_height / 2.0;
                for direction in [ArcStrokeDirection::Left, ArcStrokeDirection::Right] {
                    let cx = match direction {
                        ArcStrokeDirection::Left => {
                            f64::from(rect.x) + rect_width - stroke_width / 2.0
                        }
                        ArcStrokeDirection::Right => f64::from(rect.x) + stroke_width / 2.0,
                        _ => unreachable!(),
                    };
                    consider_arc_stroke_candidate(
                        &mut best,
                        mask,
                        width,
                        height,
                        rect,
                        ArcStroke {
                            cx,
                            cy,
                            radius,
                            width: stroke_width,
                            linecap: StrokeLineCap::Round,
                            direction,
                        },
                    );
                }
            }
        }
    }

    best.and_then(|(stroke, mismatch)| (mismatch <= 0.085).then_some(stroke))
}

fn detect_quarter_arc_round_cap_stroke(mask: &[u8], width: u32, height: u32) -> Option<ArcStroke> {
    let (rect, visible) = visible_bounding_rect(mask, width, height)?;
    if rect.width < 64 || rect.height < 64 {
        return None;
    }

    let rect_width = f64::from(rect.width);
    let rect_height = f64::from(rect.height);
    let aspect = rect_width / rect_height;
    if !(0.82..=1.18).contains(&aspect) {
        return None;
    }

    let visible_ratio = visible as f64 / (rect_width * rect_height);
    if !(0.20..=0.46).contains(&visible_ratio) {
        return None;
    }

    let mut best: Option<(ArcStroke, f64)> = None;
    for stroke_width in quarter_arc_stroke_width_candidates(rect, visible) {
        if stroke_width < 8.0 || stroke_width > rect_width.min(rect_height) * 0.45 {
            continue;
        }

        let radius_x = rect_width - stroke_width;
        let radius_y = rect_height - stroke_width;
        if radius_x < 24.0 || radius_y < 24.0 || (radius_x - radius_y).abs() > 4.0 {
            continue;
        }

        let radius = (radius_x + radius_y) / 2.0;
        for direction in [
            ArcStrokeDirection::UpperRight,
            ArcStrokeDirection::UpperLeft,
            ArcStrokeDirection::LowerRight,
            ArcStrokeDirection::LowerLeft,
        ] {
            let (cx, cy) = match direction {
                ArcStrokeDirection::UpperRight => (
                    f64::from(rect.x) + stroke_width / 2.0,
                    f64::from(rect.y) + rect_height - stroke_width / 2.0,
                ),
                ArcStrokeDirection::UpperLeft => (
                    f64::from(rect.x) + rect_width - stroke_width / 2.0,
                    f64::from(rect.y) + rect_height - stroke_width / 2.0,
                ),
                ArcStrokeDirection::LowerRight => (
                    f64::from(rect.x) + stroke_width / 2.0,
                    f64::from(rect.y) + stroke_width / 2.0,
                ),
                ArcStrokeDirection::LowerLeft => (
                    f64::from(rect.x) + rect_width - stroke_width / 2.0,
                    f64::from(rect.y) + stroke_width / 2.0,
                ),
                _ => unreachable!(),
            };
            consider_arc_stroke_candidate(
                &mut best,
                mask,
                width,
                height,
                rect,
                ArcStroke {
                    cx,
                    cy,
                    radius,
                    width: stroke_width,
                    linecap: StrokeLineCap::Round,
                    direction,
                },
            );
        }
    }

    best.and_then(|(stroke, mismatch)| (mismatch <= 0.075).then_some(stroke))
}

fn quarter_arc_stroke_width_candidates(rect: Rect, visible: u64) -> Vec<f64> {
    let bbox_side = (f64::from(rect.width) + f64::from(rect.height)) / 2.0;
    let area = visible as f64;
    let mut candidates = Vec::new();
    let a = std::f64::consts::FRAC_PI_4;
    let b = -std::f64::consts::FRAC_PI_2 * bbox_side;
    let discriminant = b.mul_add(b, -4.0 * a * area);
    if discriminant >= 0.0 {
        let estimated = (-b - discriminant.sqrt()) / (2.0 * a);
        if estimated.is_finite() && estimated > 0.0 {
            candidates.extend([
                estimated - 2.0,
                estimated - 1.0,
                estimated,
                estimated + 1.0,
                estimated + 2.0,
            ]);
        }
    }

    candidates.extend(
        [0.18, 0.22, 0.26, 0.30, 0.34]
            .into_iter()
            .map(|scale| bbox_side * scale),
    );
    candidates
}

fn consider_arc_stroke_candidate(
    best: &mut Option<(ArcStroke, f64)>,
    mask: &[u8],
    width: u32,
    height: u32,
    rect: Rect,
    stroke: ArcStroke,
) {
    let mismatch = arc_stroke_mismatch_ratio(mask, width, height, rect, stroke);
    let is_better = match best {
        Some((_, best_mismatch)) => mismatch < *best_mismatch,
        None => true,
    };
    if is_better {
        *best = Some((stroke, mismatch));
    }
}

fn estimate_diagonal_butt_cap_stroke_width(
    rect_width: f64,
    rect_height: f64,
    visible_pixels: u64,
) -> Option<f64> {
    let bbox_side = (rect_width + rect_height) / 2.0;
    let diagonal_sum = std::f64::consts::SQRT_2 * bbox_side;
    let area = visible_pixels as f64;
    let discriminant = diagonal_sum.mul_add(diagonal_sum, -4.0 * area);
    if discriminant < 0.0 {
        return None;
    }

    let width = ((diagonal_sum - discriminant.sqrt()) / 2.0) * 0.954;
    if width.is_finite() && width > 0.0 {
        Some(width)
    } else {
        None
    }
}

fn estimate_diagonal_round_cap_stroke_width(
    rect_width: f64,
    rect_height: f64,
    visible_pixels: u64,
) -> Option<f64> {
    let bbox_side = (rect_width + rect_height) / 2.0;
    let area = visible_pixels as f64;
    let a = std::f64::consts::FRAC_PI_4 - std::f64::consts::SQRT_2;
    let b = std::f64::consts::SQRT_2 * bbox_side;
    let discriminant = b.mul_add(b, -4.0 * a * -area);
    if discriminant < 0.0 {
        return None;
    }

    let width = ((-b + discriminant.sqrt()) / (2.0 * a)) * 0.97;
    if width.is_finite() && width > 0.0 {
        Some(width)
    } else {
        None
    }
}

fn line_stroke_mismatch_ratio(
    mask: &[u8],
    width: u32,
    height: u32,
    rect: Rect,
    stroke: LineStroke,
) -> f64 {
    let mut mismatches = 0_u64;
    let mut union = 0_u64;
    for y in rect.y..(rect.y + rect.height) {
        for x in rect.x..(rect.x + rect.width) {
            let actual = is_on(mask, width, height, x, y);
            let expected =
                point_inside_line_stroke(f64::from(x) + 0.5, f64::from(y) + 0.5, stroke, 0.9);
            if actual || expected {
                union += 1;
            }
            if actual != expected {
                mismatches += 1;
            }
        }
    }

    if union == 0 {
        f64::INFINITY
    } else {
        mismatches as f64 / union as f64
    }
}

fn arc_stroke_mismatch_ratio(
    mask: &[u8],
    width: u32,
    height: u32,
    rect: Rect,
    stroke: ArcStroke,
) -> f64 {
    let mut mismatches = 0_u64;
    let mut union = 0_u64;
    for y in rect.y..(rect.y + rect.height) {
        for x in rect.x..(rect.x + rect.width) {
            let actual = is_on(mask, width, height, x, y);
            let expected =
                point_inside_arc_stroke(f64::from(x) + 0.5, f64::from(y) + 0.5, stroke, 0.9);
            if actual || expected {
                union += 1;
            }
            if actual != expected {
                mismatches += 1;
            }
        }
    }

    if union == 0 {
        f64::INFINITY
    } else {
        mismatches as f64 / union as f64
    }
}

fn point_inside_line_stroke(px: f64, py: f64, stroke: LineStroke, tolerance: f64) -> bool {
    if stroke.linecap == StrokeLineCap::Round {
        return point_segment_distance_f64(px, py, (stroke.x1, stroke.y1), (stroke.x2, stroke.y2))
            <= stroke.width / 2.0 + tolerance;
    }

    let dx = stroke.x2 - stroke.x1;
    let dy = stroke.y2 - stroke.y1;
    let length = (dx.mul_add(dx, dy * dy)).sqrt();
    if length == 0.0 {
        return false;
    }

    let unit_x = dx / length;
    let unit_y = dy / length;
    let rel_x = px - stroke.x1;
    let rel_y = py - stroke.y1;
    let along = rel_x.mul_add(unit_x, rel_y * unit_y);
    let across = (rel_x * unit_y - rel_y * unit_x).abs();

    along >= -tolerance && along <= length + tolerance && across <= stroke.width / 2.0 + tolerance
}

fn point_inside_arc_stroke(px: f64, py: f64, stroke: ArcStroke, tolerance: f64) -> bool {
    let mut previous = arc_stroke_endpoint(stroke, 0.0);
    let mut distance = f64::INFINITY;
    for index in 1..=32 {
        let t = f64::from(index) / 32.0;
        let current = arc_stroke_endpoint(stroke, t);
        distance = distance.min(point_segment_distance_f64(px, py, previous, current));
        previous = current;
    }
    distance <= stroke.width / 2.0 + tolerance
}

fn detect_round_join_polyline_stroke(
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<PolylineStroke> {
    best_round_join_polyline_stroke(mask, width, height)
        .and_then(|(stroke, mismatch)| (mismatch <= 0.055).then_some(stroke))
}

fn best_round_join_polyline_stroke(
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<(PolylineStroke, f64)> {
    let (rect, visible) = visible_bounding_rect(mask, width, height)?;
    if rect.width < 64 || rect.height < 64 {
        return None;
    }

    let rect_width = f64::from(rect.width);
    let rect_height = f64::from(rect.height);
    let aspect = rect_width / rect_height;
    if !(0.75..=1.55).contains(&aspect) {
        return None;
    }
    let fill_ratio = visible as f64 / (rect_width * rect_height);
    if !(0.16..=0.42).contains(&fill_ratio) {
        return None;
    }

    let mut best: Option<(PolylineStroke, f64)> = None;
    for stroke_width in polyline_stroke_width_candidates(rect) {
        consider_round_join_polyline_width(mask, width, height, rect, stroke_width, &mut best);
    }
    if let Some((coarse, _)) = best.clone() {
        for stroke_width in refined_polyline_stroke_width_candidates(coarse.width, rect) {
            consider_round_join_polyline_width(mask, width, height, rect, stroke_width, &mut best);
        }
    }

    best
}

fn detect_miter_join_polyline_stroke(
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<PolylineStroke> {
    best_miter_join_polyline_stroke(mask, width, height).and_then(|(stroke, mismatch, rect)| {
        (mismatch <= 0.055).then_some(compensate_miter_polyline_stroke_for_export(stroke, rect))
    })
}

fn best_miter_join_polyline_stroke(
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<(PolylineStroke, f64, Rect)> {
    let (rect, visible) = visible_bounding_rect(mask, width, height)?;
    if rect.width < 64 || rect.height < 64 {
        return None;
    }

    let rect_width = f64::from(rect.width);
    let rect_height = f64::from(rect.height);
    let aspect = rect_width / rect_height;
    if !(0.75..=1.55).contains(&aspect) {
        return None;
    }
    let fill_ratio = visible as f64 / (rect_width * rect_height);
    if !(0.16..=0.42).contains(&fill_ratio) {
        return None;
    }

    let mut best: Option<(PolylineStroke, f64)> = None;
    for stroke_width in polyline_stroke_width_candidates(rect) {
        consider_miter_join_polyline_width(mask, width, height, rect, stroke_width, &mut best);
    }
    if let Some((coarse, _)) = best.clone() {
        for stroke_width in refined_polyline_stroke_width_candidates(coarse.width, rect) {
            consider_miter_join_polyline_width(mask, width, height, rect, stroke_width, &mut best);
        }
    }

    best.map(|(stroke, mismatch)| (stroke, mismatch, rect))
}

fn compensate_miter_polyline_stroke_for_export(
    mut stroke: PolylineStroke,
    rect: Rect,
) -> PolylineStroke {
    // The binary mask scorer uses a fixed raster tolerance and otherwise
    // underestimates miter strokes by 1.25px on rendered Golden fixtures.
    const WIDTH_COMPENSATION: f64 = 1.25;
    const EPSILON: f64 = 1.0e-6;

    let radius = stroke.width / 2.0;
    let delta = WIDTH_COMPENSATION / 2.0;
    let x_min = f64::from(rect.x);
    let x_max = f64::from(rect.x + rect.width);
    let y_min = f64::from(rect.y);
    let y_max = f64::from(rect.y + rect.height);
    let left_axis = x_min + radius;
    let right_axis = x_max - radius;
    let top_axis = y_min + radius;
    let bottom_axis = y_max - radius;

    for point in &mut stroke.points {
        if (point.0 - left_axis).abs() <= EPSILON {
            point.0 += delta;
        } else if (point.0 - right_axis).abs() <= EPSILON {
            point.0 -= delta;
        }
        if (point.1 - top_axis).abs() <= EPSILON {
            point.1 += delta;
        } else if (point.1 - bottom_axis).abs() <= EPSILON {
            point.1 -= delta;
        }
    }
    stroke.width += WIDTH_COMPENSATION;
    stroke
}

fn consider_round_join_polyline_width(
    mask: &[u8],
    width: u32,
    height: u32,
    rect: Rect,
    stroke_width: f64,
    best: &mut Option<(PolylineStroke, f64)>,
) {
    let rect_width = f64::from(rect.width);
    let rect_height = f64::from(rect.height);
    let radius = stroke_width / 2.0;
    if radius < 4.0 || rect_width <= stroke_width || rect_height <= stroke_width {
        return;
    }
    for points in round_join_polyline_template_points(rect, radius) {
        let stroke = PolylineStroke {
            points,
            width: stroke_width,
            linecap: StrokeLineCap::Round,
            linejoin: StrokeLineJoin::Round,
        };
        let mismatch = polyline_stroke_mismatch_ratio_with_limit(
            mask,
            width,
            height,
            rect,
            &stroke,
            best.as_ref().map(|(_, mismatch)| *mismatch),
        );
        let is_better = match best {
            Some((_, best_mismatch)) => mismatch < *best_mismatch,
            None => true,
        };
        if is_better {
            *best = Some((stroke, mismatch));
        }
    }
}

fn consider_miter_join_polyline_width(
    mask: &[u8],
    width: u32,
    height: u32,
    rect: Rect,
    stroke_width: f64,
    best: &mut Option<(PolylineStroke, f64)>,
) {
    let rect_width = f64::from(rect.width);
    let rect_height = f64::from(rect.height);
    let radius = stroke_width / 2.0;
    if radius < 4.0 || rect_width <= stroke_width || rect_height <= stroke_width {
        return;
    }
    for points in miter_join_polyline_template_points(rect, radius) {
        let stroke = PolylineStroke {
            points,
            width: stroke_width,
            linecap: StrokeLineCap::Butt,
            linejoin: StrokeLineJoin::Miter,
        };
        if !miter_polyline_has_flat_open_caps(mask, width, height, &stroke) {
            continue;
        }
        let mismatch = polyline_stroke_mismatch_ratio_with_limit(
            mask,
            width,
            height,
            rect,
            &stroke,
            best.as_ref().map(|(_, mismatch)| *mismatch),
        );
        let is_better = match best {
            Some((_, best_mismatch)) => mismatch < *best_mismatch,
            None => true,
        };
        if is_better {
            *best = Some((stroke, mismatch));
        }
    }
}

fn polyline_stroke_width_candidates(rect: Rect) -> impl Iterator<Item = f64> {
    let max_width = (rect.width.min(rect.height) / 3).clamp(12, 72);
    (8..=max_width).map(f64::from)
}

fn refined_polyline_stroke_width_candidates(
    coarse_width: f64,
    rect: Rect,
) -> impl Iterator<Item = f64> {
    let max_width = f64::from((rect.width.min(rect.height) / 3).clamp(12, 72));
    let start = ((coarse_width - 2.0).max(8.0) * 4.0).floor() as u32;
    let end = ((coarse_width + 2.0).min(max_width) * 4.0).ceil() as u32;
    (start..=end).map(|step| f64::from(step) / 4.0)
}

fn round_join_polyline_template_points(rect: Rect, radius: f64) -> Vec<Vec<(f64, f64)>> {
    let rect_width = f64::from(rect.width);
    let rect_height = f64::from(rect.height);
    let left = f64::from(rect.x) + radius;
    let center = f64::from(rect.x) + rect_width / 2.0;
    let right = f64::from(rect.x + rect.width) - radius;
    let top = f64::from(rect.y) + radius;
    let middle = f64::from(rect.y) + rect_height / 2.0;
    let bottom = f64::from(rect.y + rect.height) - radius;
    let inner_width = right - left;
    let inner_height = bottom - top;
    let checkmark_knee_x = left + inner_width * 0.375;
    let checkmark_start_y = top + inner_height * 0.64;

    vec![
        vec![(left, bottom), (center, top), (right, bottom)],
        vec![(left, top), (center, bottom), (right, top)],
        vec![
            (left, checkmark_start_y),
            (checkmark_knee_x, bottom),
            (right, top),
        ],
        vec![(left, top), (left, bottom), (right, bottom)],
        vec![(left, top), (right, top), (right, bottom)],
        vec![
            (left, top),
            (center, top),
            (center, bottom),
            (right, bottom),
        ],
        vec![
            (right, top),
            (center, top),
            (center, bottom),
            (left, bottom),
        ],
        vec![
            (left, bottom),
            (center, bottom),
            (center, top),
            (right, top),
        ],
        vec![
            (right, bottom),
            (center, bottom),
            (center, top),
            (left, top),
        ],
        vec![
            (left, middle),
            (center, top),
            (right, middle),
            (center, bottom),
        ],
        vec![(left, top), (left, bottom), (right, bottom), (right, top)],
        vec![(left, bottom), (left, top), (right, top), (right, bottom)],
        vec![(right, top), (left, top), (left, bottom), (right, bottom)],
        vec![(left, top), (right, top), (right, bottom), (left, bottom)],
    ]
}

fn miter_join_polyline_template_points(rect: Rect, radius: f64) -> Vec<Vec<(f64, f64)>> {
    let rect_width = f64::from(rect.width);
    let x_min = f64::from(rect.x);
    let x_max = f64::from(rect.x + rect.width);
    let y_min = f64::from(rect.y);
    let y_max = f64::from(rect.y + rect.height);
    let left_axis = x_min + radius;
    let center_x = x_min + rect_width / 2.0;
    let right_axis = x_max - radius;
    let top_axis = y_min + radius;
    let bottom_axis = y_max - radius;

    vec![
        vec![
            (left_axis, y_min),
            (left_axis, bottom_axis),
            (x_max, bottom_axis),
        ],
        vec![(left_axis, y_max), (left_axis, top_axis), (x_max, top_axis)],
        vec![
            (right_axis, y_min),
            (right_axis, bottom_axis),
            (x_min, bottom_axis),
        ],
        vec![
            (right_axis, y_max),
            (right_axis, top_axis),
            (x_min, top_axis),
        ],
        vec![
            (x_min, top_axis),
            (right_axis, top_axis),
            (right_axis, y_max),
        ],
        vec![
            (x_min, bottom_axis),
            (right_axis, bottom_axis),
            (right_axis, y_min),
        ],
        vec![(x_max, top_axis), (left_axis, top_axis), (left_axis, y_max)],
        vec![
            (x_max, bottom_axis),
            (left_axis, bottom_axis),
            (left_axis, y_min),
        ],
        vec![
            (x_min, top_axis),
            (center_x, top_axis),
            (center_x, bottom_axis),
            (x_max, bottom_axis),
        ],
        vec![
            (x_max, top_axis),
            (center_x, top_axis),
            (center_x, bottom_axis),
            (x_min, bottom_axis),
        ],
        vec![
            (x_min, bottom_axis),
            (center_x, bottom_axis),
            (center_x, top_axis),
            (x_max, top_axis),
        ],
        vec![
            (x_max, bottom_axis),
            (center_x, bottom_axis),
            (center_x, top_axis),
            (x_min, top_axis),
        ],
        vec![
            (left_axis, y_min),
            (left_axis, bottom_axis),
            (right_axis, bottom_axis),
            (right_axis, y_min),
        ],
        vec![
            (left_axis, y_max),
            (left_axis, top_axis),
            (right_axis, top_axis),
            (right_axis, y_max),
        ],
        vec![
            (x_max, top_axis),
            (left_axis, top_axis),
            (left_axis, bottom_axis),
            (x_max, bottom_axis),
        ],
        vec![
            (x_min, top_axis),
            (right_axis, top_axis),
            (right_axis, bottom_axis),
            (x_min, bottom_axis),
        ],
    ]
}

fn miter_polyline_has_flat_open_caps(
    mask: &[u8],
    width: u32,
    height: u32,
    stroke: &PolylineStroke,
) -> bool {
    if stroke.points.len() < 2 {
        return false;
    }

    let first = stroke.points[0];
    let first_next = stroke.points[1];
    let last = *stroke.points.last().unwrap_or(&first);
    let last_previous = stroke.points[stroke.points.len() - 2];
    let first_ratio = flat_cap_coverage_ratio(mask, width, height, first, first_next, stroke.width);
    let last_ratio =
        flat_cap_coverage_ratio(mask, width, height, last, last_previous, stroke.width);
    first_ratio >= 0.72 && last_ratio >= 0.72
}

fn flat_cap_coverage_ratio(
    mask: &[u8],
    width: u32,
    height: u32,
    endpoint: (f64, f64),
    neighbor: (f64, f64),
    stroke_width: f64,
) -> f64 {
    let dx = neighbor.0 - endpoint.0;
    let dy = neighbor.1 - endpoint.1;
    let length = dx.hypot(dy);
    if length == 0.0 {
        return 0.0;
    }

    let unit_x = dx / length;
    let unit_y = dy / length;
    let perpendicular_x = -unit_y;
    let perpendicular_y = unit_x;
    let sample_inset = 0.5;
    let center_x = endpoint.0 + unit_x * sample_inset;
    let center_y = endpoint.1 + unit_y * sample_inset;
    let radius = stroke_width / 2.0;
    let mut covered = 0_u32;
    let mut sample_count = 0_u32;
    let start = (-radius + 1.0).ceil() as i32;
    let end = (radius - 1.0).floor() as i32;

    for offset in start..=end {
        let offset = f64::from(offset);
        let sample_x = center_x + perpendicular_x * offset;
        let sample_y = center_y + perpendicular_y * offset;
        sample_count += 1;
        if sample_mask_on(mask, width, height, sample_x, sample_y) {
            covered += 1;
        }
    }

    if sample_count == 0 {
        return 0.0;
    }
    f64::from(covered) / f64::from(sample_count)
}

fn sample_mask_on(mask: &[u8], width: u32, height: u32, x: f64, y: f64) -> bool {
    if x < 0.0 || y < 0.0 || x >= f64::from(width) || y >= f64::from(height) {
        return false;
    }
    is_on(mask, width, height, x.floor() as u32, y.floor() as u32)
}

#[cfg(test)]
fn polyline_stroke_mismatch_ratio(
    mask: &[u8],
    width: u32,
    height: u32,
    rect: Rect,
    stroke: &PolylineStroke,
) -> f64 {
    polyline_stroke_mismatch_ratio_with_limit(mask, width, height, rect, stroke, None)
}

fn polyline_stroke_mismatch_ratio_with_limit(
    mask: &[u8],
    width: u32,
    height: u32,
    rect: Rect,
    stroke: &PolylineStroke,
    max_ratio: Option<f64>,
) -> f64 {
    if max_ratio.is_some_and(|ratio| ratio <= 0.0) {
        return 0.0;
    }

    let mut mismatches = 0_u64;
    let mut union = 0_u64;
    let max_union = u64::from(rect.width) * u64::from(rect.height);
    for y in rect.y..(rect.y + rect.height) {
        for x in rect.x..(rect.x + rect.width) {
            let actual = is_on(mask, width, height, x, y);
            let expected =
                point_inside_polyline_stroke(f64::from(x) + 0.5, f64::from(y) + 0.5, stroke, 0.9);
            if actual || expected {
                union += 1;
            }
            if actual != expected {
                mismatches += 1;
                if let Some(max_ratio) = max_ratio {
                    if (mismatches as f64 / max_union as f64) >= max_ratio {
                        return max_ratio;
                    }
                }
            }
        }
    }

    if union == 0 {
        return f64::INFINITY;
    }
    mismatches as f64 / union as f64
}

fn point_inside_polyline_stroke(px: f64, py: f64, stroke: &PolylineStroke, tolerance: f64) -> bool {
    match (stroke.linecap, stroke.linejoin) {
        (StrokeLineCap::Round, StrokeLineJoin::Round) => stroke.points.windows(2).any(|segment| {
            point_segment_distance_f64(px, py, segment[0], segment[1])
                <= stroke.width / 2.0 + tolerance
        }),
        (StrokeLineCap::Butt, StrokeLineJoin::Miter) => {
            point_inside_miter_polyline_stroke(px, py, stroke, tolerance)
        }
        _ => false,
    }
}

fn point_inside_miter_polyline_stroke(
    px: f64,
    py: f64,
    stroke: &PolylineStroke,
    tolerance: f64,
) -> bool {
    stroke.points.windows(2).any(|segment| {
        point_inside_axis_aligned_stroke_segment(
            px,
            py,
            segment[0],
            segment[1],
            stroke.width,
            tolerance,
        )
    })
}

fn point_inside_axis_aligned_stroke_segment(
    px: f64,
    py: f64,
    start: (f64, f64),
    end: (f64, f64),
    stroke_width: f64,
    tolerance: f64,
) -> bool {
    let radius = stroke_width / 2.0 + tolerance;
    if (start.0 - end.0).abs() <= f64::EPSILON {
        let min_y = start.1.min(end.1);
        let max_y = start.1.max(end.1);
        (px - start.0).abs() <= radius && py >= min_y - tolerance && py <= max_y + tolerance
    } else if (start.1 - end.1).abs() <= f64::EPSILON {
        let min_x = start.0.min(end.0);
        let max_x = start.0.max(end.0);
        (py - start.1).abs() <= radius && px >= min_x - tolerance && px <= max_x + tolerance
    } else {
        false
    }
}

fn point_segment_distance_f64(px: f64, py: f64, start: (f64, f64), end: (f64, f64)) -> f64 {
    let dx = end.0 - start.0;
    let dy = end.1 - start.1;
    if dx == 0.0 && dy == 0.0 {
        return ((px - start.0).powi(2) + (py - start.1).powi(2)).sqrt();
    }

    let t = (((px - start.0) * dx + (py - start.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    let projection_x = start.0 + t * dx;
    let projection_y = start.1 + t * dy;
    ((px - projection_x).powi(2) + (py - projection_y).powi(2)).sqrt()
}

fn detect_simple_polygon(
    mask: &[u8],
    width: u32,
    height: u32,
    max_nodes: usize,
) -> Option<Vec<Point>> {
    let loops = trace_mask_to_point_loops(mask, width, height);
    if loops.len() != 1 {
        return None;
    }

    let points = loops.into_iter().next()?;
    for tolerance in [
        24.0, 20.0, 16.0, 12.0, 10.0, 8.0, 6.0, 5.0, 4.0, 3.0, 2.0, 1.0,
    ] {
        let simplified = simplify_polygon(points.clone(), tolerance);
        if (3..=max_nodes).contains(&simplified.len())
            && polygon_matches_mask(mask, width, height, &simplified, 0.25, 0.001)
        {
            return Some(simplified);
        }
    }
    None
}

fn detect_upright_pentagon(mask: &[u8], width: u32, height: u32) -> Option<Vec<Point>> {
    let (rect, visible) = visible_bounding_rect(mask, width, height)?;
    if rect.width < 32 || rect.height < 32 {
        return None;
    }

    let aspect = f64::from(rect.width) / f64::from(rect.height);
    let fill_ratio = visible as f64 / (f64::from(rect.width) * f64::from(rect.height));
    if !(0.95..=1.15).contains(&aspect) || !(0.60..=0.78).contains(&fill_ratio) {
        return None;
    }

    let x = f64::from(rect.x);
    let y = f64::from(rect.y);
    let w = f64::from(rect.width);
    let h = f64::from(rect.height);
    let points = vec![
        point_from_f64(x + w / 2.0, y),
        point_from_f64(x + w, y + h * 0.381),
        point_from_f64(x + w * 0.805, y + h),
        point_from_f64(x + w * 0.195, y + h),
        point_from_f64(x, y + h * 0.381),
    ];

    if polygon_matches_mask(mask, width, height, &points, 0.25, 0.02) {
        Some(points)
    } else {
        None
    }
}

fn detect_upright_triangle(mask: &[u8], width: u32, height: u32) -> Option<Vec<Point>> {
    let (rect, visible) = visible_bounding_rect(mask, width, height)?;
    if rect.width < 24 || rect.height < 24 {
        return None;
    }

    let aspect = f64::from(rect.width) / f64::from(rect.height);
    let fill_ratio = visible as f64 / (f64::from(rect.width) * f64::from(rect.height));
    if !(0.42..=0.90).contains(&aspect) || !(0.44..=0.58).contains(&fill_ratio) {
        return None;
    }

    let right = rect.x + rect.width;
    let bottom = rect.y + rect.height;
    let points = vec![
        Point {
            x: rect.x,
            y: bottom,
        },
        Point {
            x: rect.x + rect.width / 2,
            y: rect.y,
        },
        Point {
            x: right,
            y: bottom,
        },
    ];

    if polygon_matches_mask(mask, width, height, &points, 0.75, 0.01) {
        Some(points)
    } else {
        None
    }
}

fn detect_upright_star(mask: &[u8], width: u32, height: u32) -> Option<Vec<Point>> {
    let (rect, visible) = visible_bounding_rect(mask, width, height)?;
    if rect.width < 64 || rect.height < 64 {
        return None;
    }

    let aspect = f64::from(rect.width) / f64::from(rect.height);
    let fill_ratio = visible as f64 / (f64::from(rect.width) * f64::from(rect.height));
    if !(1.0..=1.14).contains(&aspect) || !(0.32..=0.52).contains(&fill_ratio) {
        return None;
    }

    let x = f64::from(rect.x);
    let y = f64::from(rect.y);
    let w = f64::from(rect.width);
    let h = f64::from(rect.height);
    let points = vec![
        point_from_f64(x + w * 0.5, y),
        point_from_f64(x + w * 0.625, y + h * 0.378),
        point_from_f64(x + w, y + h * 0.384),
        point_from_f64(x + w * 0.699, y + h * 0.622),
        point_from_f64(x + w * 0.807, y + h),
        point_from_f64(x + w * 0.5, y + h * 0.774),
        point_from_f64(x + w * 0.193, y + h),
        point_from_f64(x + w * 0.301, y + h * 0.622),
        point_from_f64(x, y + h * 0.384),
        point_from_f64(x + w * 0.375, y + h * 0.378),
    ];

    if polygon_matches_mask(mask, width, height, &points, 0.25, 0.012) {
        Some(points)
    } else {
        None
    }
}

fn detect_upright_hexagon(mask: &[u8], width: u32, height: u32) -> Option<Vec<Point>> {
    let (rect, visible) = visible_bounding_rect(mask, width, height)?;
    if rect.width < 32 || rect.height < 32 {
        return None;
    }

    let aspect = f64::from(rect.width) / f64::from(rect.height);
    let fill_ratio = visible as f64 / (f64::from(rect.width) * f64::from(rect.height));
    if !(0.82..=0.90).contains(&aspect) || !(0.70..=0.80).contains(&fill_ratio) {
        return None;
    }

    let x = f64::from(rect.x);
    let y = f64::from(rect.y);
    let w = f64::from(rect.width);
    let h = f64::from(rect.height);
    let points = vec![
        point_from_f64(x + w / 2.0, y),
        point_from_f64(x + w, y + h * 0.25),
        point_from_f64(x + w, y + h * 0.75),
        point_from_f64(x + w / 2.0, y + h),
        point_from_f64(x, y + h * 0.75),
        point_from_f64(x, y + h * 0.25),
    ];

    if polygon_matches_mask(mask, width, height, &points, 0.25, 0.01) {
        Some(points)
    } else {
        None
    }
}

fn detect_rect_with_circle_cutout(
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<RectCircleCutout> {
    let (rect, visible) = visible_bounding_rect(mask, width, height)?;
    if rect.width < 16 || rect.height < 16 {
        return None;
    }
    let rect_area = u64::from(rect.width) * u64::from(rect.height);
    if visible >= rect_area {
        return None;
    }
    let visible_ratio = visible as f64 / rect_area as f64;
    if visible_ratio < 0.60 {
        return None;
    }

    let holes = off_components_in_rect(mask, width, height, rect)
        .into_iter()
        .filter(|component| !component.touches_rect_border)
        .collect::<Vec<_>>();
    let [hole] = holes.as_slice() else {
        return None;
    };
    let circle = ellipse_from_off_component(hole)?;
    let cutout = RectCircleCutout { rect, circle };
    rect_circle_cutout_matches_mask(mask, width, height, cutout).then_some(cutout)
}

fn detect_rect_with_rect_cutout(mask: &[u8], width: u32, height: u32) -> Option<RectRectCutout> {
    let (rect, visible) = visible_bounding_rect(mask, width, height)?;
    if rect.width < 16 || rect.height < 16 {
        return None;
    }
    let rect_area = u64::from(rect.width) * u64::from(rect.height);
    if visible >= rect_area {
        return None;
    }
    let visible_ratio = visible as f64 / rect_area as f64;
    if visible_ratio < 0.65 {
        return None;
    }

    let holes = off_components_in_rect(mask, width, height, rect)
        .into_iter()
        .filter(|component| !component.touches_rect_border)
        .collect::<Vec<_>>();
    if holes.is_empty() || holes.len() > 4 {
        return None;
    }
    let mut cutout_rects = holes
        .iter()
        .map(rect_from_off_component)
        .collect::<Option<Vec<_>>>()?;
    cutout_rects.sort_by_key(|hole| (hole.y, hole.x));
    let cutout = RectRectCutout {
        rect,
        cutouts: cutout_rects,
    };
    rect_rect_cutout_matches_mask(mask, width, height, &cutout).then_some(cutout)
}

fn rect_single_rect_cutout_from_rect_rect(cutout: RectRectCutout) -> Option<RectSingleRectCutout> {
    let [slot] = cutout.cutouts.as_slice() else {
        return None;
    };
    Some(RectSingleRectCutout {
        rect: cutout.rect,
        cutout: *slot,
    })
}

fn detect_rect_with_rounded_rect_cutout(
    mask: &[u8],
    raw: &[u8],
    width: u32,
    height: u32,
) -> Option<RectRoundedRectCutout> {
    detect_rect_with_rounded_rect_cutout_impl(mask, Some(raw), width, height)
}

fn detect_rect_with_rounded_rect_cutout_from_binary_mask(
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<RectRoundedRectCutout> {
    detect_rect_with_rounded_rect_cutout_impl(mask, None, width, height)
}

fn detect_rect_with_rounded_rect_cutout_impl(
    mask: &[u8],
    raw: Option<&[u8]>,
    width: u32,
    height: u32,
) -> Option<RectRoundedRectCutout> {
    let (rect, visible) = visible_bounding_rect(mask, width, height)?;
    if rect.width < 16 || rect.height < 16 {
        return None;
    }
    let rect_area = u64::from(rect.width) * u64::from(rect.height);
    if visible >= rect_area {
        return None;
    }
    let visible_ratio = visible as f64 / rect_area as f64;
    if visible_ratio < 0.65 {
        return None;
    }

    let holes = off_components_in_rect(mask, width, height, rect)
        .into_iter()
        .filter(|component| !component.touches_rect_border)
        .collect::<Vec<_>>();
    let [hole] = holes.as_slice() else {
        return None;
    };
    let cutout = rounded_rect_from_off_component(mask, raw, width, height, hole)?;
    let cutout = RectRoundedRectCutout { rect, cutout };
    rect_rounded_rect_cutout_matches_mask(mask, width, height, cutout).then_some(cutout)
}

fn detect_rect_with_polygon_cutout(
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<RectPolygonCutout> {
    let (rect, visible) = visible_bounding_rect(mask, width, height)?;
    if rect.width < 16 || rect.height < 16 {
        return None;
    }
    let rect_area = u64::from(rect.width) * u64::from(rect.height);
    if visible >= rect_area {
        return None;
    }
    let visible_ratio = visible as f64 / rect_area as f64;
    if !(0.55..=0.985).contains(&visible_ratio) {
        return None;
    }

    let holes = off_components_in_rect(mask, width, height, rect)
        .into_iter()
        .filter(|component| !component.touches_rect_border)
        .collect::<Vec<_>>();
    let [hole] = holes.as_slice() else {
        return None;
    };
    let cutout = polygon_from_off_component(mask, width, height, hole)?;
    if !rect_strictly_contains_rect(rect, cutout.bounds, 2) {
        return None;
    }

    let cutout = RectPolygonCutout { rect, cutout };
    rect_polygon_cutout_matches_mask(mask, width, height, cutout).then_some(cutout)
}

fn detect_rect_with_cross_cutout(mask: &[u8], width: u32, height: u32) -> Option<RectCrossCutout> {
    let (rect, visible) = visible_bounding_rect(mask, width, height)?;
    if rect.width < 16 || rect.height < 16 {
        return None;
    }
    let rect_area = u64::from(rect.width) * u64::from(rect.height);
    if visible >= rect_area {
        return None;
    }
    let visible_ratio = visible as f64 / rect_area as f64;
    if visible_ratio < 0.65 {
        return None;
    }

    let holes = off_components_in_rect(mask, width, height, rect)
        .into_iter()
        .filter(|component| !component.touches_rect_border)
        .collect::<Vec<_>>();
    let [hole] = holes.as_slice() else {
        return None;
    };
    let cutout = cross_from_off_component(mask, width, height, hole)?;
    let cutout = RectCrossCutout { rect, cutout };
    rect_cross_cutout_matches_mask(mask, width, height, &cutout).then_some(cutout)
}

fn detect_rect_with_mixed_cutouts(mask: &[u8], width: u32, height: u32) -> Option<RectMixedCutout> {
    let (rect, visible) = visible_bounding_rect(mask, width, height)?;
    if rect.width < 16 || rect.height < 16 {
        return None;
    }
    let rect_area = u64::from(rect.width) * u64::from(rect.height);
    if visible >= rect_area {
        return None;
    }
    let visible_ratio = visible as f64 / rect_area as f64;
    if visible_ratio < 0.55 {
        return None;
    }

    let holes = off_components_in_rect(mask, width, height, rect)
        .into_iter()
        .filter(|component| !component.touches_rect_border)
        .collect::<Vec<_>>();
    if holes.len() < 2 || holes.len() > 4 {
        return None;
    }
    let mut cutouts = holes
        .iter()
        .map(cutout_shape_from_off_component)
        .collect::<Option<Vec<_>>>()?;
    let has_rectangle = cutouts
        .iter()
        .any(|shape| matches!(shape, CutoutShape::Rectangle(_)));
    let has_ellipse = cutouts
        .iter()
        .any(|shape| matches!(shape, CutoutShape::Ellipse(_)));
    if !has_rectangle || !has_ellipse {
        return None;
    }
    cutouts.sort_by_key(|shape| {
        let rect = shape.bounds();
        (rect.y, rect.x)
    });
    let cutout = RectMixedCutout { rect, cutouts };
    rect_mixed_cutout_matches_mask(mask, width, height, &cutout).then_some(cutout)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OffComponent {
    rect: Rect,
    pixel_count: u64,
    touches_rect_border: bool,
}

fn off_components_in_rect(mask: &[u8], width: u32, height: u32, rect: Rect) -> Vec<OffComponent> {
    let width_usize = width as usize;
    let height_usize = height as usize;
    let mut visited = vec![false; mask.len()];
    let mut components = vec![];

    for y in rect.y..(rect.y + rect.height) {
        for x in rect.x..(rect.x + rect.width) {
            let start = (y * width + x) as usize;
            if visited[start] || is_on(mask, width, height, x, y) {
                continue;
            }
            components.push(flood_off_component(
                mask,
                width_usize,
                height_usize,
                rect,
                start,
                &mut visited,
            ));
        }
    }

    components
}

fn flood_off_component(
    mask: &[u8],
    width: usize,
    height: usize,
    rect: Rect,
    start: usize,
    visited: &mut [bool],
) -> OffComponent {
    let mut queue = std::collections::VecDeque::new();
    let mut min_x = rect.x + rect.width;
    let mut min_y = rect.y + rect.height;
    let mut max_x = rect.x;
    let mut max_y = rect.y;
    let mut pixel_count = 0_u64;
    let mut touches_rect_border = false;
    visited[start] = true;
    queue.push_back(start);

    while let Some(index) = queue.pop_front() {
        let x = (index % width) as u32;
        let y = (index / width) as u32;
        pixel_count += 1;
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
        touches_rect_border |= x == rect.x
            || y == rect.y
            || x + 1 == rect.x + rect.width
            || y + 1 == rect.y + rect.height;

        let neighbors = [
            x.checked_sub(1).map(|nx| (nx, y)),
            (x + 1 < width as u32).then_some((x + 1, y)),
            y.checked_sub(1).map(|ny| (x, ny)),
            (y + 1 < height as u32).then_some((x, y + 1)),
        ];
        for (nx, ny) in neighbors.into_iter().flatten() {
            if nx < rect.x || ny < rect.y || nx >= rect.x + rect.width || ny >= rect.y + rect.height
            {
                continue;
            }
            let neighbor = (ny * width as u32 + nx) as usize;
            if !visited[neighbor] && !is_on(mask, width as u32, height as u32, nx, ny) {
                visited[neighbor] = true;
                queue.push_back(neighbor);
            }
        }
    }

    OffComponent {
        rect: Rect {
            x: min_x,
            y: min_y,
            width: max_x - min_x + 1,
            height: max_y - min_y + 1,
        },
        pixel_count,
        touches_rect_border,
    }
}

fn ellipse_from_off_component(component: &OffComponent) -> Option<Ellipse> {
    let rect = component.rect;
    if rect.width < 4 || rect.height < 4 {
        return None;
    }
    let aspect = f64::from(rect.width) / f64::from(rect.height);
    let fill_ratio = component.pixel_count as f64 / f64::from(rect.width * rect.height);
    if !(0.35..=2.85).contains(&aspect) || !(0.60..=0.88).contains(&fill_ratio) {
        return None;
    }
    Some(Ellipse {
        cx: f64::from(rect.x) + f64::from(rect.width) / 2.0,
        cy: f64::from(rect.y) + f64::from(rect.height) / 2.0,
        rx: f64::from(rect.width) / 2.0,
        ry: f64::from(rect.height) / 2.0,
    })
}

fn rect_from_off_component(component: &OffComponent) -> Option<Rect> {
    let rect = component.rect;
    if rect.width < 4 || rect.height < 4 {
        return None;
    }
    let fill_ratio = component.pixel_count as f64 / f64::from(rect.width * rect.height);
    (fill_ratio >= 0.96).then_some(rect)
}

fn rounded_rect_from_off_component(
    mask: &[u8],
    raw: Option<&[u8]>,
    width: u32,
    height: u32,
    component: &OffComponent,
) -> Option<RoundedRect> {
    let rect = component.rect;
    if rect.width < 8 || rect.height < 8 {
        return None;
    }

    let full_area = f64::from(rect.width) * f64::from(rect.height);
    let fill_ratio = component.pixel_count as f64 / full_area;
    if !(0.85..0.965).contains(&fill_ratio) {
        return None;
    }
    let missing_area = full_area - component.pixel_count as f64;
    if missing_area <= 0.0 {
        return None;
    }
    let mut radius = (missing_area / (4.0 - std::f64::consts::PI)).sqrt();
    if raw
        .map(|raw| off_component_has_partial_alpha(raw, width, height, component))
        .unwrap_or(false)
    {
        radius = (radius - 2.0).max(3.0);
    }
    let radius = radius.min(f64::from(rect.width.min(rect.height)) / 2.0);
    if radius < 3.0 {
        return None;
    }
    let rounded_rect = RoundedRect {
        rect,
        rx: radius,
        ry: radius,
    };

    off_component_matches_rounded_rect(mask, width, height, component, rounded_rect)
        .then_some(rounded_rect)
}

fn cross_from_off_component(
    mask: &[u8],
    width: u32,
    height: u32,
    component: &OffComponent,
) -> Option<Vec<Point>> {
    let rect = component.rect;
    if rect.width < 16 || rect.height < 16 {
        return None;
    }
    let aspect = f64::from(rect.width) / f64::from(rect.height);
    let fill_ratio = component.pixel_count as f64 / f64::from(rect.width * rect.height);
    if !(0.65..=1.55).contains(&aspect) || !(0.38..=0.68).contains(&fill_ratio) {
        return None;
    }

    let horizontal = dense_negative_row_range(mask, width, height, rect)?;
    let vertical = dense_negative_column_range(mask, width, height, rect)?;
    if horizontal.1 <= horizontal.0 || vertical.1 <= vertical.0 {
        return None;
    }
    if horizontal.0 <= rect.y
        || horizontal.1 >= rect.y + rect.height
        || vertical.0 <= rect.x
        || vertical.1 >= rect.x + rect.width
    {
        return None;
    }

    let points = cross_points(rect, vertical, horizontal);
    off_component_matches_polygon(mask, width, height, component, &points, 0.02).then_some(points)
}

fn polygon_from_off_component(
    mask: &[u8],
    width: u32,
    height: u32,
    component: &OffComponent,
) -> Option<PolygonPrimitive> {
    let rect = component.rect;
    if rect.width < 6 || rect.height < 6 {
        return None;
    }
    let fill_ratio = component.pixel_count as f64 / f64::from(rect.width * rect.height);
    if !(0.30..=0.82).contains(&fill_ratio) {
        return None;
    }

    if let Some(points) = diamond_polygon_from_off_component(component) {
        let polygon = polygon_primitive_from_points(&points)?;
        if off_component_matches_polygon(mask, width, height, component, polygon.points(), 0.22) {
            return Some(polygon);
        }
    }

    if let Some(points) = star_polygon_from_off_component(component) {
        let hole_mask = mask_for_off_component(mask, width, height, component);
        if let Some(points) = detect_simple_polygon(&hole_mask, width, height, 10) {
            let polygon = polygon_primitive_from_points(&points)?;
            if polygon.point_count == 10 {
                return Some(polygon);
            }
        }

        let polygon = polygon_primitive_from_points(&points)?;
        return off_component_matches_polygon(
            mask,
            width,
            height,
            component,
            polygon.points(),
            0.18,
        )
        .then_some(polygon);
    }

    let hole_mask = mask_for_off_component(mask, width, height, component);
    let points = detect_small_diamond_polygon(&hole_mask, width, height)
        .or_else(|| detect_simple_polygon(&hole_mask, width, height, 8))?;
    let polygon = polygon_primitive_from_points(&points)?;
    off_component_matches_polygon(mask, width, height, component, polygon.points(), 0.08)
        .then_some(polygon)
}

fn star_polygon_from_off_component(component: &OffComponent) -> Option<Vec<Point>> {
    let rect = component.rect;
    if rect.width < 16 || rect.height < 16 {
        return None;
    }
    let aspect = f64::from(rect.width) / f64::from(rect.height);
    let fill_ratio = component.pixel_count as f64 / f64::from(rect.width * rect.height);
    if !(0.90..=1.14).contains(&aspect) || !(0.32..=0.52).contains(&fill_ratio) {
        return None;
    }

    let x = f64::from(rect.x);
    let y = f64::from(rect.y);
    let w = f64::from(rect.width - 1);
    let h = f64::from(rect.height - 1);
    Some(vec![
        point_from_f64(x + w * 0.5, y),
        point_from_f64(x + w * 0.625, y + h * 0.378),
        point_from_f64(x + w, y + h * 0.384),
        point_from_f64(x + w * 0.699, y + h * 0.622),
        point_from_f64(x + w * 0.807, y + h),
        point_from_f64(x + w * 0.5, y + h * 0.774),
        point_from_f64(x + w * 0.193, y + h),
        point_from_f64(x + w * 0.301, y + h * 0.622),
        point_from_f64(x, y + h * 0.384),
        point_from_f64(x + w * 0.375, y + h * 0.378),
    ])
}

fn diamond_polygon_from_off_component(component: &OffComponent) -> Option<Vec<Point>> {
    let rect = component.rect;
    if rect.width < 6 || rect.height < 6 || rect.width > 48 || rect.height > 48 {
        return None;
    }
    let aspect = f64::from(rect.width) / f64::from(rect.height);
    let fill_ratio = component.pixel_count as f64 / f64::from(rect.width * rect.height);
    if !(0.50..=1.65).contains(&aspect) || !(0.35..=0.68).contains(&fill_ratio) {
        return None;
    }

    let left = f64::from(rect.x);
    let top = f64::from(rect.y);
    let right = f64::from(rect.x + rect.width - 1);
    let bottom = f64::from(rect.y + rect.height - 1);
    let center_x = (left + right) / 2.0;
    let center_y = (top + bottom) / 2.0;
    Some(vec![
        point_from_f64(center_x, top),
        point_from_f64(right, center_y),
        point_from_f64(center_x, bottom),
        point_from_f64(left, center_y),
    ])
}

fn mask_for_off_component(
    mask: &[u8],
    width: u32,
    height: u32,
    component: &OffComponent,
) -> Vec<u8> {
    let rect = component.rect;
    let mut component_mask = vec![0; mask.len()];
    for y in rect.y..(rect.y + rect.height).min(height) {
        for x in rect.x..(rect.x + rect.width).min(width) {
            if !is_on(mask, width, height, x, y) {
                component_mask[(y * width + x) as usize] = 255;
            }
        }
    }
    component_mask
}

fn dense_negative_row_range(
    mask: &[u8],
    width: u32,
    height: u32,
    rect: Rect,
) -> Option<(u32, u32)> {
    let min_count = (f64::from(rect.width) * 0.92).ceil() as u32;
    let rows = (rect.y..(rect.y + rect.height))
        .filter(|&y| {
            (rect.x..(rect.x + rect.width))
                .filter(|&x| !is_on(mask, width, height, x, y))
                .count() as u32
                >= min_count
        })
        .collect::<Vec<_>>();
    contiguous_span(&rows)
}

fn dense_negative_column_range(
    mask: &[u8],
    width: u32,
    height: u32,
    rect: Rect,
) -> Option<(u32, u32)> {
    let min_count = (f64::from(rect.height) * 0.92).ceil() as u32;
    let columns = (rect.x..(rect.x + rect.width))
        .filter(|&x| {
            (rect.y..(rect.y + rect.height))
                .filter(|&y| !is_on(mask, width, height, x, y))
                .count() as u32
                >= min_count
        })
        .collect::<Vec<_>>();
    contiguous_span(&columns)
}

fn contiguous_span(values: &[u32]) -> Option<(u32, u32)> {
    let first = *values.first()?;
    let last = *values.last()?;
    (values.len() as u32 == last - first + 1).then_some((first, last + 1))
}

fn cross_points(rect: Rect, vertical: (u32, u32), horizontal: (u32, u32)) -> Vec<Point> {
    let right = rect.x + rect.width;
    let bottom = rect.y + rect.height;
    vec![
        Point {
            x: vertical.0,
            y: rect.y,
        },
        Point {
            x: vertical.1,
            y: rect.y,
        },
        Point {
            x: vertical.1,
            y: horizontal.0,
        },
        Point {
            x: right,
            y: horizontal.0,
        },
        Point {
            x: right,
            y: horizontal.1,
        },
        Point {
            x: vertical.1,
            y: horizontal.1,
        },
        Point {
            x: vertical.1,
            y: bottom,
        },
        Point {
            x: vertical.0,
            y: bottom,
        },
        Point {
            x: vertical.0,
            y: horizontal.1,
        },
        Point {
            x: rect.x,
            y: horizontal.1,
        },
        Point {
            x: rect.x,
            y: horizontal.0,
        },
        Point {
            x: vertical.0,
            y: horizontal.0,
        },
    ]
}

fn off_component_matches_rounded_rect(
    mask: &[u8],
    width: u32,
    height: u32,
    component: &OffComponent,
    rounded_rect: RoundedRect,
) -> bool {
    let mut mismatches = 0_u64;
    let mut union = 0_u64;
    let rect = component.rect;
    for y in rect.y..(rect.y + rect.height) {
        for x in rect.x..(rect.x + rect.width) {
            let actual = !is_on(mask, width, height, x, y);
            let expected = point_inside_rounded_rect(x, y, rounded_rect, 0.08);
            if actual || expected {
                union += 1;
            }
            if actual != expected {
                mismatches += 1;
            }
        }
    }

    union > 0 && mismatches as f64 / union as f64 <= 0.045
}

fn off_component_matches_polygon(
    mask: &[u8],
    width: u32,
    height: u32,
    component: &OffComponent,
    points: &[Point],
    max_mismatch_ratio: f64,
) -> bool {
    let mut mismatches = 0_u64;
    let mut union = 0_u64;
    let rect = component.rect;
    for y in rect.y..(rect.y + rect.height) {
        for x in rect.x..(rect.x + rect.width) {
            let actual = !is_on(mask, width, height, x, y);
            let expected = point_inside_polygon(f64::from(x) + 0.5, f64::from(y) + 0.5, points);
            if actual || expected {
                union += 1;
            }
            if actual != expected {
                mismatches += 1;
            }
        }
    }

    union > 0 && mismatches as f64 / union as f64 <= max_mismatch_ratio
}

fn off_component_has_partial_alpha(
    raw: &[u8],
    width: u32,
    height: u32,
    component: &OffComponent,
) -> bool {
    let rect = component.rect;
    let start_x = rect.x.saturating_sub(1);
    let start_y = rect.y.saturating_sub(1);
    let end_x = (rect.x + rect.width + 1).min(width);
    let end_y = (rect.y + rect.height + 1).min(height);
    for y in start_y..end_y {
        for x in start_x..end_x {
            let alpha = raw[((y * width + x) as usize * 4) + 3];
            if alpha > 0 && alpha < 255 {
                return true;
            }
        }
    }
    false
}

fn cutout_shape_from_off_component(component: &OffComponent) -> Option<CutoutShape> {
    rect_from_off_component(component)
        .map(CutoutShape::Rectangle)
        .or_else(|| ellipse_from_off_component(component).map(CutoutShape::Ellipse))
}

fn rect_circle_cutout_matches_mask(
    mask: &[u8],
    width: u32,
    height: u32,
    cutout: RectCircleCutout,
) -> bool {
    let mut mismatches = 0_u64;
    let mut union = 0_u64;
    for y in 0..height {
        for x in 0..width {
            let actual = is_on(mask, width, height, x, y);
            let inside_rect = x >= cutout.rect.x
                && y >= cutout.rect.y
                && x < cutout.rect.x + cutout.rect.width
                && y < cutout.rect.y + cutout.rect.height;
            let inside_circle = point_inside_ellipse(x, y, cutout.circle, 0.08);
            let expected = inside_rect && !inside_circle;
            if actual || expected {
                union += 1;
            }
            if actual != expected {
                mismatches += 1;
            }
        }
    }

    union > 0 && mismatches as f64 / union as f64 <= 0.09
}

fn rect_rect_cutout_matches_mask(
    mask: &[u8],
    width: u32,
    height: u32,
    cutout: &RectRectCutout,
) -> bool {
    let mut mismatches = 0_u64;
    let mut union = 0_u64;
    for y in 0..height {
        for x in 0..width {
            let actual = is_on(mask, width, height, x, y);
            let inside_rect = x >= cutout.rect.x
                && y >= cutout.rect.y
                && x < cutout.rect.x + cutout.rect.width
                && y < cutout.rect.y + cutout.rect.height;
            let inside_cutout = cutout.cutouts.iter().any(|hole| {
                x >= hole.x && y >= hole.y && x < hole.x + hole.width && y < hole.y + hole.height
            });
            let expected = inside_rect && !inside_cutout;
            if actual || expected {
                union += 1;
            }
            if actual != expected {
                mismatches += 1;
            }
        }
    }

    union > 0 && mismatches as f64 / union as f64 <= 0.01
}

fn rect_rounded_rect_cutout_matches_mask(
    mask: &[u8],
    width: u32,
    height: u32,
    cutout: RectRoundedRectCutout,
) -> bool {
    let mut mismatches = 0_u64;
    let mut union = 0_u64;
    for y in 0..height {
        for x in 0..width {
            let actual = is_on(mask, width, height, x, y);
            let inside_rect = x >= cutout.rect.x
                && y >= cutout.rect.y
                && x < cutout.rect.x + cutout.rect.width
                && y < cutout.rect.y + cutout.rect.height;
            let inside_cutout = point_inside_rounded_rect(x, y, cutout.cutout, 0.08);
            let expected = inside_rect && !inside_cutout;
            if actual || expected {
                union += 1;
            }
            if actual != expected {
                mismatches += 1;
            }
        }
    }

    union > 0 && mismatches as f64 / union as f64 <= 0.045
}

fn rect_polygon_cutout_matches_mask(
    mask: &[u8],
    width: u32,
    height: u32,
    cutout: RectPolygonCutout,
) -> bool {
    let mut mismatches = 0_u64;
    let mut union = 0_u64;
    for y in 0..height {
        for x in 0..width {
            let px = f64::from(x) + 0.5;
            let py = f64::from(y) + 0.5;
            if polygon_border_distance(px, py, cutout.cutout.points()) <= 1.0 {
                continue;
            }
            let actual = is_on(mask, width, height, x, y);
            let expected = point_in_rect(x, y, cutout.rect)
                && !point_inside_polygon(px, py, cutout.cutout.points());
            if actual || expected {
                union += 1;
            }
            if actual != expected {
                mismatches += 1;
            }
        }
    }

    union > 0 && mismatches as f64 / union as f64 <= 0.025
}

fn rect_cross_cutout_matches_mask(
    mask: &[u8],
    width: u32,
    height: u32,
    cutout: &RectCrossCutout,
) -> bool {
    let mut mismatches = 0_u64;
    let mut union = 0_u64;
    for y in 0..height {
        for x in 0..width {
            let actual = is_on(mask, width, height, x, y);
            let inside_rect = x >= cutout.rect.x
                && y >= cutout.rect.y
                && x < cutout.rect.x + cutout.rect.width
                && y < cutout.rect.y + cutout.rect.height;
            let inside_cutout =
                point_inside_polygon(f64::from(x) + 0.5, f64::from(y) + 0.5, &cutout.cutout);
            let expected = inside_rect && !inside_cutout;
            if actual || expected {
                union += 1;
            }
            if actual != expected {
                mismatches += 1;
            }
        }
    }

    union > 0 && mismatches as f64 / union as f64 <= 0.02
}

fn rect_mixed_cutout_matches_mask(
    mask: &[u8],
    width: u32,
    height: u32,
    cutout: &RectMixedCutout,
) -> bool {
    let mut mismatches = 0_u64;
    let mut union = 0_u64;
    for y in 0..height {
        for x in 0..width {
            let actual = is_on(mask, width, height, x, y);
            let inside_rect = x >= cutout.rect.x
                && y >= cutout.rect.y
                && x < cutout.rect.x + cutout.rect.width
                && y < cutout.rect.y + cutout.rect.height;
            let inside_cutout = cutout.cutouts.iter().any(|hole| match hole {
                CutoutShape::Rectangle(rect) => {
                    x >= rect.x
                        && y >= rect.y
                        && x < rect.x + rect.width
                        && y < rect.y + rect.height
                }
                CutoutShape::Ellipse(ellipse) => point_inside_ellipse(x, y, *ellipse, 0.08),
            });
            let expected = inside_rect && !inside_cutout;
            if actual || expected {
                union += 1;
            }
            if actual != expected {
                mismatches += 1;
            }
        }
    }

    union > 0 && mismatches as f64 / union as f64 <= 0.09
}

fn detect_rectangle_behind_ellipse_overlay(
    raw: &[u8],
    width: u32,
    height: u32,
    color_tolerance: u8,
) -> Option<RectangleBehindEllipseOverlay> {
    let seeds = dominant_opaque_color_seeds(raw)
        .into_iter()
        .take(2)
        .collect::<Vec<_>>();
    if seeds.len() < 2 {
        return None;
    }

    let masks = seeds
        .iter()
        .map(|seed| color_family_mask(raw, *seed, color_tolerance))
        .collect::<Vec<_>>();
    let mut best: Option<RectangleBehindEllipseOverlay> = None;

    for base_index in 0..seeds.len() {
        let Some(base_cutout) = detect_rect_with_circle_cutout(&masks[base_index], width, height)
        else {
            continue;
        };
        for foreground_index in 0..seeds.len() {
            if foreground_index == base_index {
                continue;
            }
            let Some(foreground_ellipse) =
                detect_solid_axis_aligned_ellipse(&masks[foreground_index], width, height)
            else {
                continue;
            };
            let Some(confidence) = overlay_ellipse_match_confidence(
                base_cutout.circle,
                foreground_ellipse,
                base_cutout.rect,
            ) else {
                continue;
            };
            let candidate = RectangleBehindEllipseOverlay {
                base_rect: base_cutout.rect,
                base_fill: seeds[base_index],
                foreground_ellipse,
                foreground_fill: seeds[foreground_index],
                confidence,
            };
            if best
                .as_ref()
                .map(|current| candidate.confidence > current.confidence)
                .unwrap_or(true)
            {
                best = Some(candidate);
            }
        }
    }

    best
}

fn detect_rectangle_behind_rectangle_overlay(
    raw: &[u8],
    width: u32,
    height: u32,
    color_tolerance: u8,
) -> Option<RectangleBehindRectangleOverlay> {
    let seeds = dominant_opaque_color_seeds(raw)
        .into_iter()
        .take(2)
        .collect::<Vec<_>>();
    if seeds.len() < 2 {
        return None;
    }

    let masks = seeds
        .iter()
        .map(|seed| color_family_mask(raw, *seed, color_tolerance))
        .collect::<Vec<_>>();
    let mut best: Option<RectangleBehindRectangleOverlay> = None;

    for base_index in 0..seeds.len() {
        let (base_rect, visible) = visible_bounding_rect(&masks[base_index], width, height)?;
        let base_area = u64::from(base_rect.width) * u64::from(base_rect.height);
        if base_area == 0 || visible >= base_area {
            continue;
        }

        for foreground_index in 0..seeds.len() {
            if foreground_index == base_index {
                continue;
            }
            let Some(foreground_rect) =
                detect_solid_axis_aligned_rectangle(&masks[foreground_index], width, height)
            else {
                continue;
            };
            if !rect_strictly_contains_rect(base_rect, foreground_rect, 2) {
                continue;
            }
            let Some(confidence) = overlay_rectangle_match_confidence(
                &masks[base_index],
                width,
                height,
                base_rect,
                foreground_rect,
            ) else {
                continue;
            };
            let candidate = RectangleBehindRectangleOverlay {
                base_rect,
                base_fill: seeds[base_index],
                foreground_rect,
                foreground_fill: seeds[foreground_index],
                confidence,
            };
            if best
                .as_ref()
                .map(|current| candidate.confidence > current.confidence)
                .unwrap_or(true)
            {
                best = Some(candidate);
            }
        }
    }

    best
}

fn detect_ellipse_behind_ellipse_overlay(
    raw: &[u8],
    width: u32,
    height: u32,
    color_tolerance: u8,
) -> Option<EllipseBehindEllipseOverlay> {
    let seeds = dominant_opaque_color_seeds(raw)
        .into_iter()
        .take(2)
        .collect::<Vec<_>>();
    if seeds.len() < 2 {
        return None;
    }

    let masks = seeds
        .iter()
        .map(|seed| color_family_mask(raw, *seed, color_tolerance))
        .collect::<Vec<_>>();
    let mut best: Option<EllipseBehindEllipseOverlay> = None;

    for base_index in 0..seeds.len() {
        let Some(base_ellipse) =
            infer_ellipse_from_visible_overlay_mask(&masks[base_index], width, height)
        else {
            continue;
        };
        for foreground_index in 0..seeds.len() {
            if foreground_index == base_index {
                continue;
            }
            let Some(foreground_ellipse) =
                detect_solid_axis_aligned_ellipse(&masks[foreground_index], width, height)
            else {
                continue;
            };
            let Some(confidence) = overlay_base_ellipse_ellipse_match_confidence(
                &masks[base_index],
                width,
                height,
                base_ellipse,
                foreground_ellipse,
            ) else {
                continue;
            };
            let candidate = EllipseBehindEllipseOverlay {
                base_ellipse,
                base_fill: seeds[base_index],
                foreground_ellipse,
                foreground_fill: seeds[foreground_index],
                confidence,
            };
            if best
                .as_ref()
                .map(|current| candidate.confidence > current.confidence)
                .unwrap_or(true)
            {
                best = Some(candidate);
            }
        }
    }

    best
}

#[cfg(test)]
fn detect_circle_behind_circle_occlusion(
    raw: &[u8],
    width: u32,
    height: u32,
    color_tolerance: u8,
) -> Option<EllipseBehindEllipseOverlay> {
    detect_circle_behind_axis_aligned_ellipse_occlusion(raw, width, height, color_tolerance)
        .filter(|overlay| circle_axis_mismatch(overlay.foreground_ellipse) <= 0.001)
}

fn detect_circle_behind_axis_aligned_ellipse_occlusion(
    raw: &[u8],
    width: u32,
    height: u32,
    color_tolerance: u8,
) -> Option<EllipseBehindEllipseOverlay> {
    let seeds = dominant_opaque_color_seeds(raw)
        .into_iter()
        .take(2)
        .collect::<Vec<_>>();
    if seeds.len() < 2 {
        return None;
    }

    let masks = seeds
        .iter()
        .map(|seed| color_family_mask(raw, *seed, color_tolerance))
        .collect::<Vec<_>>();
    let mut best: Option<EllipseBehindEllipseOverlay> = None;

    for occluder_index in 0..seeds.len() {
        let Some(occluder) =
            detect_solid_axis_aligned_ellipse(&masks[occluder_index], width, height)
        else {
            continue;
        };
        for base_index in 0..seeds.len() {
            if base_index == occluder_index {
                continue;
            }
            let Some(base_circle) =
                infer_circle_occluded_by_circle(&masks[base_index], width, height, occluder)
            else {
                continue;
            };
            let Some(confidence) = circle_occlusion_match_confidence(
                &masks[base_index],
                width,
                height,
                base_circle,
                occluder,
            ) else {
                continue;
            };
            let candidate = EllipseBehindEllipseOverlay {
                base_ellipse: base_circle,
                base_fill: seeds[base_index],
                foreground_ellipse: occluder,
                foreground_fill: seeds[occluder_index],
                confidence,
            };
            if best
                .as_ref()
                .map(|current| candidate.confidence > current.confidence)
                .unwrap_or(true)
            {
                best = Some(candidate);
            }
        }
    }

    best.filter(|overlay| overlay.confidence >= 0.95)
}

fn infer_circle_occluded_by_circle(
    mask: &[u8],
    width: u32,
    height: u32,
    occluder: Ellipse,
) -> Option<Ellipse> {
    let (visible, visible_pixels) = visible_bounding_rect(mask, width, height)?;
    if visible.width < 16 || visible.height < 16 {
        return None;
    }

    let radius = f64::from(visible.height) / 2.0;
    if radius < 8.0 {
        return None;
    }
    let base_circle = Ellipse {
        cx: f64::from(visible.x) + radius,
        cy: f64::from(visible.y) + radius,
        rx: radius,
        ry: radius,
    };
    if (base_circle.cy - occluder.cy).abs() > 2.0 || occluder.cx <= base_circle.cx {
        return None;
    }

    let base_right = base_circle.cx + base_circle.rx;
    let occluder_right = occluder.cx + occluder.rx;
    if occluder_right <= base_right + 2.0 {
        return None;
    }
    let center_distance = (occluder.cx - base_circle.cx).abs();
    if center_distance >= base_circle.rx + occluder.rx
        || center_distance <= (base_circle.rx - occluder.rx).abs()
    {
        return None;
    }

    let visible_ratio =
        visible_pixels as f64 / (std::f64::consts::PI * base_circle.rx * base_circle.ry);
    (0.45..=0.92)
        .contains(&visible_ratio)
        .then_some(base_circle)
}

fn circle_occlusion_match_confidence(
    base_mask: &[u8],
    width: u32,
    height: u32,
    base_circle: Ellipse,
    occluder: Ellipse,
) -> Option<f64> {
    let left = (base_circle.cx - base_circle.rx).floor().max(0.0) as u32;
    let top = (base_circle.cy - base_circle.ry).floor().max(0.0) as u32;
    let right = (base_circle.cx + base_circle.rx)
        .ceil()
        .min(f64::from(width)) as u32;
    let bottom = (base_circle.cy + base_circle.ry)
        .ceil()
        .min(f64::from(height)) as u32;
    let mut mismatches = 0_u64;
    let mut union = 0_u64;
    let mut occluded_area = 0_u64;

    for y in top..bottom {
        for x in left..right {
            let base_delta = (ellipse_equation_value(x, y, base_circle) - 1.0).abs();
            let occluder_delta = (ellipse_equation_value(x, y, occluder) - 1.0).abs();
            if base_delta <= 0.04 || occluder_delta <= 0.04 {
                continue;
            }
            let inside_base = point_inside_ellipse(x, y, base_circle, 0.0);
            let inside_occluder = point_inside_ellipse(x, y, occluder, 0.0);
            if inside_base && inside_occluder {
                occluded_area += 1;
            }
            let actual = is_on(base_mask, width, height, x, y);
            let expected = inside_base && !inside_occluder;
            if actual || expected {
                union += 1;
            }
            if actual != expected {
                mismatches += 1;
            }
        }
    }

    if union == 0 || occluded_area < 64 {
        return None;
    }
    let mismatch_ratio = mismatches as f64 / union as f64;
    (mismatch_ratio <= 0.03).then_some(1.0 - mismatch_ratio)
}

fn ellipse_equation_value(x: u32, y: u32, ellipse: Ellipse) -> f64 {
    let px = (f64::from(x) + 0.5 - ellipse.cx) / ellipse.rx;
    let py = (f64::from(y) + 0.5 - ellipse.cy) / ellipse.ry;
    px * px + py * py
}

fn detect_ellipse_behind_rectangle_overlay(
    raw: &[u8],
    width: u32,
    height: u32,
    color_tolerance: u8,
) -> Option<EllipseBehindRectangleOverlay> {
    let seeds = dominant_opaque_color_seeds(raw)
        .into_iter()
        .take(2)
        .collect::<Vec<_>>();
    if seeds.len() < 2 {
        return None;
    }

    let masks = seeds
        .iter()
        .map(|seed| color_family_mask(raw, *seed, color_tolerance))
        .collect::<Vec<_>>();
    let mut best: Option<EllipseBehindRectangleOverlay> = None;

    for base_index in 0..seeds.len() {
        let Some(base_ellipse) =
            infer_ellipse_from_visible_overlay_mask(&masks[base_index], width, height)
        else {
            continue;
        };
        for foreground_index in 0..seeds.len() {
            if foreground_index == base_index {
                continue;
            }
            let Some(foreground_rect) =
                detect_solid_axis_aligned_rectangle(&masks[foreground_index], width, height)
            else {
                continue;
            };
            let Some(confidence) = overlay_base_ellipse_rectangle_match_confidence(
                &masks[base_index],
                width,
                height,
                base_ellipse,
                foreground_rect,
            ) else {
                continue;
            };
            let candidate = EllipseBehindRectangleOverlay {
                base_ellipse,
                base_fill: seeds[base_index],
                foreground_rect,
                foreground_fill: seeds[foreground_index],
                confidence,
            };
            if best
                .as_ref()
                .map(|current| candidate.confidence > current.confidence)
                .unwrap_or(true)
            {
                best = Some(candidate);
            }
        }
    }

    best
}

fn detect_ellipse_behind_polygon_overlay(
    raw: &[u8],
    width: u32,
    height: u32,
    color_tolerance: u8,
) -> Option<EllipseBehindPolygonOverlay> {
    let seeds = dominant_opaque_color_seeds(raw)
        .into_iter()
        .take(2)
        .collect::<Vec<_>>();
    if seeds.len() < 2 {
        return None;
    }

    let masks = seeds
        .iter()
        .map(|seed| color_family_mask(raw, *seed, color_tolerance))
        .collect::<Vec<_>>();
    let mut best: Option<EllipseBehindPolygonOverlay> = None;

    for base_index in 0..seeds.len() {
        let Some(base_ellipse) =
            infer_ellipse_from_visible_overlay_mask(&masks[base_index], width, height)
        else {
            continue;
        };
        for foreground_index in 0..seeds.len() {
            if foreground_index == base_index {
                continue;
            }
            let Some(foreground_polygon) =
                detect_foreground_overlay_polygon(&masks[foreground_index], width, height)
            else {
                continue;
            };
            let Some(confidence) = overlay_base_ellipse_polygon_match_confidence(
                &masks[base_index],
                width,
                height,
                base_ellipse,
                &foreground_polygon,
            ) else {
                continue;
            };
            let candidate = EllipseBehindPolygonOverlay {
                base_ellipse,
                base_fill: seeds[base_index],
                foreground_polygon,
                foreground_fill: seeds[foreground_index],
                confidence,
            };
            if best
                .as_ref()
                .map(|current| candidate.confidence > current.confidence)
                .unwrap_or(true)
            {
                best = Some(candidate);
            }
        }
    }

    best
}

fn infer_ellipse_from_visible_overlay_mask(
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<Ellipse> {
    let (rect, visible) = visible_bounding_rect(mask, width, height)?;
    if rect.width < 16 || rect.height < 16 {
        return None;
    }
    let ellipse = Ellipse {
        cx: f64::from(rect.x) + f64::from(rect.width) / 2.0,
        cy: f64::from(rect.y) + f64::from(rect.height) / 2.0,
        rx: f64::from(rect.width) / 2.0,
        ry: f64::from(rect.height) / 2.0,
    };
    let visible_ratio = visible as f64 / (std::f64::consts::PI * ellipse.rx * ellipse.ry);
    (0.45..=0.96).contains(&visible_ratio).then_some(ellipse)
}

fn overlay_base_ellipse_ellipse_match_confidence(
    base_mask: &[u8],
    width: u32,
    height: u32,
    base_ellipse: Ellipse,
    foreground_ellipse: Ellipse,
) -> Option<f64> {
    overlay_base_ellipse_match_confidence(base_mask, width, height, base_ellipse, |x, y| {
        point_inside_ellipse(x, y, foreground_ellipse, 0.06)
    })
}

fn overlay_base_ellipse_rectangle_match_confidence(
    base_mask: &[u8],
    width: u32,
    height: u32,
    base_ellipse: Ellipse,
    foreground_rect: Rect,
) -> Option<f64> {
    overlay_base_ellipse_match_confidence(base_mask, width, height, base_ellipse, |x, y| {
        point_in_rect(x, y, foreground_rect)
    })
}

fn overlay_base_ellipse_polygon_match_confidence(
    base_mask: &[u8],
    width: u32,
    height: u32,
    base_ellipse: Ellipse,
    foreground_polygon: &[Point],
) -> Option<f64> {
    let left = (base_ellipse.cx - base_ellipse.rx).floor().max(0.0) as u32;
    let top = (base_ellipse.cy - base_ellipse.ry).floor().max(0.0) as u32;
    let right = (base_ellipse.cx + base_ellipse.rx)
        .ceil()
        .min(f64::from(width)) as u32;
    let bottom = (base_ellipse.cy + base_ellipse.ry)
        .ceil()
        .min(f64::from(height)) as u32;
    let mut mismatches = 0_u64;
    let mut union = 0_u64;
    let mut occluded_area = 0_u64;

    for y in top..bottom {
        for x in left..right {
            let px = f64::from(x) + 0.5;
            let py = f64::from(y) + 0.5;
            if polygon_border_distance(px, py, foreground_polygon) <= 1.0 {
                continue;
            }
            let inside_base = point_inside_ellipse(x, y, base_ellipse, 0.06);
            let inside_foreground = point_inside_polygon(px, py, foreground_polygon);
            if inside_base && inside_foreground {
                occluded_area += 1;
            }
            let actual = is_on(base_mask, width, height, x, y);
            let expected = inside_base && !inside_foreground;
            if actual || expected {
                union += 1;
            }
            if actual != expected {
                mismatches += 1;
            }
        }
    }

    if union == 0 || occluded_area < 64 {
        return None;
    }
    let mismatch_ratio = mismatches as f64 / union as f64;
    (mismatch_ratio <= 0.09).then_some(1.0 - mismatch_ratio)
}

fn overlay_base_ellipse_match_confidence(
    base_mask: &[u8],
    width: u32,
    height: u32,
    base_ellipse: Ellipse,
    foreground_contains: impl Fn(u32, u32) -> bool,
) -> Option<f64> {
    let left = (base_ellipse.cx - base_ellipse.rx).floor().max(0.0) as u32;
    let top = (base_ellipse.cy - base_ellipse.ry).floor().max(0.0) as u32;
    let right = (base_ellipse.cx + base_ellipse.rx)
        .ceil()
        .min(f64::from(width)) as u32;
    let bottom = (base_ellipse.cy + base_ellipse.ry)
        .ceil()
        .min(f64::from(height)) as u32;
    let mut mismatches = 0_u64;
    let mut union = 0_u64;
    let mut occluded_area = 0_u64;

    for y in top..bottom {
        for x in left..right {
            let inside_base = point_inside_ellipse(x, y, base_ellipse, 0.06);
            let inside_foreground = foreground_contains(x, y);
            if inside_base && inside_foreground {
                occluded_area += 1;
            }
            let actual = is_on(base_mask, width, height, x, y);
            let expected = inside_base && !inside_foreground;
            if actual || expected {
                union += 1;
            }
            if actual != expected {
                mismatches += 1;
            }
        }
    }

    if union == 0 || occluded_area < 64 {
        return None;
    }
    let mismatch_ratio = mismatches as f64 / union as f64;
    (mismatch_ratio <= 0.09).then_some(1.0 - mismatch_ratio)
}

fn detect_rectangle_behind_polygon_overlay(
    raw: &[u8],
    width: u32,
    height: u32,
    color_tolerance: u8,
) -> Option<RectangleBehindPolygonOverlay> {
    let seeds = dominant_opaque_color_seeds(raw)
        .into_iter()
        .take(2)
        .collect::<Vec<_>>();
    if seeds.len() < 2 {
        return None;
    }

    let masks = seeds
        .iter()
        .map(|seed| color_family_mask(raw, *seed, color_tolerance))
        .collect::<Vec<_>>();
    let mut best: Option<RectangleBehindPolygonOverlay> = None;

    for base_index in 0..seeds.len() {
        let (base_rect, visible) = visible_bounding_rect(&masks[base_index], width, height)?;
        let base_area = u64::from(base_rect.width) * u64::from(base_rect.height);
        if base_area == 0 || visible >= base_area {
            continue;
        }

        for foreground_index in 0..seeds.len() {
            if foreground_index == base_index {
                continue;
            }
            let Some(foreground_polygon) =
                detect_foreground_overlay_polygon(&masks[foreground_index], width, height)
            else {
                continue;
            };
            let Some(foreground_bounds) = polygon_bounds(&foreground_polygon) else {
                continue;
            };
            if !rect_strictly_contains_rect(base_rect, foreground_bounds, 2) {
                continue;
            }
            let Some(confidence) = overlay_polygon_match_confidence(
                &masks[base_index],
                width,
                height,
                base_rect,
                &foreground_polygon,
            ) else {
                continue;
            };
            let candidate = RectangleBehindPolygonOverlay {
                base_rect,
                base_fill: seeds[base_index],
                foreground_polygon,
                foreground_fill: seeds[foreground_index],
                confidence,
            };
            if best
                .as_ref()
                .map(|current| candidate.confidence > current.confidence)
                .unwrap_or(true)
            {
                best = Some(candidate);
            }
        }
    }

    best
}

fn detect_foreground_overlay_polygon(mask: &[u8], width: u32, height: u32) -> Option<Vec<Point>> {
    detect_upright_triangle(mask, width, height)
        .or_else(|| detect_upright_pentagon(mask, width, height))
        .or_else(|| detect_upright_hexagon(mask, width, height))
        .or_else(|| detect_upright_star(mask, width, height))
        .or_else(|| detect_simple_polygon(mask, width, height, 10))
}

fn rect_strictly_contains_rect(outer: Rect, inner: Rect, margin: u32) -> bool {
    let Some(min_x) = outer.x.checked_add(margin) else {
        return false;
    };
    let Some(min_y) = outer.y.checked_add(margin) else {
        return false;
    };
    let Some(max_x) = outer
        .x
        .checked_add(outer.width)
        .and_then(|value| value.checked_sub(margin))
    else {
        return false;
    };
    let Some(max_y) = outer
        .y
        .checked_add(outer.height)
        .and_then(|value| value.checked_sub(margin))
    else {
        return false;
    };
    let Some(inner_max_x) = inner.x.checked_add(inner.width) else {
        return false;
    };
    let Some(inner_max_y) = inner.y.checked_add(inner.height) else {
        return false;
    };

    inner.x >= min_x && inner.y >= min_y && inner_max_x <= max_x && inner_max_y <= max_y
}

fn overlay_rectangle_match_confidence(
    base_mask: &[u8],
    width: u32,
    height: u32,
    base_rect: Rect,
    foreground_rect: Rect,
) -> Option<f64> {
    let mut mismatches = 0_u64;
    let mut union = 0_u64;

    for y in base_rect.y..(base_rect.y + base_rect.height) {
        for x in base_rect.x..(base_rect.x + base_rect.width) {
            let actual = is_on(base_mask, width, height, x, y);
            let expected = !point_in_rect(x, y, foreground_rect);
            if actual || expected {
                union += 1;
            }
            if actual != expected {
                mismatches += 1;
            }
        }
    }

    if union == 0 {
        return None;
    }
    let mismatch_ratio = mismatches as f64 / union as f64;
    (mismatch_ratio <= 0.01).then_some(1.0 - mismatch_ratio)
}

fn overlay_polygon_match_confidence(
    base_mask: &[u8],
    width: u32,
    height: u32,
    base_rect: Rect,
    foreground_polygon: &[Point],
) -> Option<f64> {
    let mut mismatches = 0_u64;
    let mut union = 0_u64;

    for y in base_rect.y..(base_rect.y + base_rect.height) {
        for x in base_rect.x..(base_rect.x + base_rect.width) {
            let px = f64::from(x) + 0.5;
            let py = f64::from(y) + 0.5;
            if polygon_border_distance(px, py, foreground_polygon) <= 1.0 {
                continue;
            }
            let actual = is_on(base_mask, width, height, x, y);
            let expected = !point_inside_polygon(px, py, foreground_polygon);
            if actual || expected {
                union += 1;
            }
            if actual != expected {
                mismatches += 1;
            }
        }
    }

    if union == 0 {
        return None;
    }
    let mismatch_ratio = mismatches as f64 / union as f64;
    (mismatch_ratio <= 0.015).then_some(1.0 - mismatch_ratio)
}

fn point_in_rect(x: u32, y: u32, rect: Rect) -> bool {
    x >= rect.x && y >= rect.y && x < rect.x + rect.width && y < rect.y + rect.height
}

fn overlay_ellipse_match_confidence(
    cutout_ellipse: Ellipse,
    foreground_ellipse: Ellipse,
    base_rect: Rect,
) -> Option<f64> {
    let center_delta = ((cutout_ellipse.cx - foreground_ellipse.cx).powi(2)
        + (cutout_ellipse.cy - foreground_ellipse.cy).powi(2))
    .sqrt();
    let axis_delta = (cutout_ellipse.rx - foreground_ellipse.rx)
        .abs()
        .max((cutout_ellipse.ry - foreground_ellipse.ry).abs());
    if center_delta > 2.0 || axis_delta > 2.0 {
        return None;
    }
    if foreground_ellipse.cx - foreground_ellipse.rx < f64::from(base_rect.x) + 1.0
        || foreground_ellipse.cy - foreground_ellipse.ry < f64::from(base_rect.y) + 1.0
        || foreground_ellipse.cx + foreground_ellipse.rx
            > f64::from(base_rect.x + base_rect.width) - 1.0
        || foreground_ellipse.cy + foreground_ellipse.ry
            > f64::from(base_rect.y + base_rect.height) - 1.0
    {
        return None;
    }

    Some((1.0 - (center_delta + axis_delta) / 8.0).clamp(0.0, 1.0))
}

fn detect_ellipse_behind_rectangle_occlusion(
    raw: &[u8],
    width: u32,
    height: u32,
    color_tolerance: u8,
) -> Option<EllipseBehindRectOcclusion> {
    best_ellipse_behind_rectangle_occlusion(raw, width, height, color_tolerance)
        .filter(|occlusion| occlusion.confidence >= 0.985)
}

fn best_ellipse_behind_rectangle_occlusion(
    raw: &[u8],
    width: u32,
    height: u32,
    color_tolerance: u8,
) -> Option<EllipseBehindRectOcclusion> {
    let seeds = dominant_opaque_color_seeds(raw);
    if seeds.len() != 2 {
        return None;
    }

    let masks = seeds
        .iter()
        .map(|seed| color_family_mask(raw, *seed, color_tolerance))
        .collect::<Vec<_>>();
    let mut best: Option<EllipseBehindRectOcclusion> = None;

    for rect_index in 0..seeds.len() {
        let Some(occluder) = detect_solid_axis_aligned_rectangle(&masks[rect_index], width, height)
        else {
            continue;
        };
        for circle_index in 0..seeds.len() {
            if circle_index == rect_index {
                continue;
            }
            let Some(ellipse) =
                infer_ellipse_occluded_by_rectangle(&masks[circle_index], width, height, occluder)
            else {
                continue;
            };
            let confidence = occluded_ellipse_visible_confidence(
                &masks[circle_index],
                width,
                height,
                ellipse,
                occluder,
            )?;
            let candidate = EllipseBehindRectOcclusion {
                ellipse,
                ellipse_fill: seeds[circle_index],
                occluder,
                occluder_fill: seeds[rect_index],
                confidence,
            };
            if best
                .as_ref()
                .map(|current| candidate.confidence > current.confidence)
                .unwrap_or(true)
            {
                best = Some(candidate);
            }
        }
    }

    best
}

fn infer_ellipse_occluded_by_rectangle(
    mask: &[u8],
    width: u32,
    height: u32,
    occluder: Rect,
) -> Option<Ellipse> {
    let (visible, visible_pixels) = visible_bounding_rect(mask, width, height)?;
    if visible.width < 16 || visible.height < 16 {
        return None;
    }

    let visible_right = visible.x + visible.width;
    if visible_right.abs_diff(occluder.x) > 2 {
        return None;
    }
    if visible.y < occluder.y.saturating_sub(2)
        || visible.y + visible.height > occluder.y + occluder.height + 2
    {
        return None;
    }

    let rx = f64::from(occluder.x.saturating_sub(visible.x));
    let ry = f64::from(visible.height) / 2.0;
    if rx < 8.0 || ry < 8.0 || (f64::from(visible.width) - rx).abs() > 2.0 {
        return None;
    }

    let ellipse = Ellipse {
        cx: f64::from(occluder.x),
        cy: f64::from(visible.y) + ry,
        rx,
        ry,
    };
    let inferred_left = ellipse.cx - ellipse.rx;
    if (inferred_left - f64::from(visible.x)).abs() > 2.0 {
        return None;
    }

    let visible_ratio = visible_pixels as f64 / (std::f64::consts::PI * rx * ry);
    if !(0.44..=0.56).contains(&visible_ratio) {
        return None;
    }

    Some(ellipse)
}

fn occluded_ellipse_visible_confidence(
    mask: &[u8],
    width: u32,
    height: u32,
    ellipse: Ellipse,
    occluder: Rect,
) -> Option<f64> {
    let mut mismatches = 0_u64;
    let mut union = 0_u64;
    for y in 0..height {
        for x in 0..width {
            let actual = is_on(mask, width, height, x, y);
            let inside_occluder = x >= occluder.x
                && y >= occluder.y
                && x < occluder.x + occluder.width
                && y < occluder.y + occluder.height;
            let expected = point_inside_ellipse(x, y, ellipse, 0.0) && !inside_occluder;
            if actual || expected {
                union += 1;
            }
            if actual != expected {
                mismatches += 1;
            }
        }
    }

    (union > 0).then_some(1.0 - mismatches as f64 / union as f64)
}

fn point_from_f64(x: f64, y: f64) -> Point {
    Point {
        x: x.round().max(0.0) as u32,
        y: y.round().max(0.0) as u32,
    }
}

fn detect_solid_axis_aligned_ellipse(mask: &[u8], width: u32, height: u32) -> Option<Ellipse> {
    let (rect, visible) = visible_bounding_rect(mask, width, height)?;
    if rect.width < 8 || rect.height < 8 {
        return None;
    }

    let ellipse = Ellipse {
        cx: f64::from(rect.x) + f64::from(rect.width) / 2.0,
        cy: f64::from(rect.y) + f64::from(rect.height) / 2.0,
        rx: f64::from(rect.width) / 2.0,
        ry: f64::from(rect.height) / 2.0,
    };

    let mut mismatches = 0_u64;
    let mut union = 0_u64;
    for y in rect.y..(rect.y + rect.height) {
        for x in rect.x..(rect.x + rect.width) {
            let actual = is_on(mask, width, height, x, y);
            let expected = point_inside_ellipse(x, y, ellipse, 0.06);
            if actual || expected {
                union += 1;
            }
            if actual != expected {
                mismatches += 1;
            }
        }
    }

    if union == 0 {
        return None;
    }

    let mismatch_ratio = mismatches as f64 / union as f64;
    let max_mismatch_ratio = if rect.width < 64 || rect.height < 64 {
        0.09
    } else {
        0.08
    };
    let fill_ratio = visible as f64 / (f64::from(rect.width) * f64::from(rect.height));
    let is_small_ellipse = rect.width.max(rect.height) <= 24
        && mismatch_ratio <= 0.19
        && (0.68..=0.86).contains(&fill_ratio);
    if (mismatch_ratio <= max_mismatch_ratio && (0.65..=0.86).contains(&fill_ratio))
        || is_small_ellipse
    {
        Some(ellipse)
    } else {
        None
    }
}

fn detect_concentric_circle_ring(mask: &[u8], width: u32, height: u32) -> Option<CircleRing> {
    let loops = trace_mask_to_point_loops(mask, width, height);
    if loops.len() != 2 {
        return None;
    }

    let mut circles: Vec<Ellipse> = loops
        .iter()
        .filter_map(|points| circle_from_loop_bounds(points))
        .collect();
    if circles.len() != 2 {
        return None;
    }
    circles.sort_by(|left, right| {
        (right.rx * right.ry)
            .partial_cmp(&(left.rx * left.ry))
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let outer = circles[0];
    let inner = circles[1];
    if outer.rx <= inner.rx || inner.rx < 2.0 {
        return None;
    }
    let center_distance = ((outer.cx - inner.cx).powi(2) + (outer.cy - inner.cy).powi(2)).sqrt();
    if center_distance > 1.0 {
        return None;
    }

    let ring = CircleRing {
        cx: (outer.cx + inner.cx) / 2.0,
        cy: (outer.cy + inner.cy) / 2.0,
        outer_r: (outer.rx + outer.ry) / 2.0,
        inner_r: (inner.rx + inner.ry) / 2.0,
    };
    if circle_axis_mismatch(outer) > 0.02 || circle_axis_mismatch(inner) > 0.02 {
        return None;
    }

    let mut mismatches = 0_u64;
    let mut checked = 0_u64;
    for y in 0..height {
        for x in 0..width {
            if let Some(expected) = point_inside_circle_ring_core(x, y, ring, 0.75) {
                checked += 1;
                if is_on(mask, width, height, x, y) != expected {
                    mismatches += 1;
                }
            }
        }
    }
    if checked == 0 {
        return None;
    }
    let mismatch_ratio = mismatches as f64 / checked as f64;
    if mismatch_ratio <= 0.01 {
        Some(ring)
    } else {
        None
    }
}

fn circle_from_loop_bounds(points: &[Point]) -> Option<Ellipse> {
    if points.is_empty() {
        return None;
    }
    let min_x = points.iter().map(|point| point.x).min()?;
    let min_y = points.iter().map(|point| point.y).min()?;
    let max_x = points.iter().map(|point| point.x).max()?;
    let max_y = points.iter().map(|point| point.y).max()?;
    let width = max_x - min_x;
    let height = max_y - min_y;
    if width < 4 || height < 4 {
        return None;
    }
    Some(Ellipse {
        cx: f64::from(min_x) + f64::from(width) / 2.0,
        cy: f64::from(min_y) + f64::from(height) / 2.0,
        rx: f64::from(width) / 2.0,
        ry: f64::from(height) / 2.0,
    })
}

fn circle_axis_mismatch(circle: Ellipse) -> f64 {
    (circle.rx - circle.ry).abs() / circle.rx.max(circle.ry)
}

fn polygon_matches_mask(
    mask: &[u8],
    width: u32,
    height: u32,
    polygon: &[Point],
    border_tolerance_px: f64,
    max_mismatch_ratio: f64,
) -> bool {
    let mut mismatches = 0_u64;
    let mut checked = 0_u64;
    for y in 0..height {
        for x in 0..width {
            let px = f64::from(x) + 0.5;
            let py = f64::from(y) + 0.5;
            if polygon_border_distance(px, py, polygon) <= border_tolerance_px {
                continue;
            }
            checked += 1;
            if is_on(mask, width, height, x, y) != point_inside_polygon(px, py, polygon) {
                mismatches += 1;
            }
        }
    }
    checked > 0 && (mismatches as f64 / checked as f64) <= max_mismatch_ratio
}

fn polygon_border_distance(px: f64, py: f64, polygon: &[Point]) -> f64 {
    (0..polygon.len())
        .map(|index| {
            let start = polygon[index];
            let end = polygon[(index + 1) % polygon.len()];
            point_segment_distance(px, py, start, end)
        })
        .fold(f64::INFINITY, f64::min)
}

fn point_segment_distance(px: f64, py: f64, start: Point, end: Point) -> f64 {
    let sx = f64::from(start.x);
    let sy = f64::from(start.y);
    let ex = f64::from(end.x);
    let ey = f64::from(end.y);
    let dx = ex - sx;
    let dy = ey - sy;
    let length_sq = dx * dx + dy * dy;
    if length_sq < f64::EPSILON {
        return ((px - sx).powi(2) + (py - sy).powi(2)).sqrt();
    }
    let t = (((px - sx) * dx + (py - sy) * dy) / length_sq).clamp(0.0, 1.0);
    let closest_x = sx + t * dx;
    let closest_y = sy + t * dy;
    ((px - closest_x).powi(2) + (py - closest_y).powi(2)).sqrt()
}

fn point_inside_polygon(px: f64, py: f64, polygon: &[Point]) -> bool {
    let mut inside = false;
    let mut previous = polygon[polygon.len() - 1];
    for current in polygon {
        let current_y = f64::from(current.y);
        let previous_y = f64::from(previous.y);
        let current_x = f64::from(current.x);
        let previous_x = f64::from(previous.x);
        if (current_y > py) != (previous_y > py) {
            let x_intersection =
                (previous_x - current_x) * (py - current_y) / (previous_y - current_y) + current_x;
            if px < x_intersection {
                inside = !inside;
            }
        }
        previous = *current;
    }
    inside
}

fn visible_bounding_rect(mask: &[u8], width: u32, height: u32) -> Option<(Rect, u64)> {
    let mut min_x = width;
    let mut min_y = height;
    let mut max_x = 0;
    let mut max_y = 0;
    let mut visible = 0_u64;

    for y in 0..height {
        for x in 0..width {
            if is_on(mask, width, height, x, y) {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
                visible += 1;
            }
        }
    }

    if visible == 0 {
        return None;
    }

    Some((
        Rect {
            x: min_x,
            y: min_y,
            width: max_x - min_x + 1,
            height: max_y - min_y + 1,
        },
        visible,
    ))
}

fn point_inside_ellipse(x: u32, y: u32, ellipse: Ellipse, tolerance: f64) -> bool {
    let px = (f64::from(x) + 0.5 - ellipse.cx) / ellipse.rx;
    let py = (f64::from(y) + 0.5 - ellipse.cy) / ellipse.ry;
    px * px + py * py <= 1.0 + tolerance
}

fn point_inside_circle_ring_core(
    x: u32,
    y: u32,
    ring: CircleRing,
    border_tolerance_px: f64,
) -> Option<bool> {
    let px = f64::from(x) + 0.5 - ring.cx;
    let py = f64::from(y) + 0.5 - ring.cy;
    let distance = (px * px + py * py).sqrt();
    if distance <= ring.outer_r - border_tolerance_px
        && distance >= ring.inner_r + border_tolerance_px
    {
        Some(true)
    } else if distance > ring.outer_r + border_tolerance_px
        || distance < ring.inner_r - border_tolerance_px
    {
        Some(false)
    } else {
        None
    }
}

fn point_inside_rounded_rect(x: u32, y: u32, rounded_rect: RoundedRect, tolerance: f64) -> bool {
    let rect = rounded_rect.rect;
    let px = f64::from(x) + 0.5;
    let py = f64::from(y) + 0.5;
    let left = f64::from(rect.x);
    let top = f64::from(rect.y);
    let right = f64::from(rect.x + rect.width);
    let bottom = f64::from(rect.y + rect.height);
    let rx = rounded_rect.rx.min(f64::from(rect.width) / 2.0);
    let ry = rounded_rect.ry.min(f64::from(rect.height) / 2.0);

    if px < left || px > right || py < top || py > bottom {
        return false;
    }

    let center_x = if px < left + rx {
        left + rx
    } else if px > right - rx {
        right - rx
    } else {
        px
    };
    let center_y = if py < top + ry {
        top + ry
    } else if py > bottom - ry {
        bottom - ry
    } else {
        py
    };
    let dx = (px - center_x) / rx;
    let dy = (py - center_y) / ry;
    dx * dx + dy * dy <= 1.0 + tolerance
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TracedPath {
    pub data: String,
    pub node_count: u32,
    bounds: Rect,
}

pub fn trace_mask_to_svg_paths(mask: &[u8], width: u32, height: u32) -> Vec<TracedPath> {
    trace_mask_to_svg_paths_with_simplification(mask, width, height, None)
}

fn trace_mask_to_svg_paths_with_simplification(
    mask: &[u8],
    width: u32,
    height: u32,
    simplification_tolerance: Option<f64>,
) -> Vec<TracedPath> {
    debug_assert_eq!(mask.len(), (width * height) as usize);
    trace_mask_to_point_loops(mask, width, height)
        .into_iter()
        .filter(|points| points.len() >= 3)
        .map(|points| {
            let collinear_simplified = simplify_collinear(points);
            let simplified = simplification_tolerance
                .filter(|tolerance| *tolerance > 0.0)
                .map(|tolerance| simplify_polygon(collinear_simplified.clone(), tolerance))
                .filter(|simplified| simplified.len() >= 3)
                .unwrap_or(collinear_simplified);
            TracedPath {
                data: points_to_svg_path(&simplified),
                node_count: simplified.len() as u32,
                bounds: point_bounds(&simplified),
            }
        })
        .collect()
}

fn point_bounds(points: &[Point]) -> Rect {
    let mut min_x = u32::MAX;
    let mut min_y = u32::MAX;
    let mut max_x = 0;
    let mut max_y = 0;
    for point in points {
        min_x = min_x.min(point.x);
        min_y = min_y.min(point.y);
        max_x = max_x.max(point.x);
        max_y = max_y.max(point.y);
    }
    Rect {
        x: min_x,
        y: min_y,
        width: max_x.saturating_sub(min_x),
        height: max_y.saturating_sub(min_y),
    }
}

fn trace_mask_to_point_loops(mask: &[u8], width: u32, height: u32) -> Vec<Vec<Point>> {
    debug_assert_eq!(mask.len(), (width * height) as usize);
    let mut edges = contour_edges(mask, width, height);

    let mut loops = vec![];
    while let Some(start) = edges.keys().next().copied() {
        let mut points = vec![start];
        let mut current = start;
        while let Some(next) = pop_edge(&mut edges, current) {
            current = next;
            if current == start {
                break;
            }
            points.push(current);
        }
        if points.len() >= 3 {
            loops.push(points);
        }
    }
    loops
}

fn contour_edges(mask: &[u8], width: u32, height: u32) -> BTreeMap<Point, Vec<Point>> {
    let mut edges: BTreeMap<Point, Vec<Point>> = BTreeMap::new();

    for y in 0..height {
        for x in 0..width {
            if !is_on(mask, width, height, x, y) {
                continue;
            }

            if x == 0 || !is_on(mask, width, height, x - 1, y) {
                push_edge(&mut edges, Point { x, y: y + 1 }, Point { x, y });
            }
            if y == 0 || !is_on(mask, width, height, x, y - 1) {
                push_edge(&mut edges, Point { x, y }, Point { x: x + 1, y });
            }
            if x + 1 == width || !is_on(mask, width, height, x + 1, y) {
                push_edge(
                    &mut edges,
                    Point { x: x + 1, y },
                    Point { x: x + 1, y: y + 1 },
                );
            }
            if y + 1 == height || !is_on(mask, width, height, x, y + 1) {
                push_edge(
                    &mut edges,
                    Point { x: x + 1, y: y + 1 },
                    Point { x, y: y + 1 },
                );
            }
        }
    }

    edges
}

fn is_on(mask: &[u8], width: u32, height: u32, x: u32, y: u32) -> bool {
    if x >= width || y >= height {
        return false;
    }
    mask[(y * width + x) as usize] != 0
}

fn push_edge(edges: &mut BTreeMap<Point, Vec<Point>>, from: Point, to: Point) {
    edges.entry(from).or_default().push(to);
}

fn pop_edge(edges: &mut BTreeMap<Point, Vec<Point>>, from: Point) -> Option<Point> {
    let targets = edges.get_mut(&from)?;
    let next = targets.pop();
    if targets.is_empty() {
        edges.remove(&from);
    }
    next
}

fn simplify_collinear(points: Vec<Point>) -> Vec<Point> {
    if points.len() < 3 {
        return points;
    }

    let mut simplified = Vec::with_capacity(points.len());
    for index in 0..points.len() {
        let prev = points[(index + points.len() - 1) % points.len()];
        let current = points[index];
        let next = points[(index + 1) % points.len()];
        let a = (
            current.x as i64 - prev.x as i64,
            current.y as i64 - prev.y as i64,
        );
        let b = (
            next.x as i64 - current.x as i64,
            next.y as i64 - current.y as i64,
        );
        if a.0 * b.1 != a.1 * b.0 {
            simplified.push(current);
        }
    }
    simplified
}

fn simplify_polygon(points: Vec<Point>, tolerance: f64) -> Vec<Point> {
    let points = simplify_collinear(points);
    if points.len() <= 3 {
        return points;
    }

    let anchor = lowest_then_leftmost_point_index(&points);
    let mut open = Vec::with_capacity(points.len() + 1);
    open.extend_from_slice(&points[anchor..]);
    open.extend_from_slice(&points[..=anchor]);
    let simplified = rdp_points(&open, tolerance);
    simplified[..simplified.len().saturating_sub(1)].to_vec()
}

fn lowest_then_leftmost_point_index(points: &[Point]) -> usize {
    points
        .iter()
        .enumerate()
        .max_by_key(|(_, point)| (point.y, std::cmp::Reverse(point.x)))
        .map(|(index, _)| index)
        .unwrap_or(0)
}

fn rdp_points(points: &[Point], tolerance: f64) -> Vec<Point> {
    if points.len() <= 2 {
        return points.to_vec();
    }

    let first = points[0];
    let last = points[points.len() - 1];
    let mut max_distance = 0.0;
    let mut split_index = 0;
    for (index, point) in points
        .iter()
        .enumerate()
        .skip(1)
        .take(points.len().saturating_sub(2))
    {
        let distance = point_line_distance(*point, first, last);
        if distance > max_distance {
            max_distance = distance;
            split_index = index;
        }
    }

    if max_distance <= tolerance {
        vec![first, last]
    } else {
        let mut left = rdp_points(&points[..=split_index], tolerance);
        let right = rdp_points(&points[split_index..], tolerance);
        left.pop();
        left.extend(right);
        left
    }
}

fn point_line_distance(point: Point, start: Point, end: Point) -> f64 {
    let px = f64::from(point.x);
    let py = f64::from(point.y);
    let sx = f64::from(start.x);
    let sy = f64::from(start.y);
    let ex = f64::from(end.x);
    let ey = f64::from(end.y);
    let dx = ex - sx;
    let dy = ey - sy;
    if dx.abs() < f64::EPSILON && dy.abs() < f64::EPSILON {
        return ((px - sx).powi(2) + (py - sy).powi(2)).sqrt();
    }
    ((dy * px - dx * py + ex * sy - ey * sx).abs()) / (dx * dx + dy * dy).sqrt()
}

fn points_to_svg_path(points: &[Point]) -> String {
    let mut path = format!("M {} {}", points[0].x, points[0].y);
    for point in &points[1..] {
        path.push_str(&format!(" L {} {}", point.x, point.y));
    }
    path.push_str(" Z");
    path
}

fn dominant_visible_color(raw: &[u8]) -> Option<[u8; 4]> {
    let mut counts: BTreeMap<[u8; 4], u64> = BTreeMap::new();
    for pixel in raw.chunks_exact(4) {
        if pixel[3] == 0 {
            continue;
        }
        *counts
            .entry([pixel[0], pixel[1], pixel[2], pixel[3]])
            .or_default() += 1;
    }
    counts
        .into_iter()
        .max_by(|(left_color, left_count), (right_color, right_count)| {
            left_count
                .cmp(right_count)
                .then_with(|| right_color.cmp(left_color))
        })
        .map(|(color, _)| color)
}

fn dominant_opaque_color_seeds(raw: &[u8]) -> Vec<[u8; 4]> {
    let mut counts: BTreeMap<[u8; 4], u64> = BTreeMap::new();
    for pixel in raw.chunks_exact(4) {
        if pixel[3] != 255 {
            continue;
        }
        *counts
            .entry([pixel[0], pixel[1], pixel[2], pixel[3]])
            .or_default() += 1;
    }

    let mut colors: Vec<_> = counts.into_iter().collect();
    colors.sort_by(|(left_color, left_count), (right_color, right_count)| {
        right_count
            .cmp(left_count)
            .then_with(|| left_color.cmp(right_color))
    });
    colors.into_iter().map(|(color, _)| color).collect()
}

fn color_family_mask(raw: &[u8], rgba: [u8; 4], tolerance: u8) -> Vec<u8> {
    raw.chunks_exact(4)
        .map(|pixel| {
            if pixel[3] != 0
                && pixel[0].abs_diff(rgba[0]) <= tolerance
                && pixel[1].abs_diff(rgba[1]) <= tolerance
                && pixel[2].abs_diff(rgba[2]) <= tolerance
            {
                255
            } else {
                0
            }
        })
        .collect()
}

fn rgba_to_css(rgba: [u8; 4]) -> String {
    if rgba[3] == 255 {
        format!("#{:02x}{:02x}{:02x}", rgba[0], rgba[1], rgba[2])
    } else {
        format!(
            "rgba({}, {}, {}, {:.3})",
            rgba[0],
            rgba[1],
            rgba[2],
            rgba[3] as f32 / 255.0
        )
    }
}

fn format_number(value: f64) -> String {
    if (value.fract()).abs() < 0.001 {
        format!("{}", value.round() as u32)
    } else {
        format!("{value:.3}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editable_color_segments_recover_lobe_bridge_wordmark_fixture_512() {
        let image = image::open(
            "../../fixtures/golden/logotype-mira-salon-lobe-bridge-wordmark/input-512.png",
        )
        .unwrap()
        .to_rgba8();
        let width = image.width();
        let height = image.height();
        let raw = image.as_raw();
        let seed = [124, 45, 18, 255];
        let mask = color_family_mask(raw, seed, 0);
        let components = detect_lettering_component_primitive_candidates(&mask, width, height)
            .expect("512px lobe-bridge fixture should recover editable components");

        assert_eq!(components.len(), 5);
        assert!(matches!(components[1], ComponentPrimitive::LobeBridge(_)));

        let vectorization = color_segment_editable_from_rgba(raw, width, height, 0, None);

        assert_eq!(vectorization.path_count, 5);
        assert_eq!(vectorization.node_count, 28);
        let lettering_group = vectorization
            .scene_graph
            .groups
            .iter()
            .find(|group| group.metadata["relationship"] == "lettering_like_group")
            .unwrap();
        assert_eq!(
            lettering_group.metadata["lettering_group_kind"],
            "mixed_component_logotype"
        );
        assert_eq!(lettering_group.metadata["lobe_bridge_component_count"], 1);
        assert_eq!(
            lettering_group.metadata["stroke_contrast_component_count"],
            1
        );
    }

    #[test]
    fn editable_color_segments_recover_star_counter_wordmark_fixture_256() {
        let image = image::open(
            "../../fixtures/golden/logotype-aster-bank-star-counter-wordmark/input-256.png",
        )
        .unwrap()
        .to_rgba8();
        let width = image.width();
        let height = image.height();
        let raw = image.as_raw();
        let seed = [76, 29, 149, 255];
        let mask = color_family_mask(raw, seed, 0);
        let components = detect_lettering_component_primitives(&mask, width, height)
            .expect("256px star-counter fixture should recover editable components");

        assert_eq!(components.len(), 5);
        assert!(matches!(
            components[1],
            ComponentPrimitive::RectPolygonCutout(cutout)
                if cutout.cutout.point_count == 10
        ));

        let vectorization = color_segment_editable_from_rgba(raw, width, height, 0, None);

        assert_eq!(vectorization.path_count, 5);
        assert!(vectorization.scene_graph.groups.iter().any(|group| {
            group.metadata["relationship"] == "lettering_like_group"
                && group.metadata["star_counter_count"] == 1
        }));
        let single_color =
            single_color_lettering_components_from_rgba(raw, width, height, 0).unwrap();
        assert_eq!(single_color.path_count, 5);

        let editable = vectorize_visible_alpha_editable(
            "../../fixtures/golden/logotype-aster-bank-star-counter-wordmark/input-256.png",
        )
        .unwrap();

        assert_eq!(editable.path_count, 5);
        assert!(editable.scene_graph.groups.iter().any(|group| {
            group.metadata["relationship"] == "lettering_like_group"
                && group.metadata["star_counter_count"] == 1
        }));
    }

    #[test]
    fn traces_rectangle_mask_as_single_path() {
        let mask = vec![255, 255, 255, 255, 255, 255];
        let paths = trace_mask_to_svg_paths(&mask, 3, 2);
        assert_eq!(
            paths,
            vec![TracedPath {
                data: "M 0 0 L 3 0 L 3 2 L 0 2 Z".to_owned(),
                node_count: 4,
                bounds: Rect {
                    x: 0,
                    y: 0,
                    width: 3,
                    height: 2,
                },
            }]
        );
    }

    #[test]
    fn faithful_baseline_exports_one_path_per_color_segment() {
        let raw = vec![
            31, 111, 235, 255, 31, 111, 235, 255, 215, 58, 73, 255, 215, 58, 73, 255,
        ];
        let vectorization = color_segment_baseline_from_rgba(&raw, 4, 1, 0);
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.node_count, 8);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "faithful_color_segments"
        );
        assert_eq!(vectorization.scene_graph.nodes.len(), 2);
        assert!(
            vectorization
                .scene_graph
                .nodes
                .iter()
                .all(|node| node.kind == "path")
        );
        assert!(vectorization.svg.contains(r##"fill="#1f6feb""##));
        assert!(vectorization.svg.contains(r##"fill="#d73a49""##));
    }

    #[test]
    fn editability_metadata_records_path_node_and_cost_counts() {
        let vectorization = rect_vectorization(
            8,
            8,
            [31, 111, 235, 255],
            Rect {
                x: 1,
                y: 2,
                width: 3,
                height: 4,
            },
        )
        .with_editability_metadata();

        assert_eq!(vectorization.scene_graph.metadata["path_count"], 1);
        assert_eq!(vectorization.scene_graph.metadata["node_count"], 4);
        assert_eq!(vectorization.scene_graph.metadata["editability_cost"], 8);
        assert_eq!(
            vectorization.scene_graph.metadata["editability_cost_model"],
            "node_count + 4 * path_count"
        );
    }

    #[test]
    fn scene_graph_layer_order_metadata_follows_node_order() {
        let mut scene_graph = scene_graph(
            "layer-order-test",
            vec![
                scene_node("node_000", "rectangle"),
                scene_node("node_001", "circle"),
            ],
        );

        annotate_scene_graph_layer_order(&mut scene_graph);

        assert_eq!(scene_graph.metadata["layer_ordering"], "svg_paint_order");
        assert_eq!(scene_graph.nodes[0].metadata["layer_index"], 0);
        assert_eq!(scene_graph.nodes[0].metadata["z_order"], 0);
        assert_eq!(scene_graph.nodes[1].metadata["layer_index"], 1);
        assert_eq!(scene_graph.nodes[1].metadata["z_order"], 1);
    }

    #[test]
    fn scene_graph_layer_order_metadata_preserves_existing_node_order_metadata() {
        let mut scene_graph = scene_graph(
            "layer-order-test",
            vec![scene_node_with_metadata(
                "node_000",
                "rectangle",
                [("layer_index", serde_json::json!(7))],
            )],
        );

        annotate_scene_graph_layer_order(&mut scene_graph);

        assert_eq!(scene_graph.nodes[0].metadata["layer_index"], 7);
        assert_eq!(scene_graph.nodes[0].metadata["z_order"], 0);
    }

    #[test]
    fn scene_graph_construction_decisions_record_selected_and_rejected_alternatives() {
        let mut scene_graph = scene_graph_with_groups(
            "construction-decision-test",
            vec![
                scene_node_with_metadata(
                    "node_000",
                    "rectangle",
                    [
                        ("construction", serde_json::json!("amodal_full_rectangle")),
                        (
                            "rejected_alternative",
                            serde_json::json!("compound_cutout_base_region"),
                        ),
                        ("amodal_confidence", serde_json::json!(0.93)),
                    ],
                ),
                scene_node_with_metadata(
                    "node_001",
                    "circle",
                    [("construction", serde_json::json!("foreground_circle"))],
                ),
            ],
            vec![
                scene_group_with_metadata(
                    "group_000",
                    vec!["node_000".to_owned(), "node_001".to_owned()],
                    [
                        ("relationship", serde_json::json!("same_color_repetition")),
                        ("instance_candidate", serde_json::json!(false)),
                    ],
                ),
                scene_group_with_metadata(
                    "group_001",
                    vec!["node_001".to_owned()],
                    [
                        ("relationship", serde_json::json!("lettering_like_group")),
                        ("grouping_confidence", serde_json::json!(0.72)),
                    ],
                ),
            ],
        );

        annotate_scene_graph_construction_decisions(&mut scene_graph);

        let decisions = scene_graph.metadata["construction_decisions"]
            .as_array()
            .expect("construction decisions are an array");
        assert_eq!(decisions.len(), 4);
        assert_eq!(decisions[0]["node_id"], "node_000");
        assert_eq!(
            decisions[0]["selected_construction"],
            "amodal_full_rectangle"
        );
        assert_eq!(
            decisions[0]["rejected_alternatives"][0],
            "compound_cutout_base_region"
        );
        assert_eq!(decisions[0]["confidence"], serde_json::json!(0.93));
        assert_eq!(decisions[1]["node_kind"], "circle");
        assert_eq!(decisions[1]["selected_construction"], "foreground_circle");
        assert_eq!(decisions[2]["group_id"], "group_000");
        assert_eq!(decisions[2]["group_kind"], "same_color_repetition");
        assert_eq!(
            decisions[2]["selected_construction"],
            "same_color_repetition_group"
        );
        assert_eq!(
            decisions[2]["rejected_alternatives"][0],
            "svg_symbol_use_instances"
        );
        assert_eq!(decisions[3]["group_id"], "group_001");
        assert_eq!(
            decisions[3]["selected_construction"],
            "lettering_like_group"
        );
        assert_eq!(decisions[3]["confidence"], serde_json::json!(0.72));
    }

    #[test]
    fn editable_color_segments_recover_rectangles() {
        let raw = vec![
            31, 111, 235, 255, 31, 111, 235, 255, 215, 58, 73, 255, 215, 58, 73, 255,
        ];
        let vectorization = color_segment_editable_from_rgba(&raw, 4, 1, 0, None);
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.node_count, 8);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_color_segments"
        );
        assert_eq!(vectorization.scene_graph.nodes.len(), 2);
        assert!(
            vectorization
                .scene_graph
                .nodes
                .iter()
                .all(|node| node.kind == "rectangle")
        );
        assert!(vectorization.svg.contains("<rect"));
        assert!(!vectorization.svg.contains("<path"));
    }

    #[test]
    fn editable_color_segments_separate_icon_and_wordmark_groups() {
        let width = 96;
        let height = 32;
        let icon = Ellipse {
            cx: 16.0,
            cy: 16.0,
            rx: 8.0,
            ry: 8.0,
        };
        let word_rects = [
            Rect {
                x: 34,
                y: 8,
                width: 5,
                height: 20,
            },
            Rect {
                x: 44,
                y: 14,
                width: 8,
                height: 14,
            },
            Rect {
                x: 58,
                y: 6,
                width: 5,
                height: 22,
            },
            Rect {
                x: 70,
                y: 10,
                width: 10,
                height: 18,
            },
        ];
        let raw = icon_wordmark_rgba(width, height, icon, &word_rects);

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);

        assert_eq!(vectorization.path_count, 5);
        assert_eq!(vectorization.node_count, 20);
        assert!(
            vectorization
                .scene_graph
                .nodes
                .iter()
                .any(|node| node.kind == "circle")
        );
        assert_eq!(
            vectorization
                .scene_graph
                .nodes
                .iter()
                .filter(|node| node.kind == "rectangle")
                .count(),
            4
        );
        assert!(
            vectorization
                .scene_graph
                .groups
                .iter()
                .any(|group| group.metadata["relationship"] == "icon_group")
        );
        assert!(
            vectorization
                .scene_graph
                .groups
                .iter()
                .any(|group| group.metadata["relationship"] == "lettering_like_group")
        );
        assert!(!vectorization.svg.contains("<path"));
    }

    #[test]
    fn editable_color_segments_separate_icon_and_mixed_wordmark_groups() {
        let width = 160;
        let height = 64;
        let icon = Ellipse {
            cx: 18.0,
            cy: 34.0,
            rx: 10.0,
            ry: 10.0,
        };
        let left_taper = vec![
            Point { x: 40, y: 54 },
            Point { x: 44, y: 16 },
            Point { x: 54, y: 16 },
            Point { x: 60, y: 54 },
        ];
        let counter = RectCircleCutout {
            rect: Rect {
                x: 70,
                y: 22,
                width: 20,
                height: 32,
            },
            circle: Ellipse {
                cx: 80.0,
                cy: 38.0,
                rx: 6.0,
                ry: 6.0,
            },
        };
        let right_taper = vec![
            Point { x: 100, y: 54 },
            Point { x: 106, y: 24 },
            Point { x: 118, y: 24 },
            Point { x: 126, y: 54 },
        ];
        let rounded = RoundedRect {
            rect: Rect {
                x: 136,
                y: 18,
                width: 14,
                height: 36,
            },
            rx: 7.0,
            ry: 7.0,
        };
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let px = f64::from(x) + 0.5;
                let py = f64::from(y) + 0.5;
                let inside_counter = x >= counter.rect.x
                    && y >= counter.rect.y
                    && x < counter.rect.x + counter.rect.width
                    && y < counter.rect.y + counter.rect.height
                    && !point_inside_ellipse(x, y, counter.circle, 0.0);
                if point_inside_ellipse(x, y, icon, 0.0) {
                    raw.extend_from_slice(&[37, 99, 235, 255]);
                } else if point_inside_polygon(px, py, &left_taper)
                    || inside_counter
                    || point_inside_polygon(px, py, &right_taper)
                    || point_inside_rounded_rect(x, y, rounded, 0.0)
                {
                    raw.extend_from_slice(&[23, 32, 42, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let wordmark_mask = color_family_mask(&raw, [23, 32, 42, 255], 0);
        let components =
            detect_lettering_component_primitives(&wordmark_mask, width, height).unwrap();
        assert_eq!(components.len(), 4);
        assert!(matches!(components[0], ComponentPrimitive::Polygon(_)));
        assert!(matches!(
            components[1],
            ComponentPrimitive::RectCircleCutout(_)
        ));
        assert!(matches!(components[2], ComponentPrimitive::Polygon(_)));
        assert!(matches!(components[3], ComponentPrimitive::RoundedRect(_)));

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);

        assert_eq!(vectorization.path_count, 5);
        assert!(
            vectorization
                .scene_graph
                .groups
                .iter()
                .any(|group| group.metadata["relationship"] == "icon_group")
        );
        let lettering_group = vectorization
            .scene_graph
            .groups
            .iter()
            .find(|group| group.metadata["relationship"] == "lettering_like_group")
            .unwrap();
        assert_eq!(
            lettering_group.metadata["lettering_group_kind"],
            "mixed_component_logotype"
        );
        assert_eq!(lettering_group.metadata["polygon_component_count"], 2);
        assert_eq!(lettering_group.metadata["tapered_component_count"], 2);
        assert_eq!(
            lettering_group.metadata["ocr_text"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn editable_color_segments_separate_icon_and_counter_wordmark_groups() {
        let width = 192;
        let height = 72;
        let icon = Ellipse {
            cx: 18.0,
            cy: 36.0,
            rx: 10.0,
            ry: 10.0,
        };
        let left_round = RoundedRect {
            rect: Rect {
                x: 42,
                y: 16,
                width: 12,
                height: 42,
            },
            rx: 6.0,
            ry: 6.0,
        };
        let first_counter = RectCircleCutout {
            rect: Rect {
                x: 61,
                y: 22,
                width: 22,
                height: 36,
            },
            circle: Ellipse {
                cx: 72.0,
                cy: 40.0,
                rx: 6.0,
                ry: 6.0,
            },
        };
        let taper = vec![
            Point { x: 92, y: 58 },
            Point { x: 102, y: 24 },
            Point { x: 114, y: 24 },
            Point { x: 118, y: 58 },
        ];
        let second_counter = RectCircleCutout {
            rect: Rect {
                x: 126,
                y: 18,
                width: 21,
                height: 40,
            },
            circle: Ellipse {
                cx: 136.0,
                cy: 38.0,
                rx: 6.0,
                ry: 6.0,
            },
        };
        let oval = Ellipse {
            cx: 160.0,
            cy: 38.0,
            rx: 7.0,
            ry: 20.0,
        };
        let right_round = RoundedRect {
            rect: Rect {
                x: 177,
                y: 17,
                width: 10,
                height: 41,
            },
            rx: 5.0,
            ry: 5.0,
        };
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let px = f64::from(x) + 0.5;
                let py = f64::from(y) + 0.5;
                let inside_first_counter = x >= first_counter.rect.x
                    && y >= first_counter.rect.y
                    && x < first_counter.rect.x + first_counter.rect.width
                    && y < first_counter.rect.y + first_counter.rect.height
                    && !point_inside_ellipse(x, y, first_counter.circle, 0.0);
                let inside_second_counter = x >= second_counter.rect.x
                    && y >= second_counter.rect.y
                    && x < second_counter.rect.x + second_counter.rect.width
                    && y < second_counter.rect.y + second_counter.rect.height
                    && !point_inside_ellipse(x, y, second_counter.circle, 0.0);
                if point_inside_ellipse(x, y, icon, 0.0) {
                    raw.extend_from_slice(&[190, 24, 93, 255]);
                } else if point_inside_rounded_rect(x, y, left_round, 0.0)
                    || inside_first_counter
                    || point_inside_polygon(px, py, &taper)
                    || inside_second_counter
                    || point_inside_ellipse(x, y, oval, 0.0)
                    || point_inside_rounded_rect(x, y, right_round, 0.0)
                {
                    raw.extend_from_slice(&[17, 24, 39, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);

        assert_eq!(vectorization.path_count, 7);
        assert!(
            vectorization
                .scene_graph
                .groups
                .iter()
                .any(|group| group.metadata["relationship"] == "icon_group")
        );
        let lettering_group = vectorization
            .scene_graph
            .groups
            .iter()
            .find(|group| group.metadata["relationship"] == "lettering_like_group")
            .unwrap();
        assert_eq!(
            lettering_group.metadata["lettering_group_kind"],
            "mixed_component_logotype"
        );
        assert_eq!(lettering_group.metadata["glyph_component_count"], 6);
        assert_eq!(lettering_group.metadata["counter_count"], 2);
        assert_eq!(lettering_group.metadata["polygon_component_count"], 1);
        assert_eq!(lettering_group.metadata["tapered_component_count"], 1);
        assert_eq!(lettering_group.metadata["curved_component_count"], 3);
        assert_ne!(
            lettering_group.metadata["min_gap"],
            lettering_group.metadata["max_gap"]
        );
        assert_eq!(
            lettering_group.metadata["ocr_text"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn editable_color_segments_recover_multicolor_wordmark_groups() {
        let width = 192;
        let height = 72;
        let dark_round = RoundedRect {
            rect: Rect {
                x: 10,
                y: 16,
                width: 10,
                height: 40,
            },
            rx: 5.0,
            ry: 5.0,
        };
        let dark_counter = RectCircleCutout {
            rect: Rect {
                x: 30,
                y: 20,
                width: 24,
                height: 36,
            },
            circle: Ellipse {
                cx: 42.0,
                cy: 38.0,
                rx: 6.0,
                ry: 6.0,
            },
        };
        let dark_taper = vec![
            Point { x: 64, y: 56 },
            Point { x: 74, y: 22 },
            Point { x: 88, y: 22 },
            Point { x: 98, y: 56 },
        ];
        let dark_right_round = RoundedRect {
            rect: Rect {
                x: 116,
                y: 16,
                width: 12,
                height: 40,
            },
            rx: 6.0,
            ry: 6.0,
        };
        let accent_rect = Rect {
            x: 102,
            y: 28,
            width: 8,
            height: 28,
        };
        let accent_ellipse = Ellipse {
            cx: 138.0,
            cy: 38.0,
            rx: 7.0,
            ry: 18.0,
        };
        let accent_taper = vec![
            Point { x: 151, y: 56 },
            Point { x: 157, y: 28 },
            Point { x: 166, y: 28 },
            Point { x: 172, y: 56 },
        ];
        let accent_round = RoundedRect {
            rect: Rect {
                x: 180,
                y: 20,
                width: 10,
                height: 36,
            },
            rx: 5.0,
            ry: 5.0,
        };
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let px = f64::from(x) + 0.5;
                let py = f64::from(y) + 0.5;
                let inside_dark_counter = x >= dark_counter.rect.x
                    && y >= dark_counter.rect.y
                    && x < dark_counter.rect.x + dark_counter.rect.width
                    && y < dark_counter.rect.y + dark_counter.rect.height
                    && !point_inside_ellipse(x, y, dark_counter.circle, 0.0);
                let inside_accent_rect = x >= accent_rect.x
                    && y >= accent_rect.y
                    && x < accent_rect.x + accent_rect.width
                    && y < accent_rect.y + accent_rect.height;
                if point_inside_rounded_rect(x, y, dark_round, 0.0)
                    || inside_dark_counter
                    || point_inside_polygon(px, py, &dark_taper)
                    || point_inside_rounded_rect(x, y, dark_right_round, 0.0)
                {
                    raw.extend_from_slice(&[17, 24, 39, 255]);
                } else if inside_accent_rect
                    || point_inside_ellipse(x, y, accent_ellipse, 0.0)
                    || point_inside_polygon(px, py, &accent_taper)
                    || point_inside_rounded_rect(x, y, accent_round, 0.0)
                {
                    raw.extend_from_slice(&[14, 165, 233, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);

        assert_eq!(vectorization.path_count, 8);
        let lettering_groups = vectorization
            .scene_graph
            .groups
            .iter()
            .filter(|group| group.metadata["relationship"] == "lettering_like_group")
            .collect::<Vec<_>>();
        assert_eq!(lettering_groups.len(), 2);
        assert!(
            lettering_groups.iter().all(|group| {
                group.metadata["lettering_group_kind"] == "mixed_component_logotype"
                    && group.metadata["glyph_component_count"] == 4
                    && group.metadata["polygon_component_count"] == 1
                    && group.metadata["ocr_text"] == serde_json::Value::Null
            }),
            "{lettering_groups:#?}"
        );
        let tapered_component_count = lettering_groups
            .iter()
            .map(|group| {
                group.metadata["tapered_component_count"]
                    .as_u64()
                    .unwrap_or_default()
            })
            .sum::<u64>();
        assert_eq!(tapered_component_count, 1);
        assert!(
            lettering_groups
                .iter()
                .any(|group| group.metadata["counter_count"] == 1)
        );
        assert!(
            lettering_groups
                .iter()
                .any(|group| group.metadata["counter_count"] == 0)
        );
    }

    #[test]
    fn editable_color_segments_recover_icon_and_multicolor_wordmark_groups() {
        let width = 236;
        let height = 72;
        let icon = Ellipse {
            cx: 18.0,
            cy: 36.0,
            rx: 10.0,
            ry: 9.0,
        };
        let dark_round = RoundedRect {
            rect: Rect {
                x: 42,
                y: 16,
                width: 12,
                height: 42,
            },
            rx: 6.0,
            ry: 6.0,
        };
        let dark_counter = RectCircleCutout {
            rect: Rect {
                x: 62,
                y: 22,
                width: 22,
                height: 36,
            },
            circle: Ellipse {
                cx: 73.0,
                cy: 40.0,
                rx: 6.0,
                ry: 6.0,
            },
        };
        let dark_taper = vec![
            Point { x: 94, y: 58 },
            Point { x: 104, y: 24 },
            Point { x: 116, y: 24 },
            Point { x: 122, y: 58 },
        ];
        let dark_right_round = RoundedRect {
            rect: Rect {
                x: 132,
                y: 16,
                width: 12,
                height: 42,
            },
            rx: 6.0,
            ry: 6.0,
        };
        let accent_rect = Rect {
            x: 154,
            y: 28,
            width: 8,
            height: 30,
        };
        let accent_ellipse = Ellipse {
            cx: 178.0,
            cy: 38.0,
            rx: 7.0,
            ry: 20.0,
        };
        let accent_taper = vec![
            Point { x: 190, y: 58 },
            Point { x: 196, y: 28 },
            Point { x: 204, y: 28 },
            Point { x: 210, y: 58 },
        ];
        let accent_round = RoundedRect {
            rect: Rect {
                x: 214,
                y: 22,
                width: 8,
                height: 36,
            },
            rx: 4.0,
            ry: 4.0,
        };
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let px = f64::from(x) + 0.5;
                let py = f64::from(y) + 0.5;
                let inside_dark_counter = x >= dark_counter.rect.x
                    && y >= dark_counter.rect.y
                    && x < dark_counter.rect.x + dark_counter.rect.width
                    && y < dark_counter.rect.y + dark_counter.rect.height
                    && !point_inside_ellipse(x, y, dark_counter.circle, 0.0);
                let inside_accent_rect = x >= accent_rect.x
                    && y >= accent_rect.y
                    && x < accent_rect.x + accent_rect.width
                    && y < accent_rect.y + accent_rect.height;
                if point_inside_ellipse(x, y, icon, 0.0) {
                    raw.extend_from_slice(&[37, 99, 235, 255]);
                } else if point_inside_rounded_rect(x, y, dark_round, 0.0)
                    || inside_dark_counter
                    || point_inside_polygon(px, py, &dark_taper)
                    || point_inside_rounded_rect(x, y, dark_right_round, 0.0)
                {
                    raw.extend_from_slice(&[17, 24, 39, 255]);
                } else if inside_accent_rect
                    || point_inside_ellipse(x, y, accent_ellipse, 0.0)
                    || point_inside_polygon(px, py, &accent_taper)
                    || point_inside_rounded_rect(x, y, accent_round, 0.0)
                {
                    raw.extend_from_slice(&[5, 150, 105, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);

        assert_eq!(vectorization.path_count, 9);
        assert_eq!(
            vectorization
                .scene_graph
                .groups
                .iter()
                .filter(|group| group.metadata["relationship"] == "icon_group")
                .count(),
            1
        );
        let lettering_groups = vectorization
            .scene_graph
            .groups
            .iter()
            .filter(|group| group.metadata["relationship"] == "lettering_like_group")
            .collect::<Vec<_>>();
        assert_eq!(lettering_groups.len(), 2);
        assert!(
            lettering_groups.iter().all(|group| {
                group.metadata["lettering_group_kind"] == "mixed_component_logotype"
                    && group.metadata["glyph_component_count"] == 4
                    && group.metadata["polygon_component_count"] == 1
                    && group.metadata["ocr_text"] == serde_json::Value::Null
            }),
            "{lettering_groups:#?}"
        );
        assert!(
            lettering_groups
                .iter()
                .any(|group| group.metadata["counter_count"] == 1)
        );
    }

    #[test]
    fn editable_color_segments_recover_contrast_wordmark_group() {
        let width = 192;
        let height = 72;
        let thick_round = RoundedRect {
            rect: Rect {
                x: 10,
                y: 14,
                width: 13,
                height: 44,
            },
            rx: 6.5,
            ry: 6.5,
        };
        let first_counter = RectCircleCutout {
            rect: Rect {
                x: 30,
                y: 22,
                width: 22,
                height: 36,
            },
            circle: Ellipse {
                cx: 41.0,
                cy: 40.0,
                rx: 6.0,
                ry: 6.0,
            },
        };
        let hairline_oval = Ellipse {
            cx: 64.0,
            cy: 40.0,
            rx: 6.0,
            ry: 18.0,
        };
        let broad_taper = vec![
            Point { x: 80, y: 58 },
            Point { x: 89, y: 20 },
            Point { x: 100, y: 20 },
            Point { x: 106, y: 58 },
        ];
        let round_terminal = RoundedRect {
            rect: Rect {
                x: 116,
                y: 30,
                width: 14,
                height: 28,
            },
            rx: 7.0,
            ry: 7.0,
        };
        let second_counter = RectCircleCutout {
            rect: Rect {
                x: 136,
                y: 18,
                width: 18,
                height: 40,
            },
            circle: Ellipse {
                cx: 145.0,
                cy: 38.0,
                rx: 5.0,
                ry: 5.0,
            },
        };
        let short_taper = vec![
            Point { x: 160, y: 58 },
            Point { x: 165, y: 30 },
            Point { x: 174, y: 30 },
            Point { x: 180, y: 58 },
        ];
        let narrow_round = RoundedRect {
            rect: Rect {
                x: 184,
                y: 24,
                width: 8,
                height: 34,
            },
            rx: 4.0,
            ry: 4.0,
        };
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let px = f64::from(x) + 0.5;
                let py = f64::from(y) + 0.5;
                let inside_first_counter = x >= first_counter.rect.x
                    && y >= first_counter.rect.y
                    && x < first_counter.rect.x + first_counter.rect.width
                    && y < first_counter.rect.y + first_counter.rect.height
                    && !point_inside_ellipse(x, y, first_counter.circle, 0.0);
                let inside_second_counter = x >= second_counter.rect.x
                    && y >= second_counter.rect.y
                    && x < second_counter.rect.x + second_counter.rect.width
                    && y < second_counter.rect.y + second_counter.rect.height
                    && !point_inside_ellipse(x, y, second_counter.circle, 0.0);
                if point_inside_rounded_rect(x, y, thick_round, 0.0)
                    || inside_first_counter
                    || point_inside_ellipse(x, y, hairline_oval, 0.0)
                    || point_inside_polygon(px, py, &broad_taper)
                    || point_inside_rounded_rect(x, y, round_terminal, 0.0)
                    || inside_second_counter
                    || point_inside_polygon(px, py, &short_taper)
                    || point_inside_rounded_rect(x, y, narrow_round, 0.0)
                {
                    raw.extend_from_slice(&[88, 28, 135, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);

        assert_eq!(vectorization.path_count, 8);
        let lettering_group = vectorization
            .scene_graph
            .groups
            .iter()
            .find(|group| group.metadata["relationship"] == "lettering_like_group")
            .unwrap();
        assert_eq!(
            lettering_group.metadata["lettering_group_kind"],
            "mixed_component_logotype"
        );
        assert_eq!(lettering_group.metadata["glyph_component_count"], 8);
        assert_eq!(lettering_group.metadata["counter_count"], 2);
        assert_eq!(lettering_group.metadata["polygon_component_count"], 2);
        assert_eq!(lettering_group.metadata["tapered_component_count"], 2);
        assert_eq!(lettering_group.metadata["curved_component_count"], 4);
        assert_ne!(
            lettering_group.metadata["min_gap"],
            lettering_group.metadata["max_gap"]
        );
        assert_eq!(
            lettering_group.metadata["ocr_text"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn editable_color_segments_recover_accented_wordmark_group() {
        let width = 176;
        let height = 80;
        let first_round = RoundedRect {
            rect: Rect {
                x: 10,
                y: 24,
                width: 12,
                height: 42,
            },
            rx: 6.0,
            ry: 6.0,
        };
        let counter = RectCircleCutout {
            rect: Rect {
                x: 34,
                y: 30,
                width: 24,
                height: 36,
            },
            circle: Ellipse {
                cx: 46.0,
                cy: 48.0,
                rx: 6.0,
                ry: 6.0,
            },
        };
        let taper = vec![
            Point { x: 70, y: 66 },
            Point { x: 80, y: 30 },
            Point { x: 94, y: 30 },
            Point { x: 102, y: 66 },
        ];
        let oval = Ellipse {
            cx: 124.0,
            cy: 48.0,
            rx: 9.0,
            ry: 18.0,
        };
        let terminal = RoundedRect {
            rect: Rect {
                x: 148,
                y: 28,
                width: 16,
                height: 38,
            },
            rx: 8.0,
            ry: 8.0,
        };
        let accent = Ellipse {
            cx: 152.0,
            cy: 15.0,
            rx: 5.0,
            ry: 5.0,
        };
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let px = f64::from(x) + 0.5;
                let py = f64::from(y) + 0.5;
                let inside_counter = x >= counter.rect.x
                    && y >= counter.rect.y
                    && x < counter.rect.x + counter.rect.width
                    && y < counter.rect.y + counter.rect.height
                    && !point_inside_ellipse(x, y, counter.circle, 0.0);
                if point_inside_rounded_rect(x, y, first_round, 0.0)
                    || inside_counter
                    || point_inside_polygon(px, py, &taper)
                    || point_inside_ellipse(x, y, oval, 0.0)
                    || point_inside_rounded_rect(x, y, terminal, 0.0)
                    || point_inside_ellipse(x, y, accent, 0.0)
                {
                    raw.extend_from_slice(&[88, 28, 135, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);

        assert_eq!(vectorization.path_count, 6);
        let lettering_group = vectorization
            .scene_graph
            .groups
            .iter()
            .find(|group| group.metadata["relationship"] == "lettering_like_group")
            .unwrap();
        assert_eq!(
            lettering_group.metadata["lettering_group_kind"],
            "mixed_component_logotype"
        );
        assert_eq!(lettering_group.metadata["glyph_component_count"], 6);
        assert_eq!(lettering_group.metadata["baseline_component_count"], 5);
        assert_eq!(lettering_group.metadata["accent_component_count"], 1);
        assert_eq!(lettering_group.metadata["accented_baseline_group"], true);
        assert_eq!(lettering_group.metadata["counter_count"], 1);
        assert_eq!(lettering_group.metadata["polygon_component_count"], 1);
        assert_eq!(
            lettering_group.metadata["ocr_text"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn editable_color_segments_recover_multi_accent_wordmark_group() {
        let width = 176;
        let height = 80;
        let first_round = RoundedRect {
            rect: Rect {
                x: 10,
                y: 24,
                width: 12,
                height: 42,
            },
            rx: 6.0,
            ry: 6.0,
        };
        let counter = RectCircleCutout {
            rect: Rect {
                x: 34,
                y: 30,
                width: 24,
                height: 36,
            },
            circle: Ellipse {
                cx: 46.0,
                cy: 48.0,
                rx: 6.0,
                ry: 6.0,
            },
        };
        let taper = vec![
            Point { x: 70, y: 66 },
            Point { x: 80, y: 30 },
            Point { x: 94, y: 30 },
            Point { x: 102, y: 66 },
        ];
        let oval = Ellipse {
            cx: 124.0,
            cy: 48.0,
            rx: 9.0,
            ry: 18.0,
        };
        let terminal = RoundedRect {
            rect: Rect {
                x: 148,
                y: 28,
                width: 16,
                height: 38,
            },
            rx: 8.0,
            ry: 8.0,
        };
        let dot_accent = Ellipse {
            cx: 46.0,
            cy: 15.0,
            rx: 5.0,
            ry: 5.0,
        };
        let terminal_accent = Ellipse {
            cx: 153.0,
            cy: 15.0,
            rx: 5.0,
            ry: 5.0,
        };
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let px = f64::from(x) + 0.5;
                let py = f64::from(y) + 0.5;
                let inside_counter = x >= counter.rect.x
                    && y >= counter.rect.y
                    && x < counter.rect.x + counter.rect.width
                    && y < counter.rect.y + counter.rect.height
                    && !point_inside_ellipse(x, y, counter.circle, 0.0);
                if point_inside_rounded_rect(x, y, first_round, 0.0)
                    || inside_counter
                    || point_inside_polygon(px, py, &taper)
                    || point_inside_ellipse(x, y, oval, 0.0)
                    || point_inside_rounded_rect(x, y, terminal, 0.0)
                    || point_inside_ellipse(x, y, dot_accent, 0.0)
                    || point_inside_ellipse(x, y, terminal_accent, 0.0)
                {
                    raw.extend_from_slice(&[109, 33, 79, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);

        assert_eq!(vectorization.path_count, 7);
        let lettering_group = vectorization
            .scene_graph
            .groups
            .iter()
            .find(|group| group.metadata["relationship"] == "lettering_like_group")
            .unwrap();
        assert_eq!(
            lettering_group.metadata["lettering_group_kind"],
            "mixed_component_logotype"
        );
        assert_eq!(lettering_group.metadata["glyph_component_count"], 7);
        assert_eq!(lettering_group.metadata["baseline_component_count"], 5);
        assert_eq!(lettering_group.metadata["accent_component_count"], 2);
        assert_eq!(lettering_group.metadata["accented_baseline_group"], true);
        assert_eq!(lettering_group.metadata["counter_count"], 1);
        assert_eq!(
            lettering_group.metadata["ocr_text"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn editable_color_segments_recover_mixed_polygon_accent_wordmark_group() {
        let width = 176;
        let height = 80;
        let first_round = RoundedRect {
            rect: Rect {
                x: 10,
                y: 24,
                width: 12,
                height: 42,
            },
            rx: 6.0,
            ry: 6.0,
        };
        let counter = RectCircleCutout {
            rect: Rect {
                x: 34,
                y: 30,
                width: 24,
                height: 36,
            },
            circle: Ellipse {
                cx: 46.0,
                cy: 48.0,
                rx: 6.0,
                ry: 6.0,
            },
        };
        let taper = vec![
            Point { x: 70, y: 66 },
            Point { x: 80, y: 30 },
            Point { x: 94, y: 30 },
            Point { x: 102, y: 66 },
        ];
        let oval = Ellipse {
            cx: 124.0,
            cy: 48.0,
            rx: 9.0,
            ry: 18.0,
        };
        let terminal = RoundedRect {
            rect: Rect {
                x: 148,
                y: 28,
                width: 16,
                height: 38,
            },
            rx: 8.0,
            ry: 8.0,
        };
        let dot_accent = Ellipse {
            cx: 46.0,
            cy: 15.0,
            rx: 5.0,
            ry: 5.0,
        };
        let diamond_accent = vec![
            Point { x: 146, y: 15 },
            Point { x: 153, y: 8 },
            Point { x: 160, y: 15 },
            Point { x: 153, y: 22 },
        ];
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let px = f64::from(x) + 0.5;
                let py = f64::from(y) + 0.5;
                let inside_counter = x >= counter.rect.x
                    && y >= counter.rect.y
                    && x < counter.rect.x + counter.rect.width
                    && y < counter.rect.y + counter.rect.height
                    && !point_inside_ellipse(x, y, counter.circle, 0.0);
                if point_inside_rounded_rect(x, y, first_round, 0.0)
                    || inside_counter
                    || point_inside_polygon(px, py, &taper)
                    || point_inside_ellipse(x, y, oval, 0.0)
                    || point_inside_rounded_rect(x, y, terminal, 0.0)
                    || point_inside_ellipse(x, y, dot_accent, 0.0)
                    || point_inside_polygon(px, py, &diamond_accent)
                {
                    raw.extend_from_slice(&[126, 45, 18, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);

        assert_eq!(vectorization.path_count, 7);
        let lettering_group = vectorization
            .scene_graph
            .groups
            .iter()
            .find(|group| group.metadata["relationship"] == "lettering_like_group")
            .unwrap();
        assert_eq!(
            lettering_group.metadata["lettering_group_kind"],
            "mixed_component_logotype"
        );
        assert_eq!(lettering_group.metadata["glyph_component_count"], 7);
        assert_eq!(lettering_group.metadata["baseline_component_count"], 5);
        assert_eq!(lettering_group.metadata["accent_component_count"], 2);
        assert_eq!(lettering_group.metadata["accented_baseline_group"], true);
        assert_eq!(lettering_group.metadata["counter_count"], 1);
        assert_eq!(lettering_group.metadata["polygon_component_count"], 2);
        assert_eq!(
            lettering_group.metadata["ocr_text"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn editable_color_segments_recover_variable_spacing_wordmark_group() {
        let width = 208;
        let height = 72;
        let first_round = RoundedRect {
            rect: Rect {
                x: 10,
                y: 14,
                width: 12,
                height: 44,
            },
            rx: 6.0,
            ry: 6.0,
        };
        let first_counter = RectCircleCutout {
            rect: Rect {
                x: 42,
                y: 20,
                width: 22,
                height: 38,
            },
            circle: Ellipse {
                cx: 53.0,
                cy: 39.0,
                rx: 6.0,
                ry: 6.0,
            },
        };
        let tall_taper = vec![
            Point { x: 82, y: 58 },
            Point { x: 93, y: 18 },
            Point { x: 108, y: 18 },
            Point { x: 118, y: 58 },
        ];
        let oval = Ellipse {
            cx: 136.0,
            cy: 39.0,
            rx: 10.0,
            ry: 19.0,
        };
        let terminal = RoundedRect {
            rect: Rect {
                x: 174,
                y: 28,
                width: 16,
                height: 30,
            },
            rx: 8.0,
            ry: 8.0,
        };
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let px = f64::from(x) + 0.5;
                let py = f64::from(y) + 0.5;
                let inside_first_counter = x >= first_counter.rect.x
                    && y >= first_counter.rect.y
                    && x < first_counter.rect.x + first_counter.rect.width
                    && y < first_counter.rect.y + first_counter.rect.height
                    && !point_inside_ellipse(x, y, first_counter.circle, 0.0);
                if point_inside_rounded_rect(x, y, first_round, 0.0)
                    || inside_first_counter
                    || point_inside_polygon(px, py, &tall_taper)
                    || point_inside_ellipse(x, y, oval, 0.0)
                    || point_inside_rounded_rect(x, y, terminal, 0.0)
                {
                    raw.extend_from_slice(&[6, 78, 59, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let mask = raw
            .chunks_exact(4)
            .map(|pixel| if pixel[3] > 0 { 255 } else { 0 })
            .collect::<Vec<_>>();
        let components = detect_lettering_component_primitives(&mask, width, height).unwrap();
        assert_eq!(components.len(), 5);
        assert!(matches!(components[0], ComponentPrimitive::RoundedRect(_)));
        assert!(matches!(
            components[1],
            ComponentPrimitive::RectCircleCutout(_)
        ));
        assert!(matches!(components[2], ComponentPrimitive::Polygon(_)));
        assert!(matches!(components[3], ComponentPrimitive::Ellipse(_)));
        assert!(matches!(components[4], ComponentPrimitive::RoundedRect(_)));

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);

        assert_eq!(vectorization.path_count, 5);
        let lettering_group = vectorization
            .scene_graph
            .groups
            .iter()
            .find(|group| group.metadata["relationship"] == "lettering_like_group")
            .unwrap();
        assert_eq!(
            lettering_group.metadata["lettering_group_kind"],
            "mixed_component_logotype"
        );
        assert_eq!(lettering_group.metadata["glyph_component_count"], 5);
        assert_eq!(lettering_group.metadata["counter_count"], 1);
        assert_eq!(lettering_group.metadata["polygon_component_count"], 1);
        assert_eq!(lettering_group.metadata["tapered_component_count"], 1);
        assert_eq!(lettering_group.metadata["gap_count"], 4);
        assert_eq!(lettering_group.metadata["gap_variation_count"], 4);
        assert_eq!(lettering_group.metadata["nonuniform_spacing"], true);
        assert_eq!(
            lettering_group.metadata["ocr_text"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn editable_color_segments_recover_lobe_bridge_wordmark_group() {
        let width = 224;
        let height = 72;
        let first_round = RoundedRect {
            rect: Rect {
                x: 10,
                y: 14,
                width: 12,
                height: 44,
            },
            rx: 6.0,
            ry: 6.0,
        };
        let left_lobe = Ellipse {
            cx: 54.0,
            cy: 39.0,
            rx: 14.0,
            ry: 22.0,
        };
        let bridge = Rect {
            x: 68,
            y: 32,
            width: 10,
            height: 14,
        };
        let right_lobe = Ellipse {
            cx: 92.0,
            cy: 39.0,
            rx: 14.0,
            ry: 22.0,
        };
        let taper = vec![
            Point { x: 124, y: 58 },
            Point { x: 134, y: 18 },
            Point { x: 148, y: 18 },
            Point { x: 160, y: 58 },
        ];
        let oval = Ellipse {
            cx: 178.0,
            cy: 39.0,
            rx: 9.0,
            ry: 19.0,
        };
        let terminal = RoundedRect {
            rect: Rect {
                x: 202,
                y: 22,
                width: 14,
                height: 36,
            },
            rx: 7.0,
            ry: 7.0,
        };
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let px = f64::from(x) + 0.5;
                let py = f64::from(y) + 0.5;
                if point_inside_rounded_rect(x, y, first_round, 0.0)
                    || point_inside_ellipse(x, y, left_lobe, 0.0)
                    || point_in_rect(x, y, bridge)
                    || point_inside_ellipse(x, y, right_lobe, 0.0)
                    || point_inside_polygon(px, py, &taper)
                    || point_inside_ellipse(x, y, oval, 0.0)
                    || point_inside_rounded_rect(x, y, terminal, 0.0)
                {
                    raw.extend_from_slice(&[124, 45, 18, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let mask = raw
            .chunks_exact(4)
            .map(|pixel| if pixel[3] > 0 { 255 } else { 0 })
            .collect::<Vec<_>>();
        let components = detect_lettering_component_primitives(&mask, width, height).unwrap();
        assert_eq!(components.len(), 5);
        assert!(matches!(components[0], ComponentPrimitive::RoundedRect(_)));
        assert!(matches!(components[1], ComponentPrimitive::LobeBridge(_)));
        assert!(matches!(components[2], ComponentPrimitive::Polygon(_)));
        assert!(matches!(components[3], ComponentPrimitive::Ellipse(_)));
        assert!(matches!(components[4], ComponentPrimitive::RoundedRect(_)));

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);

        assert_eq!(vectorization.path_count, 5);
        assert_eq!(vectorization.node_count, 28);
        let lettering_group = vectorization
            .scene_graph
            .groups
            .iter()
            .find(|group| group.metadata["relationship"] == "lettering_like_group")
            .unwrap();
        assert_eq!(
            lettering_group.metadata["lettering_group_kind"],
            "mixed_component_logotype"
        );
        assert_eq!(lettering_group.metadata["glyph_component_count"], 5);
        assert_eq!(lettering_group.metadata["counter_count"], 0);
        assert_eq!(lettering_group.metadata["polygon_component_count"], 1);
        assert_eq!(lettering_group.metadata["lobe_bridge_component_count"], 1);
        assert_eq!(
            lettering_group.metadata["stroke_contrast_component_count"],
            1
        );
        assert_eq!(
            lettering_group.metadata["ocr_text"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn editable_color_segments_recover_rounded_counter_wordmark_group() {
        let width = 196;
        let height = 72;
        let first_round = RoundedRect {
            rect: Rect {
                x: 10,
                y: 14,
                width: 12,
                height: 44,
            },
            rx: 6.0,
            ry: 6.0,
        };
        let counter_rect = Rect {
            x: 36,
            y: 18,
            width: 24,
            height: 40,
        };
        let rounded_counter = RoundedRect {
            rect: Rect {
                x: 42,
                y: 28,
                width: 12,
                height: 18,
            },
            rx: 5.0,
            ry: 5.0,
        };
        let taper = vec![
            Point { x: 78, y: 58 },
            Point { x: 90, y: 20 },
            Point { x: 106, y: 20 },
            Point { x: 118, y: 58 },
        ];
        let oval = Ellipse {
            cx: 140.0,
            cy: 39.0,
            rx: 10.0,
            ry: 19.0,
        };
        let terminal = RoundedRect {
            rect: Rect {
                x: 170,
                y: 26,
                width: 16,
                height: 32,
            },
            rx: 8.0,
            ry: 8.0,
        };
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let px = f64::from(x) + 0.5;
                let py = f64::from(y) + 0.5;
                let inside_counter_rect = x >= counter_rect.x
                    && y >= counter_rect.y
                    && x < counter_rect.x + counter_rect.width
                    && y < counter_rect.y + counter_rect.height
                    && !point_inside_rounded_rect(x, y, rounded_counter, 0.0);
                if point_inside_rounded_rect(x, y, first_round, 0.0)
                    || inside_counter_rect
                    || point_inside_polygon(px, py, &taper)
                    || point_inside_ellipse(x, y, oval, 0.0)
                    || point_inside_rounded_rect(x, y, terminal, 0.0)
                {
                    raw.extend_from_slice(&[30, 64, 175, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);

        assert_eq!(vectorization.path_count, 5);
        assert_eq!(vectorization.node_count, 29);
        assert!(vectorization.scene_graph.nodes.iter().any(|node| {
            node.kind == "compound_path"
                && node.metadata["negative_shape_hint"] == "rounded_rectangle"
        }));
        let lettering_group = vectorization
            .scene_graph
            .groups
            .iter()
            .find(|group| group.metadata["relationship"] == "lettering_like_group")
            .unwrap();
        assert_eq!(
            lettering_group.metadata["lettering_group_kind"],
            "mixed_component_logotype"
        );
        assert_eq!(lettering_group.metadata["glyph_component_count"], 5);
        assert_eq!(lettering_group.metadata["counter_count"], 1);
        assert_eq!(lettering_group.metadata["polygon_component_count"], 1);
        assert_eq!(lettering_group.metadata["nonuniform_spacing"], true);
        assert_eq!(
            lettering_group.metadata["ocr_text"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn editable_color_segments_recover_polygon_counter_wordmark_group() {
        let width = 204;
        let height = 72;
        let first_round = RoundedRect {
            rect: Rect {
                x: 10,
                y: 14,
                width: 12,
                height: 44,
            },
            rx: 6.0,
            ry: 6.0,
        };
        let counter_rect = Rect {
            x: 36,
            y: 18,
            width: 28,
            height: 40,
        };
        let diamond_counter = vec![
            Point { x: 50, y: 27 },
            Point { x: 60, y: 38 },
            Point { x: 50, y: 49 },
            Point { x: 40, y: 38 },
        ];
        let taper = vec![
            Point { x: 82, y: 58 },
            Point { x: 94, y: 20 },
            Point { x: 110, y: 20 },
            Point { x: 122, y: 58 },
        ];
        let oval = Ellipse {
            cx: 144.0,
            cy: 39.0,
            rx: 10.0,
            ry: 19.0,
        };
        let terminal = RoundedRect {
            rect: Rect {
                x: 178,
                y: 26,
                width: 16,
                height: 32,
            },
            rx: 8.0,
            ry: 8.0,
        };
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let px = f64::from(x) + 0.5;
                let py = f64::from(y) + 0.5;
                let inside_counter_rect = x >= counter_rect.x
                    && y >= counter_rect.y
                    && x < counter_rect.x + counter_rect.width
                    && y < counter_rect.y + counter_rect.height
                    && !point_inside_polygon(px, py, &diamond_counter);
                if point_inside_rounded_rect(x, y, first_round, 0.0)
                    || inside_counter_rect
                    || point_inside_polygon(px, py, &taper)
                    || point_inside_ellipse(x, y, oval, 0.0)
                    || point_inside_rounded_rect(x, y, terminal, 0.0)
                {
                    raw.extend_from_slice(&[14, 63, 107, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let mask = raw
            .chunks_exact(4)
            .map(|pixel| if pixel[3] > 0 { 255 } else { 0 })
            .collect::<Vec<_>>();
        let candidates =
            detect_lettering_component_primitive_candidates(&mask, width, height).unwrap();
        assert_eq!(candidates.len(), 5);
        let components = detect_lettering_component_primitives(&mask, width, height).unwrap();
        assert_eq!(components.len(), 5);
        assert!(matches!(components[0], ComponentPrimitive::RoundedRect(_)));
        assert!(matches!(
            components[1],
            ComponentPrimitive::RectPolygonCutout(_)
        ));
        assert!(matches!(components[2], ComponentPrimitive::Polygon(_)));
        assert!(matches!(components[3], ComponentPrimitive::Ellipse(_)));
        assert!(matches!(components[4], ComponentPrimitive::RoundedRect(_)));

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);

        assert_eq!(vectorization.path_count, 5);
        assert!(vectorization.scene_graph.nodes.iter().any(|node| {
            node.kind == "compound_path"
                && node.metadata["negative_shape_hint"] == "polygon"
                && node.metadata["cutout_point_count"] == 4
        }));
        let lettering_group = vectorization
            .scene_graph
            .groups
            .iter()
            .find(|group| group.metadata["relationship"] == "lettering_like_group")
            .unwrap();
        assert_eq!(
            lettering_group.metadata["lettering_group_kind"],
            "mixed_component_logotype"
        );
        assert_eq!(lettering_group.metadata["glyph_component_count"], 5);
        assert_eq!(lettering_group.metadata["counter_count"], 1);
        assert_eq!(lettering_group.metadata["polygon_counter_count"], 1);
        assert_eq!(lettering_group.metadata["polygon_component_count"], 1);
        assert_eq!(lettering_group.metadata["nonuniform_spacing"], true);
        assert_eq!(
            lettering_group.metadata["ocr_text"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn editable_color_segments_recover_star_counter_wordmark_group() {
        let width = 224;
        let height = 72;
        let first_round = RoundedRect {
            rect: Rect {
                x: 10,
                y: 14,
                width: 12,
                height: 44,
            },
            rx: 6.0,
            ry: 6.0,
        };
        let counter_rect = Rect {
            x: 36,
            y: 8,
            width: 52,
            height: 50,
        };
        let star_counter = vec![
            Point { x: 62, y: 16 },
            Point { x: 67, y: 30 },
            Point { x: 80, y: 30 },
            Point { x: 70, y: 38 },
            Point { x: 74, y: 52 },
            Point { x: 62, y: 44 },
            Point { x: 50, y: 52 },
            Point { x: 54, y: 38 },
            Point { x: 44, y: 30 },
            Point { x: 57, y: 30 },
        ];
        let taper = vec![
            Point { x: 108, y: 58 },
            Point { x: 120, y: 20 },
            Point { x: 136, y: 20 },
            Point { x: 148, y: 58 },
        ];
        let oval = Ellipse {
            cx: 170.0,
            cy: 39.0,
            rx: 10.0,
            ry: 19.0,
        };
        let terminal = RoundedRect {
            rect: Rect {
                x: 210,
                y: 26,
                width: 16,
                height: 32,
            },
            rx: 8.0,
            ry: 8.0,
        };
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let px = f64::from(x) + 0.5;
                let py = f64::from(y) + 0.5;
                let inside_counter_rect = x >= counter_rect.x
                    && y >= counter_rect.y
                    && x < counter_rect.x + counter_rect.width
                    && y < counter_rect.y + counter_rect.height
                    && !point_inside_polygon(px, py, &star_counter);
                if point_inside_rounded_rect(x, y, first_round, 0.0)
                    || inside_counter_rect
                    || point_inside_polygon(px, py, &taper)
                    || point_inside_ellipse(x, y, oval, 0.0)
                    || point_inside_rounded_rect(x, y, terminal, 0.0)
                {
                    raw.extend_from_slice(&[76, 29, 149, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let mask = raw
            .chunks_exact(4)
            .map(|pixel| if pixel[3] > 0 { 255 } else { 0 })
            .collect::<Vec<_>>();
        let components = detect_lettering_component_primitives(&mask, width, height).unwrap();
        assert_eq!(components.len(), 5);
        assert!(matches!(components[0], ComponentPrimitive::RoundedRect(_)));
        assert!(matches!(
            components[1],
            ComponentPrimitive::RectPolygonCutout(cutout)
                if cutout.cutout.point_count == 10
        ));
        assert!(matches!(components[2], ComponentPrimitive::Polygon(_)));
        assert!(matches!(components[3], ComponentPrimitive::Ellipse(_)));
        assert!(matches!(components[4], ComponentPrimitive::RoundedRect(_)));

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);

        assert_eq!(vectorization.path_count, 5);
        assert!(vectorization.scene_graph.nodes.iter().any(|node| {
            node.kind == "compound_path"
                && node.metadata["negative_shape_hint"] == "polygon"
                && node.metadata["cutout_point_count"] == 10
        }));
        let lettering_group = vectorization
            .scene_graph
            .groups
            .iter()
            .find(|group| group.metadata["relationship"] == "lettering_like_group")
            .unwrap();
        assert_eq!(
            lettering_group.metadata["lettering_group_kind"],
            "mixed_component_logotype"
        );
        assert_eq!(lettering_group.metadata["glyph_component_count"], 5);
        assert_eq!(lettering_group.metadata["counter_count"], 1);
        assert_eq!(lettering_group.metadata["polygon_counter_count"], 1);
        assert_eq!(lettering_group.metadata["star_counter_count"], 1);
        assert_eq!(lettering_group.metadata["polygon_component_count"], 1);
        assert_eq!(lettering_group.metadata["nonuniform_spacing"], true);
        assert_eq!(
            lettering_group.metadata["ocr_text"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn editable_color_segments_recover_ellipse_counter_wordmark_group() {
        let width = 204;
        let height = 72;
        let first_round = RoundedRect {
            rect: Rect {
                x: 10,
                y: 14,
                width: 12,
                height: 44,
            },
            rx: 6.0,
            ry: 6.0,
        };
        let counter_rect = Rect {
            x: 36,
            y: 18,
            width: 28,
            height: 40,
        };
        let ellipse_counter = Ellipse {
            cx: 50.0,
            cy: 38.0,
            rx: 8.0,
            ry: 16.0,
        };
        let taper = vec![
            Point { x: 82, y: 58 },
            Point { x: 94, y: 20 },
            Point { x: 110, y: 20 },
            Point { x: 122, y: 58 },
        ];
        let oval = Ellipse {
            cx: 144.0,
            cy: 39.0,
            rx: 10.0,
            ry: 19.0,
        };
        let terminal = RoundedRect {
            rect: Rect {
                x: 178,
                y: 26,
                width: 16,
                height: 32,
            },
            rx: 8.0,
            ry: 8.0,
        };
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let px = f64::from(x) + 0.5;
                let py = f64::from(y) + 0.5;
                let inside_counter_rect = x >= counter_rect.x
                    && y >= counter_rect.y
                    && x < counter_rect.x + counter_rect.width
                    && y < counter_rect.y + counter_rect.height
                    && !point_inside_ellipse(x, y, ellipse_counter, 0.0);
                if point_inside_rounded_rect(x, y, first_round, 0.0)
                    || inside_counter_rect
                    || point_inside_polygon(px, py, &taper)
                    || point_inside_ellipse(x, y, oval, 0.0)
                    || point_inside_rounded_rect(x, y, terminal, 0.0)
                {
                    raw.extend_from_slice(&[21, 94, 117, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let mask = raw
            .chunks_exact(4)
            .map(|pixel| if pixel[3] > 0 { 255 } else { 0 })
            .collect::<Vec<_>>();
        let components = detect_lettering_component_primitives(&mask, width, height).unwrap();
        assert_eq!(components.len(), 5);
        assert!(matches!(components[0], ComponentPrimitive::RoundedRect(_)));
        assert!(matches!(
            components[1],
            ComponentPrimitive::RectCircleCutout(cutout)
                if circle_axis_mismatch(cutout.circle) > 0.001
        ));
        assert!(matches!(components[2], ComponentPrimitive::Polygon(_)));
        assert!(matches!(components[3], ComponentPrimitive::Ellipse(_)));
        assert!(matches!(components[4], ComponentPrimitive::RoundedRect(_)));

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);

        assert_eq!(vectorization.path_count, 5);
        assert_eq!(vectorization.node_count, 25);
        assert!(vectorization.scene_graph.nodes.iter().any(|node| {
            node.kind == "compound_path"
                && node.metadata["negative_shape_hint"] == "ellipse"
                && node.metadata["cutout_rx"] != node.metadata["cutout_ry"]
        }));
        let lettering_group = vectorization
            .scene_graph
            .groups
            .iter()
            .find(|group| group.metadata["relationship"] == "lettering_like_group")
            .unwrap();
        assert_eq!(
            lettering_group.metadata["lettering_group_kind"],
            "mixed_component_logotype"
        );
        assert_eq!(lettering_group.metadata["glyph_component_count"], 5);
        assert_eq!(lettering_group.metadata["counter_count"], 1);
        assert_eq!(lettering_group.metadata["ellipse_counter_count"], 1);
        assert_eq!(lettering_group.metadata["polygon_component_count"], 1);
        assert_eq!(lettering_group.metadata["nonuniform_spacing"], true);
        assert_eq!(
            lettering_group.metadata["ocr_text"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn editable_color_segments_recover_mixed_counter_wordmark_group() {
        let width = 224;
        let height = 72;
        let first_round = RoundedRect {
            rect: Rect {
                x: 10,
                y: 14,
                width: 12,
                height: 44,
            },
            rx: 6.0,
            ry: 6.0,
        };
        let counter_rect = Rect {
            x: 36,
            y: 18,
            width: 36,
            height: 40,
        };
        let rectangular_counter = Rect {
            x: 42,
            y: 24,
            width: 10,
            height: 12,
        };
        let ellipse_counter = Ellipse {
            cx: 62.0,
            cy: 46.0,
            rx: 6.0,
            ry: 10.0,
        };
        let taper = vec![
            Point { x: 92, y: 58 },
            Point { x: 104, y: 20 },
            Point { x: 120, y: 20 },
            Point { x: 132, y: 58 },
        ];
        let oval = Ellipse {
            cx: 154.0,
            cy: 39.0,
            rx: 10.0,
            ry: 19.0,
        };
        let terminal = RoundedRect {
            rect: Rect {
                x: 198,
                y: 26,
                width: 16,
                height: 32,
            },
            rx: 8.0,
            ry: 8.0,
        };
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let px = f64::from(x) + 0.5;
                let py = f64::from(y) + 0.5;
                let inside_rect_counter = x >= rectangular_counter.x
                    && y >= rectangular_counter.y
                    && x < rectangular_counter.x + rectangular_counter.width
                    && y < rectangular_counter.y + rectangular_counter.height;
                let inside_mixed_counter_rect = x >= counter_rect.x
                    && y >= counter_rect.y
                    && x < counter_rect.x + counter_rect.width
                    && y < counter_rect.y + counter_rect.height
                    && !inside_rect_counter
                    && !point_inside_ellipse(x, y, ellipse_counter, 0.0);
                if point_inside_rounded_rect(x, y, first_round, 0.0)
                    || inside_mixed_counter_rect
                    || point_inside_polygon(px, py, &taper)
                    || point_inside_ellipse(x, y, oval, 0.0)
                    || point_inside_rounded_rect(x, y, terminal, 0.0)
                {
                    raw.extend_from_slice(&[59, 47, 47, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let mask = raw
            .chunks_exact(4)
            .map(|pixel| if pixel[3] > 0 { 255 } else { 0 })
            .collect::<Vec<_>>();
        let components = detect_lettering_component_primitives(&mask, width, height).unwrap();
        assert_eq!(components.len(), 5);
        assert!(matches!(components[0], ComponentPrimitive::RoundedRect(_)));
        assert!(matches!(
            &components[1],
            ComponentPrimitive::RectMixedCutout(cutout) if cutout.cutouts.len() == 2
        ));
        assert!(matches!(components[2], ComponentPrimitive::Polygon(_)));
        assert!(matches!(components[3], ComponentPrimitive::Ellipse(_)));
        assert!(matches!(components[4], ComponentPrimitive::RoundedRect(_)));

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);

        assert_eq!(vectorization.path_count, 5);
        assert_eq!(vectorization.node_count, 29);
        assert!(vectorization.scene_graph.nodes.iter().any(|node| {
            node.kind == "compound_path"
                && node.metadata["negative_shape_hint"] == "mixed"
                && node.metadata["cutout_count"] == 2
        }));
        let lettering_group = vectorization
            .scene_graph
            .groups
            .iter()
            .find(|group| group.metadata["relationship"] == "lettering_like_group")
            .unwrap();
        assert_eq!(
            lettering_group.metadata["lettering_group_kind"],
            "mixed_component_logotype"
        );
        assert_eq!(lettering_group.metadata["glyph_component_count"], 5);
        assert_eq!(lettering_group.metadata["counter_count"], 1);
        assert_eq!(lettering_group.metadata["mixed_counter_count"], 1);
        assert_eq!(lettering_group.metadata["polygon_component_count"], 1);
        assert_eq!(lettering_group.metadata["nonuniform_spacing"], true);
        assert_eq!(
            lettering_group.metadata["ocr_text"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn editable_color_segments_recover_cross_counter_wordmark_group() {
        let width = 224;
        let height = 72;
        let first_round = RoundedRect {
            rect: Rect {
                x: 10,
                y: 14,
                width: 12,
                height: 44,
            },
            rx: 6.0,
            ry: 6.0,
        };
        let counter_rect = Rect {
            x: 36,
            y: 18,
            width: 36,
            height: 40,
        };
        let vertical_counter = Rect {
            x: 53,
            y: 24,
            width: 6,
            height: 28,
        };
        let horizontal_counter = Rect {
            x: 44,
            y: 34,
            width: 24,
            height: 8,
        };
        let taper = vec![
            Point { x: 92, y: 58 },
            Point { x: 104, y: 20 },
            Point { x: 120, y: 20 },
            Point { x: 132, y: 58 },
        ];
        let oval = Ellipse {
            cx: 154.0,
            cy: 39.0,
            rx: 10.0,
            ry: 19.0,
        };
        let terminal = RoundedRect {
            rect: Rect {
                x: 198,
                y: 26,
                width: 16,
                height: 32,
            },
            rx: 8.0,
            ry: 8.0,
        };
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let px = f64::from(x) + 0.5;
                let py = f64::from(y) + 0.5;
                let inside_vertical_counter = x >= vertical_counter.x
                    && y >= vertical_counter.y
                    && x < vertical_counter.x + vertical_counter.width
                    && y < vertical_counter.y + vertical_counter.height;
                let inside_horizontal_counter = x >= horizontal_counter.x
                    && y >= horizontal_counter.y
                    && x < horizontal_counter.x + horizontal_counter.width
                    && y < horizontal_counter.y + horizontal_counter.height;
                let inside_cross_counter_rect = x >= counter_rect.x
                    && y >= counter_rect.y
                    && x < counter_rect.x + counter_rect.width
                    && y < counter_rect.y + counter_rect.height
                    && !inside_vertical_counter
                    && !inside_horizontal_counter;
                if point_inside_rounded_rect(x, y, first_round, 0.0)
                    || inside_cross_counter_rect
                    || point_inside_polygon(px, py, &taper)
                    || point_inside_ellipse(x, y, oval, 0.0)
                    || point_inside_rounded_rect(x, y, terminal, 0.0)
                {
                    raw.extend_from_slice(&[47, 42, 80, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let mask = raw
            .chunks_exact(4)
            .map(|pixel| if pixel[3] > 0 { 255 } else { 0 })
            .collect::<Vec<_>>();
        let components = detect_lettering_component_primitives(&mask, width, height).unwrap();
        assert_eq!(components.len(), 5);
        assert!(matches!(components[0], ComponentPrimitive::RoundedRect(_)));
        assert!(matches!(
            &components[1],
            ComponentPrimitive::RectCrossCutout(cutout) if cutout.cutout.len() == 12
        ));
        assert!(matches!(components[2], ComponentPrimitive::Polygon(_)));
        assert!(matches!(components[3], ComponentPrimitive::Ellipse(_)));
        assert!(matches!(components[4], ComponentPrimitive::RoundedRect(_)));

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);

        assert_eq!(vectorization.path_count, 5);
        assert_eq!(vectorization.node_count, 33);
        assert!(vectorization.scene_graph.nodes.iter().any(|node| {
            node.kind == "compound_path"
                && node.metadata["negative_shape_hint"] == "cross"
                && node.metadata["cutout_count"] == 1
        }));
        let lettering_group = vectorization
            .scene_graph
            .groups
            .iter()
            .find(|group| group.metadata["relationship"] == "lettering_like_group")
            .unwrap();
        assert_eq!(
            lettering_group.metadata["lettering_group_kind"],
            "mixed_component_logotype"
        );
        assert_eq!(lettering_group.metadata["glyph_component_count"], 5);
        assert_eq!(lettering_group.metadata["counter_count"], 1);
        assert_eq!(lettering_group.metadata["cross_counter_count"], 1);
        assert_eq!(lettering_group.metadata["polygon_component_count"], 1);
        assert_eq!(lettering_group.metadata["nonuniform_spacing"], true);
        assert_eq!(
            lettering_group.metadata["ocr_text"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn editable_color_segments_recover_stacked_wordmark_rows() {
        let width = 160;
        let height = 96;
        let top_round = RoundedRect {
            rect: Rect {
                x: 10,
                y: 10,
                width: 10,
                height: 28,
            },
            rx: 5.0,
            ry: 5.0,
        };
        let top_counter = RectCircleCutout {
            rect: Rect {
                x: 30,
                y: 12,
                width: 22,
                height: 26,
            },
            circle: Ellipse {
                cx: 41.0,
                cy: 25.0,
                rx: 5.0,
                ry: 5.0,
            },
        };
        let top_taper = vec![
            Point { x: 62, y: 38 },
            Point { x: 70, y: 12 },
            Point { x: 80, y: 12 },
            Point { x: 86, y: 38 },
        ];
        let top_terminal = RoundedRect {
            rect: Rect {
                x: 98,
                y: 16,
                width: 12,
                height: 22,
            },
            rx: 6.0,
            ry: 6.0,
        };
        let bottom_ellipse = Ellipse {
            cx: 18.0,
            cy: 72.0,
            rx: 8.0,
            ry: 16.0,
        };
        let bottom_taper = vec![
            Point { x: 38, y: 88 },
            Point { x: 46, y: 58 },
            Point { x: 58, y: 58 },
            Point { x: 66, y: 88 },
        ];
        let bottom_counter = RectCircleCutout {
            rect: Rect {
                x: 78,
                y: 58,
                width: 22,
                height: 30,
            },
            circle: Ellipse {
                cx: 89.0,
                cy: 73.0,
                rx: 5.0,
                ry: 5.0,
            },
        };
        let bottom_round = RoundedRect {
            rect: Rect {
                x: 116,
                y: 62,
                width: 16,
                height: 26,
            },
            rx: 8.0,
            ry: 8.0,
        };
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let px = f64::from(x) + 0.5;
                let py = f64::from(y) + 0.5;
                let inside_top_counter = x >= top_counter.rect.x
                    && y >= top_counter.rect.y
                    && x < top_counter.rect.x + top_counter.rect.width
                    && y < top_counter.rect.y + top_counter.rect.height
                    && !point_inside_ellipse(x, y, top_counter.circle, 0.0);
                let inside_bottom_counter = x >= bottom_counter.rect.x
                    && y >= bottom_counter.rect.y
                    && x < bottom_counter.rect.x + bottom_counter.rect.width
                    && y < bottom_counter.rect.y + bottom_counter.rect.height
                    && !point_inside_ellipse(x, y, bottom_counter.circle, 0.0);
                if point_inside_rounded_rect(x, y, top_round, 0.0)
                    || inside_top_counter
                    || point_inside_polygon(px, py, &top_taper)
                    || point_inside_rounded_rect(x, y, top_terminal, 0.0)
                    || point_inside_ellipse(x, y, bottom_ellipse, 0.0)
                    || point_inside_polygon(px, py, &bottom_taper)
                    || inside_bottom_counter
                    || point_inside_rounded_rect(x, y, bottom_round, 0.0)
                {
                    raw.extend_from_slice(&[12, 74, 110, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);

        assert_eq!(vectorization.path_count, 8);
        let lettering_groups = vectorization
            .scene_graph
            .groups
            .iter()
            .filter(|group| group.metadata["relationship"] == "lettering_like_group")
            .collect::<Vec<_>>();
        assert_eq!(lettering_groups.len(), 2, "{lettering_groups:#?}");
        assert!(lettering_groups.iter().all(|group| {
            group.metadata["lettering_group_kind"] == "mixed_component_logotype"
                && group.metadata["glyph_component_count"] == 4
                && group.metadata["counter_count"] == 1
                && group.metadata["polygon_component_count"] == 1
                && group.metadata["ocr_text"] == serde_json::Value::Null
        }));
        assert_ne!(
            lettering_groups[0].metadata["baseline_y"],
            lettering_groups[1].metadata["baseline_y"]
        );
    }

    #[test]
    fn lettering_counter_components_create_lettering_group_with_cutout() {
        let width = 128;
        let height = 48;
        let counter_rect = Rect {
            x: 8,
            y: 8,
            width: 24,
            height: 32,
        };
        let counter = Ellipse {
            cx: 20.0,
            cy: 24.0,
            rx: 7.0,
            ry: 7.0,
        };
        let word_rects = [
            Rect {
                x: 42,
                y: 14,
                width: 8,
                height: 26,
            },
            Rect {
                x: 58,
                y: 8,
                width: 6,
                height: 32,
            },
            Rect {
                x: 72,
                y: 18,
                width: 14,
                height: 22,
            },
            Rect {
                x: 96,
                y: 12,
                width: 10,
                height: 28,
            },
        ];
        let raw = lettering_counter_rgba(width, height, counter_rect, counter, &word_rects);
        let (mask, fill) = alpha_mask_and_dominant_fill(&raw);

        let components = detect_lettering_component_primitives(&mask, width, height).unwrap();
        let vectorization =
            lettering_component_primitives_vectorization(width, height, fill, &components);

        assert_eq!(components.len(), 5);
        assert!(matches!(
            components[0],
            ComponentPrimitive::RectCircleCutout(_)
        ));
        assert_eq!(vectorization.path_count, 5);
        assert_eq!(vectorization.node_count, 24);
        assert_eq!(
            vectorization
                .scene_graph
                .nodes
                .iter()
                .filter(|node| node.kind == "compound_path")
                .count(),
            1
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["relationship"],
            "lettering_like_group"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["counter_count"],
            1
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["cutout_count"],
            1
        );
        assert!(vectorization.svg.contains("fill-rule=\"evenodd\""));
    }

    #[test]
    fn repeated_triangles_become_polygon_instances() {
        let width = 512;
        let height = 512;
        let triangles = [
            vec![
                Point { x: 80, y: 352 },
                Point { x: 128, y: 160 },
                Point { x: 176, y: 352 },
            ],
            vec![
                Point { x: 208, y: 352 },
                Point { x: 256, y: 160 },
                Point { x: 304, y: 352 },
            ],
            vec![
                Point { x: 336, y: 352 },
                Point { x: 384, y: 160 },
                Point { x: 432, y: 352 },
            ],
        ];
        let mask =
            triangles
                .iter()
                .fold(vec![0; (width * height) as usize], |mut mask, triangle| {
                    let component = rasterize_polygon_mask(width, height, triangle);
                    for (target, value) in mask.iter_mut().zip(component) {
                        if value != 0 {
                            *target = value;
                        }
                    }
                    mask
                });

        let detected = detect_polygon_components(&mask, width, height).unwrap();
        let vectorization =
            polygon_components_vectorization(width, height, [9, 105, 218, 255], &detected);

        assert_eq!(detected.len(), 3);
        assert_eq!(vectorization.scene_graph.nodes.len(), 3);
        assert!(
            vectorization
                .scene_graph
                .nodes
                .iter()
                .all(|node| node.kind == "polygon")
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["relationship"],
            "same_color_repetition"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["instance_candidate"],
            true
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["export_strategy"],
            "svg_symbol_use_instances"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["symbol_element"],
            true
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["spacing_kind"],
            "linear"
        );
        assert!(
            vectorization
                .svg
                .contains("<symbol id=\"symbol_polygon_000\"")
        );
        assert!(
            vectorization
                .svg
                .contains("<use href=\"#symbol_polygon_000\"")
        );
    }

    #[test]
    fn repeated_hexagons_become_polygon_instances() {
        let width = 512;
        let height = 512;
        let hexagons = [
            vec![
                Point { x: 112, y: 176 },
                Point { x: 180, y: 216 },
                Point { x: 180, y: 296 },
                Point { x: 112, y: 336 },
                Point { x: 44, y: 296 },
                Point { x: 44, y: 216 },
            ],
            vec![
                Point { x: 256, y: 176 },
                Point { x: 324, y: 216 },
                Point { x: 324, y: 296 },
                Point { x: 256, y: 336 },
                Point { x: 188, y: 296 },
                Point { x: 188, y: 216 },
            ],
            vec![
                Point { x: 400, y: 176 },
                Point { x: 468, y: 216 },
                Point { x: 468, y: 296 },
                Point { x: 400, y: 336 },
                Point { x: 332, y: 296 },
                Point { x: 332, y: 216 },
            ],
        ];
        let mask = hexagons
            .iter()
            .fold(vec![0; (width * height) as usize], |mut mask, hexagon| {
                let component = rasterize_polygon_mask(width, height, hexagon);
                for (target, value) in mask.iter_mut().zip(component) {
                    if value != 0 {
                        *target = value;
                    }
                }
                mask
            });

        let detected = detect_polygon_components(&mask, width, height).unwrap();
        let vectorization =
            polygon_components_vectorization(width, height, [9, 105, 218, 255], &detected);

        assert_eq!(detected.len(), 3);
        assert!(
            vectorization
                .scene_graph
                .nodes
                .iter()
                .all(|node| node.metadata["point_count"] == serde_json::json!(6))
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["instance_candidate"],
            true
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["export_strategy"],
            "svg_symbol_use_instances"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["symbol_element"],
            true
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["spacing_kind"],
            "linear"
        );
        assert!(
            vectorization
                .svg
                .contains("<symbol id=\"symbol_polygon_000\"")
        );
        assert!(
            vectorization
                .svg
                .contains("<use href=\"#symbol_polygon_000\"")
        );
    }

    #[test]
    fn triangle_grid_repetition_exports_polygon_instances() {
        let triangles = vec![
            vec![
                Point { x: 80, y: 224 },
                Point { x: 128, y: 80 },
                Point { x: 176, y: 224 },
            ],
            vec![
                Point { x: 208, y: 224 },
                Point { x: 256, y: 80 },
                Point { x: 304, y: 224 },
            ],
            vec![
                Point { x: 336, y: 224 },
                Point { x: 384, y: 80 },
                Point { x: 432, y: 224 },
            ],
            vec![
                Point { x: 80, y: 432 },
                Point { x: 128, y: 288 },
                Point { x: 176, y: 432 },
            ],
            vec![
                Point { x: 208, y: 432 },
                Point { x: 256, y: 288 },
                Point { x: 304, y: 432 },
            ],
            vec![
                Point { x: 336, y: 432 },
                Point { x: 384, y: 288 },
                Point { x: 432, y: 432 },
            ],
        ];

        assert_polygon_grid_instances(&triangles, 3, 3, 2);
    }

    #[test]
    fn hexagon_grid_repetition_exports_polygon_instances() {
        let hexagons = vec![
            vec![
                Point { x: 128, y: 92 },
                Point { x: 176, y: 120 },
                Point { x: 176, y: 176 },
                Point { x: 128, y: 204 },
                Point { x: 80, y: 176 },
                Point { x: 80, y: 120 },
            ],
            vec![
                Point { x: 256, y: 92 },
                Point { x: 304, y: 120 },
                Point { x: 304, y: 176 },
                Point { x: 256, y: 204 },
                Point { x: 208, y: 176 },
                Point { x: 208, y: 120 },
            ],
            vec![
                Point { x: 384, y: 92 },
                Point { x: 432, y: 120 },
                Point { x: 432, y: 176 },
                Point { x: 384, y: 204 },
                Point { x: 336, y: 176 },
                Point { x: 336, y: 120 },
            ],
            vec![
                Point { x: 128, y: 300 },
                Point { x: 176, y: 328 },
                Point { x: 176, y: 384 },
                Point { x: 128, y: 412 },
                Point { x: 80, y: 384 },
                Point { x: 80, y: 328 },
            ],
            vec![
                Point { x: 256, y: 300 },
                Point { x: 304, y: 328 },
                Point { x: 304, y: 384 },
                Point { x: 256, y: 412 },
                Point { x: 208, y: 384 },
                Point { x: 208, y: 328 },
            ],
            vec![
                Point { x: 384, y: 300 },
                Point { x: 432, y: 328 },
                Point { x: 432, y: 384 },
                Point { x: 384, y: 412 },
                Point { x: 336, y: 384 },
                Point { x: 336, y: 328 },
            ],
        ];

        assert_polygon_grid_instances(&hexagons, 6, 3, 2);
    }

    #[test]
    fn star_grid_repetition_exports_polygon_instances() {
        let stars = vec![
            vec![
                Point { x: 176, y: 48 },
                Point { x: 194, y: 96 },
                Point { x: 248, y: 97 },
                Point { x: 205, y: 128 },
                Point { x: 220, y: 176 },
                Point { x: 176, y: 147 },
                Point { x: 132, y: 176 },
                Point { x: 147, y: 128 },
                Point { x: 104, y: 97 },
                Point { x: 158, y: 96 },
            ],
            vec![
                Point { x: 336, y: 48 },
                Point { x: 354, y: 96 },
                Point { x: 408, y: 97 },
                Point { x: 365, y: 128 },
                Point { x: 380, y: 176 },
                Point { x: 336, y: 147 },
                Point { x: 292, y: 176 },
                Point { x: 307, y: 128 },
                Point { x: 264, y: 97 },
                Point { x: 318, y: 96 },
            ],
            vec![
                Point { x: 176, y: 192 },
                Point { x: 194, y: 240 },
                Point { x: 248, y: 241 },
                Point { x: 205, y: 272 },
                Point { x: 220, y: 320 },
                Point { x: 176, y: 291 },
                Point { x: 132, y: 320 },
                Point { x: 147, y: 272 },
                Point { x: 104, y: 241 },
                Point { x: 158, y: 240 },
            ],
            vec![
                Point { x: 336, y: 192 },
                Point { x: 354, y: 240 },
                Point { x: 408, y: 241 },
                Point { x: 365, y: 272 },
                Point { x: 380, y: 320 },
                Point { x: 336, y: 291 },
                Point { x: 292, y: 320 },
                Point { x: 307, y: 272 },
                Point { x: 264, y: 241 },
                Point { x: 318, y: 240 },
            ],
            vec![
                Point { x: 176, y: 336 },
                Point { x: 194, y: 384 },
                Point { x: 248, y: 385 },
                Point { x: 205, y: 416 },
                Point { x: 220, y: 464 },
                Point { x: 176, y: 435 },
                Point { x: 132, y: 464 },
                Point { x: 147, y: 416 },
                Point { x: 104, y: 385 },
                Point { x: 158, y: 384 },
            ],
            vec![
                Point { x: 336, y: 336 },
                Point { x: 354, y: 384 },
                Point { x: 408, y: 385 },
                Point { x: 365, y: 416 },
                Point { x: 380, y: 464 },
                Point { x: 336, y: 435 },
                Point { x: 292, y: 464 },
                Point { x: 307, y: 416 },
                Point { x: 264, y: 385 },
                Point { x: 318, y: 384 },
            ],
        ];

        assert_polygon_grid_instances(&stars, 10, 2, 3);
    }

    #[test]
    fn nonuniform_repeated_triangles_stay_non_instance_group() {
        let width = 512;
        let height = 512;
        let triangles = [
            vec![
                Point { x: 64, y: 352 },
                Point { x: 112, y: 160 },
                Point { x: 160, y: 352 },
            ],
            vec![
                Point { x: 200, y: 352 },
                Point { x: 248, y: 160 },
                Point { x: 296, y: 352 },
            ],
            vec![
                Point { x: 352, y: 352 },
                Point { x: 400, y: 160 },
                Point { x: 448, y: 352 },
            ],
        ];
        let mask =
            triangles
                .iter()
                .fold(vec![0; (width * height) as usize], |mut mask, triangle| {
                    let component = rasterize_polygon_mask(width, height, triangle);
                    for (target, value) in mask.iter_mut().zip(component) {
                        if value != 0 {
                            *target = value;
                        }
                    }
                    mask
                });

        let detected = detect_polygon_components(&mask, width, height).unwrap();
        let vectorization =
            polygon_components_vectorization(width, height, [9, 105, 218, 255], &detected);

        assert_eq!(detected.len(), 3);
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["relationship"],
            "same_color_repetition"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["uniform_size"],
            true
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["uniform_spacing"],
            false
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["instance_candidate"],
            false
        );
        assert!(!vectorization.svg.contains("<defs>"));
        assert!(
            !vectorization
                .svg
                .contains("<use href=\"#symbol_polygon_000\"")
        );
    }

    #[test]
    fn detects_circle_behind_rectangle_occlusion() {
        let width = 512;
        let height = 512;
        let circle = Ellipse {
            cx: 224.0,
            cy: 256.0,
            rx: 128.0,
            ry: 128.0,
        };
        let rect = Rect {
            x: 224,
            y: 128,
            width: 176,
            height: 256,
        };
        let raw = occlusion_rgba(width, height, circle, rect);

        let occlusion = detect_ellipse_behind_rectangle_occlusion(&raw, width, height, 0).unwrap();
        assert_eq!(occlusion.occluder, rect);
        assert_eq!(occlusion.ellipse.cx, 224.0);
        assert_eq!(occlusion.ellipse.cy, 256.0);
        assert_eq!(occlusion.ellipse.rx, 128.0);
        assert!(occlusion.confidence > 0.99);

        let vectorization =
            ellipse_behind_rectangle_occlusion_vectorization(width, height, occlusion)
                .with_editability_metadata();
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.node_count, 8);
        assert!(
            vectorization.svg.find("<circle").unwrap() < vectorization.svg.find("<rect").unwrap()
        );
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "circle");
        assert_eq!(vectorization.scene_graph.nodes[0].metadata["amodal"], true);
        assert_eq!(vectorization.scene_graph.nodes[0].metadata["z_order"], 0);
        assert_eq!(vectorization.scene_graph.nodes[1].kind, "rectangle");
        assert_eq!(vectorization.scene_graph.nodes[1].metadata["z_order"], 1);
    }

    #[test]
    fn detects_ellipse_behind_rectangle_occlusion() {
        let width = 512;
        let height = 512;
        let ellipse = Ellipse {
            cx: 224.0,
            cy: 256.0,
            rx: 144.0,
            ry: 96.0,
        };
        let rect = Rect {
            x: 224,
            y: 160,
            width: 184,
            height: 192,
        };
        let raw = occlusion_rgba(width, height, ellipse, rect);

        let occlusion = detect_ellipse_behind_rectangle_occlusion(&raw, width, height, 0).unwrap();
        assert_eq!(occlusion.occluder, rect);
        assert_eq!(occlusion.ellipse.cx, 224.0);
        assert_eq!(occlusion.ellipse.cy, 256.0);
        assert_eq!(occlusion.ellipse.rx, 144.0);
        assert_eq!(occlusion.ellipse.ry, 96.0);
        assert!(occlusion.confidence > 0.99);

        let vectorization =
            ellipse_behind_rectangle_occlusion_vectorization(width, height, occlusion)
                .with_editability_metadata();
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.node_count, 8);
        assert!(
            vectorization.svg.find("<ellipse").unwrap() < vectorization.svg.find("<rect").unwrap()
        );
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_occluded_ellipse_layers"
        );
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "ellipse");
        assert_eq!(vectorization.scene_graph.nodes[0].metadata["amodal"], true);
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["construction"],
            "amodal_full_ellipse"
        );
        assert_eq!(vectorization.scene_graph.nodes[0].metadata["z_order"], 0);
        assert_eq!(vectorization.scene_graph.nodes[1].kind, "rectangle");
        assert_eq!(vectorization.scene_graph.nodes[1].metadata["z_order"], 1);
    }

    #[test]
    fn detects_circle_behind_circle_occlusion() {
        let width = 512;
        let height = 512;
        let base_circle = Ellipse {
            cx: 224.0,
            cy: 256.0,
            rx: 128.0,
            ry: 128.0,
        };
        let occluder = Ellipse {
            cx: 320.0,
            cy: 256.0,
            rx: 96.0,
            ry: 96.0,
        };
        let base_fill = [31, 111, 235, 255];
        let occluder_fill = [215, 58, 73, 255];
        let raw = ellipse_ellipse_overlay_rgba(
            width,
            height,
            base_circle,
            occluder,
            base_fill,
            occluder_fill,
        );

        let overlay = detect_circle_behind_circle_occlusion(&raw, width, height, 0).unwrap();
        assert_eq!(overlay.base_fill, base_fill);
        assert_eq!(overlay.foreground_fill, occluder_fill);
        assert!((overlay.base_ellipse.cx - base_circle.cx).abs() <= 1.0);
        assert!((overlay.base_ellipse.rx - base_circle.rx).abs() <= 1.0);
        assert_eq!(overlay.foreground_ellipse, occluder);
        assert!(overlay.confidence > 0.99);

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_circle_with_foreground_circle_layer"
        );
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.node_count, 8);
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "circle");
        assert_eq!(vectorization.scene_graph.nodes[1].kind, "circle");
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["construction"],
            "amodal_full_circle"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["construction"],
            "foreground_circle"
        );
        assert_eq!(vectorization.scene_graph.nodes[0].metadata["z_order"], 0);
        assert_eq!(vectorization.scene_graph.nodes[1].metadata["z_order"], 1);
    }

    #[test]
    fn detects_circle_behind_ellipse_occlusion() {
        let width = 512;
        let height = 512;
        let base_circle = Ellipse {
            cx: 224.0,
            cy: 256.0,
            rx: 128.0,
            ry: 128.0,
        };
        let occluder = Ellipse {
            cx: 320.0,
            cy: 256.0,
            rx: 112.0,
            ry: 80.0,
        };
        let base_fill = [31, 111, 235, 255];
        let occluder_fill = [215, 58, 73, 255];
        let raw = ellipse_ellipse_overlay_rgba(
            width,
            height,
            base_circle,
            occluder,
            base_fill,
            occluder_fill,
        );

        assert!(detect_circle_behind_circle_occlusion(&raw, width, height, 0).is_none());
        let overlay =
            detect_circle_behind_axis_aligned_ellipse_occlusion(&raw, width, height, 0).unwrap();
        assert_eq!(overlay.base_fill, base_fill);
        assert_eq!(overlay.foreground_fill, occluder_fill);
        assert!((overlay.base_ellipse.cx - base_circle.cx).abs() <= 1.0);
        assert!((overlay.base_ellipse.rx - base_circle.rx).abs() <= 1.0);
        assert_eq!(overlay.foreground_ellipse, occluder);
        assert!(overlay.confidence > 0.98);

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_circle_with_foreground_ellipse_layer"
        );
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.node_count, 8);
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "circle");
        assert_eq!(vectorization.scene_graph.nodes[1].kind, "ellipse");
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["construction"],
            "amodal_full_circle"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["construction"],
            "foreground_ellipse"
        );
    }

    #[test]
    fn detects_ellipse_occlusion_with_circle_and_ellipse_foregrounds() {
        let width = 512;
        let height = 512;
        let base_ellipse = Ellipse {
            cx: 224.0,
            cy: 256.0,
            rx: 144.0,
            ry: 96.0,
        };
        let base_fill = [31, 111, 235, 255];
        let occluder_fill = [215, 58, 73, 255];
        let circle_occluder = Ellipse {
            cx: 320.0,
            cy: 184.0,
            rx: 80.0,
            ry: 80.0,
        };
        let ellipse_occluder = Ellipse {
            cx: 320.0,
            cy: 184.0,
            rx: 112.0,
            ry: 72.0,
        };

        for (occluder, expected_scene_id, expected_foreground_kind) in [
            (
                circle_occluder,
                "editable_ellipse_with_foreground_circle_layer",
                "circle",
            ),
            (
                ellipse_occluder,
                "editable_ellipse_with_foreground_ellipse_layer",
                "ellipse",
            ),
        ] {
            let raw = ellipse_ellipse_overlay_rgba(
                width,
                height,
                base_ellipse,
                occluder,
                base_fill,
                occluder_fill,
            );
            let overlay = detect_ellipse_behind_ellipse_overlay(&raw, width, height, 0).unwrap();
            assert_eq!(overlay.base_fill, base_fill);
            assert_eq!(overlay.foreground_fill, occluder_fill);
            assert!((overlay.base_ellipse.cx - base_ellipse.cx).abs() <= 1.0);
            assert!((overlay.base_ellipse.rx - base_ellipse.rx).abs() <= 1.0);
            assert_eq!(overlay.foreground_ellipse, occluder);
            assert!(overlay.confidence > 0.91);

            let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);
            assert_eq!(vectorization.scene_graph.scene_id, expected_scene_id);
            assert_eq!(vectorization.path_count, 2);
            assert_eq!(vectorization.node_count, 8);
            assert_eq!(vectorization.scene_graph.nodes[0].kind, "ellipse");
            assert_eq!(
                vectorization.scene_graph.nodes[1].kind,
                expected_foreground_kind
            );
            assert_eq!(
                vectorization.scene_graph.nodes[0].metadata["construction"],
                "amodal_full_ellipse"
            );
        }
    }

    #[test]
    fn circle_occlusion_detector_ignores_contained_foreground_circle() {
        let width = 128;
        let height = 128;
        let base_circle = Ellipse {
            cx: 64.0,
            cy: 64.0,
            rx: 48.0,
            ry: 48.0,
        };
        let foreground_circle = Ellipse {
            cx: 78.0,
            cy: 60.0,
            rx: 14.0,
            ry: 14.0,
        };
        let raw = ellipse_ellipse_overlay_rgba(
            width,
            height,
            base_circle,
            foreground_circle,
            [29, 78, 216, 255],
            [249, 115, 22, 255],
        );

        assert!(detect_circle_behind_circle_occlusion(&raw, width, height, 0).is_none());
        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_circle_with_foreground_circle_layer"
        );
    }

    #[test]
    fn visible_remainder_fallback_records_amodal_uncertainty() {
        let raw = vec![
            31, 111, 235, 255, 31, 111, 235, 255, 215, 58, 73, 255, 215, 58, 73, 255,
        ];

        let fallback = visible_remainder_occlusion_fallback_from_rgba(&raw, 4, 1, 0, 0.42);
        assert_eq!(
            fallback.scene_graph.scene_id,
            "visible_remainder_occlusion_fallback"
        );
        assert_eq!(
            fallback.scene_graph.metadata["amodal_reconstruction"],
            "fallback_visible_remainder"
        );
        assert_eq!(fallback.scene_graph.metadata["amodal_uncertainty"], true);
        assert_eq!(fallback.scene_graph.metadata["amodal_confidence"], 0.42);
    }

    #[test]
    fn degraded_fragmented_color_circle_uses_alpha_geometry_fallback() {
        let width = 64;
        let height = 64;
        let circle = Ellipse {
            cx: 32.0,
            cy: 32.0,
            rx: 18.0,
            ry: 18.0,
        };
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                if point_inside_ellipse(x, y, circle, 0.0) {
                    raw.extend_from_slice(&[
                        80 + ((x + y) % 24) as u8,
                        40 + ((x * 3 + y) % 24) as u8,
                        180 + ((x + y * 5) % 24) as u8,
                        255,
                    ]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let color_seeds = dominant_opaque_color_seeds(&raw);
        assert!(color_seeds.len() > 8);
        let vectorization =
            degraded_alpha_primitive_from_rgba(&raw, width, height, &color_seeds).unwrap();

        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_degraded_alpha_primitive"
        );
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "circle");
        assert_eq!(
            vectorization.scene_graph.metadata["degradation_fallback"],
            "alpha_geometry_from_fragmented_color"
        );
    }

    #[test]
    fn degraded_fragmented_color_polygon_uses_alpha_geometry_fallback() {
        let width = 64;
        let height = 64;
        let polygon = vec![
            Point { x: 32, y: 10 },
            Point { x: 50, y: 21 },
            Point { x: 50, y: 43 },
            Point { x: 32, y: 54 },
            Point { x: 14, y: 43 },
            Point { x: 14, y: 21 },
        ];
        let mask = rasterize_polygon_mask(width, height, &polygon);
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                if is_on(&mask, width, height, x, y) {
                    raw.extend_from_slice(&[
                        160 + ((x + y) % 24) as u8,
                        40 + ((x * 3 + y) % 24) as u8,
                        190 + ((x + y * 5) % 24) as u8,
                        255,
                    ]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let color_seeds = dominant_opaque_color_seeds(&raw);
        assert!(color_seeds.len() > 8);
        let vectorization =
            degraded_alpha_primitive_from_rgba(&raw, width, height, &color_seeds).unwrap();

        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_degraded_alpha_primitive"
        );
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "polygon");
        assert!(vectorization.svg.contains("<polygon"));
        assert_eq!(
            vectorization.scene_graph.metadata["degradation_fallback"],
            "alpha_geometry_from_fragmented_color"
        );
    }

    #[test]
    fn degraded_fragmented_color_rectangle_uses_axis_aligned_fallback() {
        let width = 64;
        let height = 64;
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                if (14..50).contains(&x) && (18..46).contains(&y) {
                    raw.extend_from_slice(&[
                        150 + ((x + y) % 24) as u8,
                        30 + ((x * 3 + y) % 24) as u8,
                        90 + ((x + y * 5) % 24) as u8,
                        255,
                    ]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let color_seeds = dominant_opaque_color_seeds(&raw);
        assert!(color_seeds.len() > 8);
        let vectorization =
            degraded_alpha_primitive_from_rgba(&raw, width, height, &color_seeds).unwrap();

        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_degraded_alpha_primitive"
        );
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "rectangle");
        assert!(vectorization.svg.contains("<rect"));
        assert_eq!(
            vectorization.scene_graph.metadata["degradation_fallback"],
            "alpha_geometry_from_fragmented_color"
        );
    }

    #[test]
    fn degraded_color_seed_cluster_tolerates_sparse_outliers() {
        let mut seeds = Vec::new();
        for offset in 0..20 {
            seeds.push([96 + offset, 48 + (offset / 2), 176 + (offset / 3), 255]);
        }
        seeds.push([8, 8, 8, 255]);
        seeds.push([248, 244, 240, 255]);

        assert!(compact_opaque_color_seed_cluster(&seeds));
    }

    #[test]
    fn degraded_fragmented_color_fallback_rejects_wide_color_cluster() {
        let width = 64;
        let height = 64;
        let polygon = vec![
            Point { x: 32, y: 10 },
            Point { x: 50, y: 21 },
            Point { x: 50, y: 43 },
            Point { x: 32, y: 54 },
            Point { x: 14, y: 43 },
            Point { x: 14, y: 21 },
        ];
        let mask = rasterize_polygon_mask(width, height, &polygon);
        let colors = [
            [20, 40, 200, 255],
            [220, 40, 40, 255],
            [40, 180, 80, 255],
            [240, 180, 20, 255],
            [120, 40, 220, 255],
            [20, 190, 220, 255],
            [220, 80, 180, 255],
            [80, 90, 60, 255],
            [245, 245, 245, 255],
        ];
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                if is_on(&mask, width, height, x, y) {
                    raw.extend_from_slice(&colors[((x + y) % colors.len() as u32) as usize]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let color_seeds = dominant_opaque_color_seeds(&raw);
        assert!(color_seeds.len() > 8);

        assert!(degraded_alpha_primitive_from_rgba(&raw, width, height, &color_seeds).is_none());
    }

    #[test]
    fn material_gradient_uses_svg_gradient_shape() {
        let width = 128;
        let height = 96;
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                if (16..112).contains(&x) && (16..80).contains(&y) {
                    let t = (x - 16) as f64 / 95.0;
                    let red = (31.0 + (191.0 - 31.0) * t).round() as u8;
                    let green = (111.0 + (57.0 - 111.0) * t).round() as u8;
                    let blue = (235.0 + (137.0 - 235.0) * t).round() as u8;
                    raw.extend_from_slice(&[red, green, blue, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let vectorization = material_vectorization_from_rgba(&raw, width, height).unwrap();

        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_gradient_material"
        );
        assert_eq!(vectorization.path_count, 1);
        assert_eq!(vectorization.node_count, 4);
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "gradient_material");
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["material_kind"],
            "gradient"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["strategy"],
            "reconstruct_material"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["gradient_kind"],
            "linear_x"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["shape_hint"],
            "rectangle"
        );
        assert_eq!(
            vectorization.scene_graph.metadata["material_export"],
            "gradient_reconstruction"
        );
        assert!(vectorization.svg.contains("<linearGradient"));
        assert!(vectorization.svg.contains("<rect"));
        assert!(!vectorization.svg.contains("<path"));
    }

    #[test]
    fn material_gradient_with_foreground_rectangle_uses_layered_svg() {
        let width = 160;
        let height = 128;
        let base = Rect {
            x: 16,
            y: 16,
            width: 128,
            height: 96,
        };
        let foreground = Rect {
            x: 56,
            y: 48,
            width: 48,
            height: 32,
        };
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                if x >= foreground.x
                    && x < foreground.x + foreground.width
                    && y >= foreground.y
                    && y < foreground.y + foreground.height
                {
                    raw.extend_from_slice(&[255, 255, 255, 255]);
                } else if x >= base.x
                    && x < base.x + base.width
                    && y >= base.y
                    && y < base.y + base.height
                {
                    let t = (x - base.x) as f64 / f64::from(base.width - 1);
                    let red = (31.0 + (191.0 - 31.0) * t).round() as u8;
                    let green = (111.0 + (57.0 - 111.0) * t).round() as u8;
                    let blue = (235.0 + (137.0 - 235.0) * t).round() as u8;
                    raw.extend_from_slice(&[red, green, blue, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let vectorization = material_vectorization_from_rgba(&raw, width, height).unwrap();

        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_gradient_material_layers"
        );
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.node_count, 8);
        assert_eq!(
            vectorization.scene_graph.metadata["material_export"],
            "gradient_reconstruction_with_foreground"
        );
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "gradient_material");
        assert_eq!(vectorization.scene_graph.nodes[1].kind, "rectangle");
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["construction"],
            "foreground_material_shape"
        );
        assert!(vectorization.svg.contains("<linearGradient"));
        assert_eq!(vectorization.svg.matches("<rect").count(), 2);
    }

    #[test]
    fn material_gradient_with_colored_foreground_circle_preserves_fill() {
        let width = 160;
        let height = 128;
        let base = Rect {
            x: 16,
            y: 16,
            width: 128,
            height: 96,
        };
        let foreground = Ellipse {
            cx: 80.0,
            cy: 64.0,
            rx: 24.0,
            ry: 24.0,
        };
        let foreground_fill = [245, 158, 11, 255];
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                if point_inside_ellipse(x, y, foreground, 0.0) {
                    raw.extend_from_slice(&foreground_fill);
                } else if x >= base.x
                    && x < base.x + base.width
                    && y >= base.y
                    && y < base.y + base.height
                {
                    let t = (x - base.x) as f64 / f64::from(base.width - 1);
                    let red = (31.0 + (191.0 - 31.0) * t).round() as u8;
                    let green = (111.0 + (57.0 - 111.0) * t).round() as u8;
                    let blue = (235.0 + (137.0 - 235.0) * t).round() as u8;
                    raw.extend_from_slice(&[red, green, blue, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let vectorization = material_vectorization_from_rgba(&raw, width, height).unwrap();

        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_gradient_material_layers"
        );
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.scene_graph.nodes[1].kind, "circle");
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["fill"],
            "#f59e0b"
        );
        assert!(vectorization.svg.contains(r##"fill="#f59e0b""##));
    }

    #[test]
    fn material_gradient_with_foreground_ellipse_uses_layered_svg() {
        let width = 512;
        let height = 512;
        let base = Rect {
            x: 96,
            y: 128,
            width: 320,
            height: 256,
        };
        let foreground = Ellipse {
            cx: 256.0,
            cy: 256.0,
            rx: 72.0,
            ry: 44.0,
        };
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                if point_inside_ellipse(x, y, foreground, 0.0) {
                    raw.extend_from_slice(&[255, 255, 255, 255]);
                } else if x >= base.x
                    && x < base.x + base.width
                    && y >= base.y
                    && y < base.y + base.height
                {
                    let t = (x - base.x) as f64 / f64::from(base.width - 1);
                    let red = (31.0 + (191.0 - 31.0) * t).round() as u8;
                    let green = (111.0 + (57.0 - 111.0) * t).round() as u8;
                    let blue = (235.0 + (137.0 - 235.0) * t).round() as u8;
                    raw.extend_from_slice(&[red, green, blue, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let vectorization = material_vectorization_from_rgba(&raw, width, height).unwrap();

        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_gradient_material_layers"
        );
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "gradient_material");
        assert_eq!(vectorization.scene_graph.nodes[1].kind, "ellipse");
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["construction"],
            "foreground_material_shape"
        );
        assert!(
            vectorization.scene_graph.nodes[1]
                .metadata
                .contains_key("radius_x")
        );
        assert!(vectorization.svg.contains("<linearGradient"));
        assert!(vectorization.svg.contains("<ellipse"));
    }

    #[test]
    fn material_radial_gradient_uses_svg_radial_gradient_shape() {
        let width = 128;
        let height = 128;
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        let rect = Rect {
            x: 24,
            y: 24,
            width: 80,
            height: 80,
        };
        let center_x = f64::from(rect.x) + f64::from(rect.width) / 2.0;
        let center_y = f64::from(rect.y) + f64::from(rect.height) / 2.0;
        let max_radius = f64::from(rect.width.min(rect.height)) * 0.5 * 1.4;
        for y in 0..height {
            for x in 0..width {
                if x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
                {
                    let distance = ((f64::from(x) + 0.5 - center_x).powi(2)
                        + (f64::from(y) + 0.5 - center_y).powi(2))
                    .sqrt();
                    let t = (distance / max_radius).clamp(0.0, 1.0);
                    let red = (31.0 + (191.0 - 31.0) * t).round() as u8;
                    let green = (111.0 + (57.0 - 111.0) * t).round() as u8;
                    let blue = (235.0 + (137.0 - 235.0) * t).round() as u8;
                    raw.extend_from_slice(&[red, green, blue, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let vectorization = material_vectorization_from_rgba(&raw, width, height).unwrap();

        assert_eq!(vectorization.scene_graph.nodes[0].kind, "gradient_material");
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["gradient_kind"],
            "radial"
        );
        assert_eq!(
            vectorization.scene_graph.metadata["material_export"],
            "gradient_reconstruction"
        );
        assert!(vectorization.svg.contains("<radialGradient"));
        assert!(vectorization.svg.contains("<rect"));
    }

    #[test]
    fn material_transparency_uses_svg_opacity_shape() {
        let width = 96;
        let height = 96;
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                if (16..80).contains(&x) && (16..80).contains(&y) {
                    raw.extend_from_slice(&[22, 163, 74, 128]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }

        let vectorization = material_vectorization_from_rgba(&raw, width, height).unwrap();

        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_transparency_material"
        );
        assert_eq!(vectorization.path_count, 1);
        assert_eq!(vectorization.node_count, 4);
        assert_eq!(
            vectorization.scene_graph.nodes[0].kind,
            "transparency_material"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["material_kind"],
            "transparency"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["strategy"],
            "reconstruct_material"
        );
        assert_eq!(
            vectorization.scene_graph.metadata["material_export"],
            "transparency_reconstruction"
        );
        assert!(!vectorization.svg.contains("<linearGradient"));
        assert!(vectorization.svg.contains("fill-opacity"));
        assert!(vectorization.svg.contains("<rect"));
    }

    #[test]
    fn material_shadow_uses_svg_shadow_and_foreground_shapes() {
        let width = 128;
        let height = 112;
        let shadow = Ellipse {
            cx: 64.0,
            cy: 74.0,
            rx: 44.0,
            ry: 20.0,
        };
        let foreground = RoundedRect {
            rect: Rect {
                x: 36,
                y: 36,
                width: 56,
                height: 36,
            },
            rx: 8.0,
            ry: 8.0,
        };
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                if point_inside_rounded_rect(x, y, foreground, 0.0) {
                    raw.extend_from_slice(&[31, 111, 235, 255]);
                } else {
                    let px = (f64::from(x) + 0.5 - shadow.cx) / shadow.rx;
                    let py = (f64::from(y) + 0.5 - shadow.cy) / shadow.ry;
                    let distance = (px * px + py * py).sqrt();
                    if distance <= 1.0 {
                        let alpha = ((1.0 - distance) * 72.0).round().max(1.0) as u8;
                        raw.extend_from_slice(&[0, 0, 0, alpha]);
                    } else {
                        raw.extend_from_slice(&[0, 0, 0, 0]);
                    }
                }
            }
        }

        let vectorization = material_vectorization_from_rgba(&raw, width, height).unwrap();

        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_shadow_material_layers"
        );
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.node_count, 12);
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "shadow_material");
        assert_eq!(vectorization.scene_graph.nodes[1].kind, "rounded_rectangle");
        assert_eq!(
            vectorization.scene_graph.metadata["material_export"],
            "shadow_reconstruction"
        );
        assert!(vectorization.svg.contains("<radialGradient"));
        assert!(vectorization.svg.contains("<ellipse"));
        assert!(vectorization.svg.contains("<rect"));
    }

    #[test]
    fn editable_single_color_components_recover_rectangles() {
        let width = 8;
        let height = 4;
        let mut mask = vec![0; (width * height) as usize];
        for y in 1..3 {
            for x in 1..3 {
                mask[(y * width + x) as usize] = 255;
            }
            for x in 5..7 {
                mask[(y * width + x) as usize] = 255;
            }
        }

        let rects = detect_axis_aligned_rectangle_components(&mask, width, height).unwrap();
        assert_eq!(
            rects,
            vec![
                Rect {
                    x: 1,
                    y: 1,
                    width: 2,
                    height: 2,
                },
                Rect {
                    x: 5,
                    y: 1,
                    width: 2,
                    height: 2,
                },
            ]
        );

        let vectorization = rectangles_vectorization(width, height, [9, 105, 218, 255], &rects);
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.node_count, 8);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_rectangle_components"
        );
        assert!(
            vectorization
                .scene_graph
                .nodes
                .iter()
                .all(|node| node.kind == "rectangle")
        );
        assert!(
            vectorization
                .scene_graph
                .nodes
                .iter()
                .all(|node| node.parent_group.as_deref() == Some("group_000"))
        );
        assert_eq!(vectorization.scene_graph.groups.len(), 1);
        assert_eq!(
            vectorization.scene_graph.groups[0].children,
            vec!["node_000", "node_001"]
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["relationship"],
            "same_color_repetition"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["repeat_count"],
            2
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["instance_candidate"],
            true
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["prototype_node"],
            "node_000"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["instance_count"],
            2
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["uniform_size"],
            true
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["uniform_spacing"],
            true
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["spacing_dx"],
            4
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["spacing_dy"],
            0
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["spacing_kind"],
            "linear"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["export_strategy"],
            "svg_symbol_use_instances"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["symbol_element"],
            true
        );
        assert!(vectorization.svg.contains("<symbol id=\"symbol_rect_000\""));
        assert!(vectorization.svg.contains("<use href=\"#symbol_rect_000\""));
        assert!(!vectorization.svg.contains("<path"));
    }

    #[test]
    fn rectangle_grid_repetition_exports_symbol_instances() {
        let width = 192;
        let height = 128;
        let rects = vec![
            Rect {
                x: 16,
                y: 16,
                width: 24,
                height: 20,
            },
            Rect {
                x: 72,
                y: 16,
                width: 24,
                height: 20,
            },
            Rect {
                x: 128,
                y: 16,
                width: 24,
                height: 20,
            },
            Rect {
                x: 16,
                y: 72,
                width: 24,
                height: 20,
            },
            Rect {
                x: 72,
                y: 72,
                width: 24,
                height: 20,
            },
            Rect {
                x: 128,
                y: 72,
                width: 24,
                height: 20,
            },
        ];

        let vectorization = rectangles_vectorization(width, height, [9, 105, 218, 255], &rects);

        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["relationship"],
            "same_color_repetition"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["instance_candidate"],
            true
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["spacing_kind"],
            "grid"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["grid_columns"],
            3
        );
        assert_eq!(vectorization.scene_graph.groups[0].metadata["grid_rows"], 2);
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["spacing_dx"],
            56
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["spacing_dy"],
            56
        );
        assert!(vectorization.svg.contains("<symbol id=\"symbol_rect_000\""));
        assert!(vectorization.svg.contains("<use href=\"#symbol_rect_000\""));
    }

    #[test]
    fn editable_single_color_components_recover_circles() {
        let width = 128;
        let height = 64;
        let mut mask = vec![0; (width * height) as usize];
        for circle in [
            Ellipse {
                cx: 32.0,
                cy: 32.0,
                rx: 16.0,
                ry: 16.0,
            },
            Ellipse {
                cx: 96.0,
                cy: 32.0,
                rx: 16.0,
                ry: 16.0,
            },
        ] {
            for y in 0..height {
                for x in 0..width {
                    if point_inside_ellipse(x, y, circle, 0.0) {
                        mask[(y * width + x) as usize] = 255;
                    }
                }
            }
        }

        let circles = detect_axis_aligned_circle_components(&mask, width, height).unwrap();
        assert_eq!(circles.len(), 2);

        let vectorization =
            circle_components_vectorization(width, height, [9, 105, 218, 255], &circles);
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.node_count, 8);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_circle_components"
        );
        assert!(
            vectorization
                .scene_graph
                .nodes
                .iter()
                .all(|node| node.kind == "circle")
        );
        assert!(
            vectorization
                .scene_graph
                .nodes
                .iter()
                .all(|node| node.parent_group.as_deref() == Some("group_000"))
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["relationship"],
            "same_color_repetition"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["instance_candidate"],
            true
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["export_strategy"],
            "svg_symbol_use_instances"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["symbol_element"],
            true
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["spacing_kind"],
            "linear"
        );
        assert!(
            vectorization
                .svg
                .contains("<symbol id=\"symbol_circle_000\"")
        );
        assert!(
            vectorization
                .svg
                .contains("<use href=\"#symbol_circle_000\"")
        );
    }

    #[test]
    fn circle_grid_repetition_exports_symbol_instances() {
        let width = 176;
        let height = 128;
        let mut mask = vec![0; (width * height) as usize];
        for circle in [
            Ellipse {
                cx: 32.0,
                cy: 32.0,
                rx: 12.0,
                ry: 12.0,
            },
            Ellipse {
                cx: 88.0,
                cy: 32.0,
                rx: 12.0,
                ry: 12.0,
            },
            Ellipse {
                cx: 144.0,
                cy: 32.0,
                rx: 12.0,
                ry: 12.0,
            },
            Ellipse {
                cx: 32.0,
                cy: 88.0,
                rx: 12.0,
                ry: 12.0,
            },
            Ellipse {
                cx: 88.0,
                cy: 88.0,
                rx: 12.0,
                ry: 12.0,
            },
            Ellipse {
                cx: 144.0,
                cy: 88.0,
                rx: 12.0,
                ry: 12.0,
            },
        ] {
            for y in 0..height {
                for x in 0..width {
                    if point_inside_ellipse(x, y, circle, 0.0) {
                        mask[(y * width + x) as usize] = 255;
                    }
                }
            }
        }

        let circles = detect_axis_aligned_circle_components(&mask, width, height).unwrap();
        let vectorization =
            circle_components_vectorization(width, height, [9, 105, 218, 255], &circles);

        assert_eq!(circles.len(), 6);
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["instance_candidate"],
            true
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["spacing_kind"],
            "grid"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["grid_columns"],
            3
        );
        assert_eq!(vectorization.scene_graph.groups[0].metadata["grid_rows"], 2);
        assert!(
            vectorization
                .svg
                .contains("<symbol id=\"symbol_circle_000\"")
        );
        assert!(
            vectorization
                .svg
                .contains("<use href=\"#symbol_circle_000\"")
        );
    }

    #[test]
    fn editable_single_color_components_recover_ellipses() {
        let width = 160;
        let height = 72;
        let mut mask = vec![0; (width * height) as usize];
        for ellipse in [
            Ellipse {
                cx: 32.0,
                cy: 36.0,
                rx: 18.0,
                ry: 14.0,
            },
            Ellipse {
                cx: 80.0,
                cy: 36.0,
                rx: 18.0,
                ry: 14.0,
            },
            Ellipse {
                cx: 128.0,
                cy: 36.0,
                rx: 18.0,
                ry: 14.0,
            },
        ] {
            for y in 0..height {
                for x in 0..width {
                    if point_inside_ellipse(x, y, ellipse, 0.0) {
                        mask[(y * width + x) as usize] = 255;
                    }
                }
            }
        }

        let ellipses = detect_axis_aligned_ellipse_components(&mask, width, height).unwrap();
        assert_eq!(ellipses.len(), 3);

        let vectorization =
            ellipse_components_vectorization(width, height, [9, 105, 218, 255], &ellipses);
        assert_eq!(vectorization.path_count, 3);
        assert_eq!(vectorization.node_count, 12);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_ellipse_components"
        );
        assert!(
            vectorization
                .scene_graph
                .nodes
                .iter()
                .all(|node| node.kind == "ellipse")
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["relationship"],
            "same_color_repetition"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["instance_candidate"],
            true
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["export_strategy"],
            "svg_symbol_use_instances"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["symbol_element"],
            true
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["spacing_kind"],
            "linear"
        );
        assert!(
            vectorization
                .svg
                .contains("<symbol id=\"symbol_ellipse_000\"")
        );
        assert!(
            vectorization
                .svg
                .contains("<use href=\"#symbol_ellipse_000\"")
        );
    }

    #[test]
    fn ellipse_grid_repetition_exports_symbol_instances() {
        let width = 192;
        let height = 128;
        let mut mask = vec![0; (width * height) as usize];
        for ellipse in [
            Ellipse {
                cx: 40.0,
                cy: 36.0,
                rx: 18.0,
                ry: 12.0,
            },
            Ellipse {
                cx: 96.0,
                cy: 36.0,
                rx: 18.0,
                ry: 12.0,
            },
            Ellipse {
                cx: 152.0,
                cy: 36.0,
                rx: 18.0,
                ry: 12.0,
            },
            Ellipse {
                cx: 40.0,
                cy: 92.0,
                rx: 18.0,
                ry: 12.0,
            },
            Ellipse {
                cx: 96.0,
                cy: 92.0,
                rx: 18.0,
                ry: 12.0,
            },
            Ellipse {
                cx: 152.0,
                cy: 92.0,
                rx: 18.0,
                ry: 12.0,
            },
        ] {
            for y in 0..height {
                for x in 0..width {
                    if point_inside_ellipse(x, y, ellipse, 0.0) {
                        mask[(y * width + x) as usize] = 255;
                    }
                }
            }
        }

        let ellipses = detect_axis_aligned_ellipse_components(&mask, width, height).unwrap();
        let vectorization =
            ellipse_components_vectorization(width, height, [9, 105, 218, 255], &ellipses);

        assert_eq!(ellipses.len(), 6);
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["instance_candidate"],
            true
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["spacing_kind"],
            "grid"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["grid_columns"],
            3
        );
        assert_eq!(vectorization.scene_graph.groups[0].metadata["grid_rows"], 2);
        assert!(
            vectorization
                .svg
                .contains("<symbol id=\"symbol_ellipse_000\"")
        );
        assert!(
            vectorization
                .svg
                .contains("<use href=\"#symbol_ellipse_000\"")
        );
    }

    #[test]
    fn repetition_group_rejects_non_uniform_spacing_as_instance_candidate() {
        let rects = vec![
            Rect {
                x: 1,
                y: 1,
                width: 2,
                height: 2,
            },
            Rect {
                x: 4,
                y: 1,
                width: 2,
                height: 2,
            },
            Rect {
                x: 9,
                y: 1,
                width: 2,
                height: 2,
            },
        ];
        let mut group = scene_group_with_metadata(
            "group_000",
            vec![
                "node_000".to_owned(),
                "node_001".to_owned(),
                "node_002".to_owned(),
            ],
            [("relationship", serde_json::json!("same_color_repetition"))],
        );

        annotate_rectangle_repetition_group(&mut group, &rects);

        assert_eq!(group.metadata["uniform_size"], true);
        assert_eq!(group.metadata["uniform_spacing"], false);
        assert_eq!(group.metadata["instance_candidate"], false);
        assert_eq!(group.metadata["prototype_node"], "node_000");
    }

    #[test]
    fn same_color_overlap_records_visible_union_ambiguity() {
        let width = 64;
        let height = 64;
        let mut mask = vec![0; (width * height) as usize];
        for y in 24..40 {
            for x in 8..56 {
                mask[(y * width + x) as usize] = 255;
            }
        }
        for y in 8..56 {
            for x in 24..40 {
                mask[(y * width + x) as usize] = 255;
            }
        }

        let vectorization = same_color_overlap_ambiguity_fallback_from_mask(
            &mask,
            width,
            height,
            [9, 105, 218, 255],
        )
        .unwrap();

        assert_eq!(
            vectorization.scene_graph.scene_id,
            "same_color_overlap_ambiguity_fallback"
        );
        assert_eq!(
            vectorization.scene_graph.metadata["ambiguity_strategy"],
            "fallback_visible_union"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["ambiguity_kind"],
            "same_color_overlap"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["construction"],
            "visible_union_fallback"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["editability_fallback"],
            true
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["fallback_kind"],
            "filled_contour"
        );
        assert_eq!(
            vectorization.scene_graph.metadata["same_color_verified_split_candidate_count"],
            1
        );
        let candidates = vectorization.scene_graph.metadata["same_color_split_candidates"]
            .as_array()
            .unwrap();
        assert_eq!(candidates.len(), 1);
        assert_eq!(
            candidates[0]["candidate_kind"],
            "same_color_two_rectangle_split"
        );
        assert_eq!(candidates[0]["status"], "verified_report_only");
        assert_eq!(candidates[0]["selected_construction"], "visible_union");
        assert_eq!(
            candidates[0]["visible_alternative"],
            "visible_union_fallback"
        );
        assert_eq!(
            candidates[0]["blocked_export_reason"],
            "requires_blocking_render_topology_editability_gates"
        );
        assert_eq!(
            candidates[0]["decision_rationale"],
            "strong_evidence_candidate_export_deferred_until_blocking_gates"
        );
        assert_eq!(
            candidates[0]["required_export_gates"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
        assert_eq!(candidates[0]["primitives"].as_array().unwrap().len(), 2);
        assert_eq!(candidates[0]["primitives"][0]["kind"], "rectangle");
        assert!(
            candidates[0]["evidence"]
                .as_array()
                .unwrap()
                .iter()
                .any(|evidence| evidence == "axis_alignment")
        );
    }

    #[test]
    fn same_color_circle_overlap_records_visible_union_ambiguity() {
        let width = 128;
        let height = 128;
        let mut mask = vec![0; (width * height) as usize];
        for y in 0..height {
            for x in 0..width {
                let px = f64::from(x) + 0.5;
                let py = f64::from(y) + 0.5;
                let left = (px - 42.0).powi(2) + (py - 64.0).powi(2) <= 24.0_f64.powi(2);
                let right = (px - 86.0).powi(2) + (py - 64.0).powi(2) <= 24.0_f64.powi(2);
                if left || right {
                    mask[(y * width + x) as usize] = 255;
                }
            }
        }

        let vectorization = same_color_overlap_ambiguity_fallback_from_mask(
            &mask,
            width,
            height,
            [9, 105, 218, 255],
        )
        .unwrap();

        assert_eq!(
            vectorization.scene_graph.metadata["ambiguity_strategy"],
            "fallback_visible_union"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["construction"],
            "visible_union_fallback"
        );
        assert_eq!(
            vectorization.scene_graph.metadata["same_color_verified_split_candidate_count"],
            1
        );
        let candidates = vectorization.scene_graph.metadata["same_color_split_candidates"]
            .as_array()
            .unwrap();
        assert_eq!(
            candidates[0]["candidate_kind"],
            "same_color_two_ellipse_split"
        );
        assert_eq!(candidates[0]["primitive_fit"], "two_axis_aligned_circles");
        assert_eq!(candidates[0]["primitives"][0]["kind"], "circle");
    }

    #[test]
    fn same_color_ellipse_overlap_records_visible_union_ambiguity() {
        let width = 160;
        let height = 128;
        let mut mask = vec![0; (width * height) as usize];
        for y in 0..height {
            for x in 0..width {
                let px = f64::from(x) + 0.5;
                let py = f64::from(y) + 0.5;
                let left = (px - 56.0).powi(2) / 34.0_f64.powi(2)
                    + (py - 64.0).powi(2) / 24.0_f64.powi(2)
                    <= 1.0;
                let right = (px - 104.0).powi(2) / 34.0_f64.powi(2)
                    + (py - 64.0).powi(2) / 24.0_f64.powi(2)
                    <= 1.0;
                if left || right {
                    mask[(y * width + x) as usize] = 255;
                }
            }
        }

        let vectorization = same_color_overlap_ambiguity_fallback_from_mask(
            &mask,
            width,
            height,
            [9, 105, 218, 255],
        )
        .unwrap();

        assert_eq!(
            vectorization.scene_graph.metadata["ambiguity_strategy"],
            "fallback_visible_union"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["construction"],
            "visible_union_fallback"
        );
        assert_eq!(
            vectorization.scene_graph.metadata["same_color_verified_split_candidate_count"],
            1
        );
        let candidates = vectorization.scene_graph.metadata["same_color_split_candidates"]
            .as_array()
            .unwrap();
        assert_eq!(
            candidates[0]["candidate_kind"],
            "same_color_two_ellipse_split"
        );
        assert_eq!(candidates[0]["primitive_fit"], "two_axis_aligned_ellipses");
        assert_eq!(candidates[0]["primitives"][0]["kind"], "ellipse");
    }

    #[test]
    fn same_color_three_rectangle_overlap_reports_three_rect_candidate() {
        let width = 96;
        let height = 80;
        let mut mask = vec![0; (width * height) as usize];
        for y in 32..48 {
            for x in 12..84 {
                mask[(y * width + x) as usize] = 255;
            }
        }
        for y in 16..64 {
            for x in 24..36 {
                mask[(y * width + x) as usize] = 255;
            }
            for x in 60..72 {
                mask[(y * width + x) as usize] = 255;
            }
        }

        let vectorization = same_color_overlap_ambiguity_fallback_from_mask(
            &mask,
            width,
            height,
            [9, 105, 218, 255],
        )
        .unwrap();

        assert_eq!(
            vectorization.scene_graph.metadata["same_color_verified_split_candidate_count"],
            1
        );
        let candidates = vectorization.scene_graph.metadata["same_color_split_candidates"]
            .as_array()
            .unwrap();
        assert_eq!(candidates.len(), 1);
        assert_eq!(
            candidates[0]["candidate_kind"],
            "same_color_three_rectangle_split"
        );
        assert_eq!(
            candidates[0]["primitive_fit"],
            "three_axis_aligned_rectangles"
        );
        assert_eq!(candidates[0]["status"], "verified_report_only");
        assert_eq!(candidates[0]["primitives"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn same_color_orthogonal_polygon_overlap_reports_report_only_candidate() {
        let width = 512;
        let height = 512;
        let left = vec![
            Point { x: 112, y: 176 },
            Point { x: 240, y: 176 },
            Point { x: 240, y: 224 },
            Point { x: 192, y: 224 },
            Point { x: 192, y: 352 },
            Point { x: 112, y: 352 },
        ];
        let right = vec![
            Point { x: 208, y: 144 },
            Point { x: 384, y: 144 },
            Point { x: 384, y: 272 },
            Point { x: 320, y: 272 },
            Point { x: 320, y: 208 },
            Point { x: 208, y: 208 },
        ];
        let left_mask = rasterize_polygon_mask(width, height, &left);
        let right_mask = rasterize_polygon_mask(width, height, &right);
        let mask = left_mask
            .iter()
            .zip(right_mask.iter())
            .map(|(left, right)| u8::from(*left != 0 || *right != 0) * 255)
            .collect::<Vec<_>>();

        let vectorization = same_color_overlap_ambiguity_fallback_from_mask(
            &mask,
            width,
            height,
            [9, 105, 218, 255],
        )
        .unwrap();

        assert_eq!(
            vectorization.scene_graph.metadata["same_color_verified_split_candidate_count"],
            1
        );
        let candidates = vectorization.scene_graph.metadata["same_color_split_candidates"]
            .as_array()
            .unwrap();
        assert_eq!(
            candidates[0]["candidate_kind"],
            "same_color_two_orthogonal_polygon_split"
        );
        assert_eq!(
            candidates[0]["primitive_fit"],
            "two_axis_aligned_orthogonal_polygons"
        );
        assert_eq!(candidates[0]["status"], "verified_report_only");
        assert_eq!(candidates[0]["selected_construction"], "visible_union");
        assert_eq!(candidates[0]["primitives"].as_array().unwrap().len(), 2);
        assert_eq!(candidates[0]["primitives"][0]["kind"], "polygon");
        assert!(
            candidates[0]["overlap_area"].as_u64().unwrap() > 0,
            "polygon split candidate must carry positive overlap evidence"
        );
        assert!(
            candidates[0]["evidence"]
                .as_array()
                .unwrap()
                .iter()
                .any(|evidence| evidence == "bridge_overlap_separates_two_lobes")
        );
    }

    #[test]
    fn same_color_zigzag_polygon_overlap_reports_scaled_bridge_candidate() {
        let width = 256;
        let height = 256;
        let left = vec![
            Point { x: 52, y: 96 },
            Point { x: 124, y: 96 },
            Point { x: 124, y: 120 },
            Point { x: 100, y: 120 },
            Point { x: 100, y: 144 },
            Point { x: 148, y: 144 },
            Point { x: 148, y: 168 },
            Point { x: 52, y: 168 },
        ];
        let right = vec![
            Point { x: 108, y: 80 },
            Point { x: 204, y: 80 },
            Point { x: 204, y: 152 },
            Point { x: 180, y: 152 },
            Point { x: 180, y: 128 },
            Point { x: 132, y: 128 },
            Point { x: 132, y: 104 },
            Point { x: 108, y: 104 },
        ];
        let left_mask = rasterize_polygon_mask(width, height, &left);
        let right_mask = rasterize_polygon_mask(width, height, &right);
        let mask = left_mask
            .iter()
            .zip(right_mask.iter())
            .map(|(left, right)| u8::from(*left != 0 || *right != 0) * 255)
            .collect::<Vec<_>>();

        let vectorization = same_color_overlap_ambiguity_fallback_from_mask(
            &mask,
            width,
            height,
            [9, 105, 218, 255],
        )
        .unwrap();

        let candidates = vectorization.scene_graph.metadata["same_color_split_candidates"]
            .as_array()
            .unwrap();
        assert_eq!(
            candidates[0]["candidate_kind"],
            "same_color_two_orthogonal_polygon_split"
        );
        assert_eq!(candidates[0]["bridge_count"], 1);
        assert!(
            candidates[0]["evidence"]
                .as_array()
                .unwrap()
                .iter()
                .any(|evidence| evidence == "bridge_overlap_separates_two_lobes")
        );
    }

    #[test]
    fn lettering_like_rectangles_create_lettering_group() {
        let rects = vec![
            Rect {
                x: 88,
                y: 184,
                width: 32,
                height: 144,
            },
            Rect {
                x: 136,
                y: 232,
                width: 48,
                height: 96,
            },
            Rect {
                x: 204,
                y: 176,
                width: 28,
                height: 152,
            },
            Rect {
                x: 252,
                y: 208,
                width: 64,
                height: 120,
            },
            Rect {
                x: 336,
                y: 192,
                width: 40,
                height: 136,
            },
        ];

        assert!(is_lettering_like_rectangle_group(&rects));
        let vectorization = rectangles_vectorization(512, 512, [36, 41, 47, 255], &rects);
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["relationship"],
            "lettering_like_group"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["baseline_y"],
            328
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["ocr_text"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn segmented_logotype_rectangles_create_lettering_group() {
        let rects = vec![
            Rect {
                x: 56,
                y: 176,
                width: 18,
                height: 152,
            },
            Rect {
                x: 112,
                y: 176,
                width: 18,
                height: 152,
            },
            Rect {
                x: 82,
                y: 244,
                width: 22,
                height: 18,
            },
            Rect {
                x: 158,
                y: 176,
                width: 18,
                height: 152,
            },
            Rect {
                x: 210,
                y: 176,
                width: 18,
                height: 152,
            },
            Rect {
                x: 180,
                y: 176,
                width: 28,
                height: 18,
            },
            Rect {
                x: 180,
                y: 244,
                width: 28,
                height: 18,
            },
            Rect {
                x: 256,
                y: 176,
                width: 18,
                height: 152,
            },
            Rect {
                x: 286,
                y: 176,
                width: 70,
                height: 18,
            },
            Rect {
                x: 286,
                y: 244,
                width: 52,
                height: 18,
            },
            Rect {
                x: 286,
                y: 310,
                width: 70,
                height: 18,
            },
            Rect {
                x: 384,
                y: 176,
                width: 18,
                height: 152,
            },
            Rect {
                x: 414,
                y: 194,
                width: 18,
                height: 116,
            },
            Rect {
                x: 444,
                y: 176,
                width: 18,
                height: 152,
            },
        ];

        assert!(is_segmented_logotype_rectangle_group(&rects));
        assert!(is_lettering_like_rectangle_group(&rects));
        let vectorization = rectangles_vectorization(512, 512, [18, 52, 59, 255], &rects);
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["relationship"],
            "lettering_like_group"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["lettering_group_kind"],
            "segmented_logotype"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["ocr_text"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn curved_lettering_components_create_curved_logotype_group() {
        let width = 512;
        let height = 512;
        let rounded_left = RoundedRect {
            rect: Rect {
                x: 56,
                y: 176,
                width: 32,
                height: 152,
            },
            rx: 16.0,
            ry: 16.0,
        };
        let counter = RectCircleCutout {
            rect: Rect {
                x: 112,
                y: 176,
                width: 72,
                height: 152,
            },
            circle: Ellipse {
                cx: 148.0,
                cy: 252.0,
                rx: 28.0,
                ry: 28.0,
            },
        };
        let ellipse = Ellipse {
            cx: 238.0,
            cy: 252.0,
            rx: 28.0,
            ry: 76.0,
        };
        let rounded_mid = RoundedRect {
            rect: Rect {
                x: 294,
                y: 188,
                width: 48,
                height: 140,
            },
            rx: 24.0,
            ry: 24.0,
        };
        let rounded_right = RoundedRect {
            rect: Rect {
                x: 372,
                y: 176,
                width: 40,
                height: 152,
            },
            rx: 20.0,
            ry: 20.0,
        };
        let mut mask = vec![0; (width * height) as usize];
        for y in 0..height {
            for x in 0..width {
                let inside_counter = x >= counter.rect.x
                    && y >= counter.rect.y
                    && x < counter.rect.x + counter.rect.width
                    && y < counter.rect.y + counter.rect.height
                    && !point_inside_ellipse(x, y, counter.circle, 0.0);
                if point_inside_rounded_rect(x, y, rounded_left, 0.0)
                    || inside_counter
                    || point_inside_ellipse(x, y, ellipse, 0.0)
                    || point_inside_rounded_rect(x, y, rounded_mid, 0.0)
                    || point_inside_rounded_rect(x, y, rounded_right, 0.0)
                {
                    mask[(y * width + x) as usize] = 255;
                }
            }
        }

        let components = detect_lettering_component_primitives(&mask, width, height).unwrap();
        let vectorization = lettering_component_primitives_vectorization(
            width,
            height,
            [31, 41, 55, 255],
            &components,
        );

        assert_eq!(components.len(), 5);
        assert!(matches!(components[0], ComponentPrimitive::RoundedRect(_)));
        assert!(matches!(
            components[1],
            ComponentPrimitive::RectCircleCutout(_)
        ));
        assert!(matches!(components[2], ComponentPrimitive::Ellipse(_)));
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["relationship"],
            "lettering_like_group"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["lettering_group_kind"],
            "curved_logotype"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["curved_component_count"],
            4
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["ocr_text"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn mixed_lettering_components_create_mixed_logotype_group() {
        let width = 512;
        let height = 512;
        let tall_stem = Rect {
            x: 54,
            y: 160,
            width: 34,
            height: 168,
        };
        let counter = RectCircleCutout {
            rect: Rect {
                x: 110,
                y: 200,
                width: 72,
                height: 128,
            },
            circle: Ellipse {
                cx: 146.0,
                cy: 264.0,
                rx: 24.0,
                ry: 24.0,
            },
        };
        let triangle = vec![
            Point { x: 200, y: 328 },
            Point { x: 232, y: 200 },
            Point { x: 264, y: 328 },
        ];
        let rounded = RoundedRect {
            rect: Rect {
                x: 292,
                y: 190,
                width: 46,
                height: 138,
            },
            rx: 23.0,
            ry: 23.0,
        };
        let ellipse = Ellipse {
            cx: 378.0,
            cy: 264.0,
            rx: 26.0,
            ry: 64.0,
        };
        let short_stem = Rect {
            x: 432,
            y: 236,
            width: 28,
            height: 92,
        };
        let mut mask = vec![0; (width * height) as usize];
        for y in 0..height {
            for x in 0..width {
                let inside_tall_stem = x >= tall_stem.x
                    && y >= tall_stem.y
                    && x < tall_stem.x + tall_stem.width
                    && y < tall_stem.y + tall_stem.height;
                let inside_counter = x >= counter.rect.x
                    && y >= counter.rect.y
                    && x < counter.rect.x + counter.rect.width
                    && y < counter.rect.y + counter.rect.height
                    && !point_inside_ellipse(x, y, counter.circle, 0.0);
                let inside_triangle =
                    point_inside_polygon(f64::from(x) + 0.5, f64::from(y) + 0.5, &triangle);
                let inside_short_stem = x >= short_stem.x
                    && y >= short_stem.y
                    && x < short_stem.x + short_stem.width
                    && y < short_stem.y + short_stem.height;
                if inside_tall_stem
                    || inside_counter
                    || inside_triangle
                    || point_inside_rounded_rect(x, y, rounded, 0.0)
                    || point_inside_ellipse(x, y, ellipse, 0.0)
                    || inside_short_stem
                {
                    mask[(y * width + x) as usize] = 255;
                }
            }
        }

        let components = detect_lettering_component_primitives(&mask, width, height).unwrap();
        let vectorization = lettering_component_primitives_vectorization(
            width,
            height,
            [17, 24, 39, 255],
            &components,
        );

        assert_eq!(components.len(), 6);
        assert!(matches!(components[0], ComponentPrimitive::Rectangle(_)));
        assert!(matches!(
            components[1],
            ComponentPrimitive::RectCircleCutout(_)
        ));
        assert!(matches!(components[2], ComponentPrimitive::Polygon(_)));
        assert!(matches!(components[3], ComponentPrimitive::RoundedRect(_)));
        assert!(matches!(components[4], ComponentPrimitive::Ellipse(_)));
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["relationship"],
            "lettering_like_group"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["lettering_group_kind"],
            "mixed_component_logotype"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["polygon_component_count"],
            1
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["diagonal_component_count"],
            1
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["ocr_text"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn slot_counter_lettering_components_create_mixed_logotype_group() {
        let width = 512;
        let height = 512;
        let tall_stem = Rect {
            x: 36,
            y: 184,
            width: 28,
            height: 144,
        };
        let first_counter = RectSingleRectCutout {
            rect: Rect {
                x: 96,
                y: 188,
                width: 62,
                height: 140,
            },
            cutout: Rect {
                x: 103,
                y: 253,
                width: 48,
                height: 10,
            },
        };
        let triangle = vec![
            Point { x: 188, y: 328 },
            Point { x: 214, y: 206 },
            Point { x: 250, y: 206 },
            Point { x: 282, y: 328 },
        ];
        let second_counter = RectSingleRectCutout {
            rect: Rect {
                x: 318,
                y: 204,
                width: 58,
                height: 124,
            },
            cutout: Rect {
                x: 323,
                y: 262,
                width: 48,
                height: 10,
            },
        };
        let ellipse = Ellipse {
            cx: 422.0,
            cy: 260.0,
            rx: 20.0,
            ry: 68.0,
        };
        let short_stem = RoundedRect {
            rect: Rect {
                x: 474,
                y: 224,
                width: 28,
                height: 104,
            },
            rx: 14.0,
            ry: 14.0,
        };
        let mut mask = vec![0; (width * height) as usize];
        for y in 0..height {
            for x in 0..width {
                let px = f64::from(x) + 0.5;
                let py = f64::from(y) + 0.5;
                let inside_tall_stem = x >= tall_stem.x
                    && y >= tall_stem.y
                    && x < tall_stem.x + tall_stem.width
                    && y < tall_stem.y + tall_stem.height;
                let inside_first_counter = x >= first_counter.rect.x
                    && y >= first_counter.rect.y
                    && x < first_counter.rect.x + first_counter.rect.width
                    && y < first_counter.rect.y + first_counter.rect.height
                    && !(x >= first_counter.cutout.x
                        && y >= first_counter.cutout.y
                        && x < first_counter.cutout.x + first_counter.cutout.width
                        && y < first_counter.cutout.y + first_counter.cutout.height);
                let inside_triangle = point_inside_polygon(px, py, &triangle);
                let inside_second_counter = x >= second_counter.rect.x
                    && y >= second_counter.rect.y
                    && x < second_counter.rect.x + second_counter.rect.width
                    && y < second_counter.rect.y + second_counter.rect.height
                    && !(x >= second_counter.cutout.x
                        && y >= second_counter.cutout.y
                        && x < second_counter.cutout.x + second_counter.cutout.width
                        && y < second_counter.cutout.y + second_counter.cutout.height);
                let inside_ellipse = point_inside_ellipse(x, y, ellipse, 0.0);
                if inside_tall_stem
                    || inside_first_counter
                    || inside_triangle
                    || inside_second_counter
                    || inside_ellipse
                    || point_inside_rounded_rect(x, y, short_stem, 0.0)
                {
                    mask[(y * width + x) as usize] = 255;
                }
            }
        }

        let components = detect_lettering_component_primitives(&mask, width, height).unwrap();
        let vectorization = lettering_component_primitives_vectorization(
            width,
            height,
            [15, 23, 42, 255],
            &components,
        );

        assert_eq!(components.len(), 6);
        assert!(matches!(components[0], ComponentPrimitive::Rectangle(_)));
        assert!(matches!(
            components[1],
            ComponentPrimitive::RectSingleRectCutout(_)
        ));
        assert!(matches!(components[2], ComponentPrimitive::Polygon(_)));
        assert!(matches!(
            components[3],
            ComponentPrimitive::RectSingleRectCutout(_)
        ));
        assert!(matches!(components[4], ComponentPrimitive::Ellipse(_)));
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["relationship"],
            "lettering_like_group"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["lettering_group_kind"],
            "mixed_component_logotype"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["counter_count"],
            2
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["nonuniform_spacing"],
            true
        );
        let line_counter_count = vectorization
            .scene_graph
            .nodes
            .iter()
            .filter(|node| {
                node.kind == "compound_path" && node.metadata["negative_shape_hint"] == "line"
            })
            .count();
        assert_eq!(line_counter_count, 2);
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["ocr_text"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn slanted_lettering_polygons_create_mixed_logotype_group() {
        let width = 512;
        let height = 512;
        let stem = Rect {
            x: 52,
            y: 172,
            width: 30,
            height: 156,
        };
        let first_slant = vec![
            Point { x: 116, y: 328 },
            Point { x: 146, y: 178 },
            Point { x: 186, y: 178 },
            Point { x: 156, y: 328 },
        ];
        let middle_slant = vec![
            Point { x: 218, y: 208 },
            Point { x: 258, y: 184 },
            Point { x: 328, y: 328 },
            Point { x: 282, y: 328 },
        ];
        let counter = RectCircleCutout {
            rect: Rect {
                x: 352,
                y: 206,
                width: 70,
                height: 122,
            },
            circle: Ellipse {
                cx: 387.0,
                cy: 267.0,
                rx: 22.0,
                ry: 22.0,
            },
        };
        let short_stem = Rect {
            x: 452,
            y: 244,
            width: 28,
            height: 84,
        };
        let mut mask = vec![0; (width * height) as usize];
        for y in 0..height {
            for x in 0..width {
                let px = f64::from(x) + 0.5;
                let py = f64::from(y) + 0.5;
                let inside_stem = x >= stem.x
                    && y >= stem.y
                    && x < stem.x + stem.width
                    && y < stem.y + stem.height;
                let inside_first_slant = point_inside_polygon(px, py, &first_slant);
                let inside_middle_slant = point_inside_polygon(px, py, &middle_slant);
                let inside_counter = x >= counter.rect.x
                    && y >= counter.rect.y
                    && x < counter.rect.x + counter.rect.width
                    && y < counter.rect.y + counter.rect.height
                    && !point_inside_ellipse(x, y, counter.circle, 0.0);
                let inside_short_stem = x >= short_stem.x
                    && y >= short_stem.y
                    && x < short_stem.x + short_stem.width
                    && y < short_stem.y + short_stem.height;
                if inside_stem
                    || inside_first_slant
                    || inside_middle_slant
                    || inside_counter
                    || inside_short_stem
                {
                    mask[(y * width + x) as usize] = 255;
                }
            }
        }

        let components = detect_lettering_component_primitives(&mask, width, height).unwrap();
        let vectorization = lettering_component_primitives_vectorization(
            width,
            height,
            [30, 41, 59, 255],
            &components,
        );

        assert_eq!(components.len(), 5);
        assert!(matches!(components[0], ComponentPrimitive::Rectangle(_)));
        assert!(matches!(components[1], ComponentPrimitive::Polygon(_)));
        assert!(matches!(components[2], ComponentPrimitive::Polygon(_)));
        assert!(matches!(
            components[3],
            ComponentPrimitive::RectCircleCutout(_)
        ));
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["lettering_group_kind"],
            "mixed_component_logotype"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["polygon_component_count"],
            2
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["diagonal_component_count"],
            2
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["ocr_text"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn tapered_lettering_polygons_record_tapered_component_count() {
        let width = 512;
        let height = 512;
        let left_taper = vec![
            Point { x: 54, y: 328 },
            Point { x: 68, y: 178 },
            Point { x: 104, y: 178 },
            Point { x: 120, y: 328 },
        ];
        let counter = RectCircleCutout {
            rect: Rect {
                x: 148,
                y: 198,
                width: 70,
                height: 130,
            },
            circle: Ellipse {
                cx: 183.0,
                cy: 263.0,
                rx: 22.0,
                ry: 22.0,
            },
        };
        let broad_taper = vec![
            Point { x: 246, y: 328 },
            Point { x: 270, y: 210 },
            Point { x: 318, y: 210 },
            Point { x: 350, y: 328 },
        ];
        let rounded = RoundedRect {
            rect: Rect {
                x: 380,
                y: 186,
                width: 48,
                height: 142,
            },
            rx: 24.0,
            ry: 24.0,
        };
        let short_taper = vec![
            Point { x: 442, y: 328 },
            Point { x: 462, y: 238 },
            Point { x: 490, y: 238 },
            Point { x: 494, y: 328 },
        ];
        let mut mask = vec![0; (width * height) as usize];
        for y in 0..height {
            for x in 0..width {
                let px = f64::from(x) + 0.5;
                let py = f64::from(y) + 0.5;
                let inside_counter = x >= counter.rect.x
                    && y >= counter.rect.y
                    && x < counter.rect.x + counter.rect.width
                    && y < counter.rect.y + counter.rect.height
                    && !point_inside_ellipse(x, y, counter.circle, 0.0);
                if point_inside_polygon(px, py, &left_taper)
                    || inside_counter
                    || point_inside_polygon(px, py, &broad_taper)
                    || point_inside_rounded_rect(x, y, rounded, 0.0)
                    || point_inside_polygon(px, py, &short_taper)
                {
                    mask[(y * width + x) as usize] = 255;
                }
            }
        }

        let components = detect_lettering_component_primitives(&mask, width, height).unwrap();
        let vectorization = lettering_component_primitives_vectorization(
            width,
            height,
            [15, 76, 92, 255],
            &components,
        );

        assert_eq!(components.len(), 5);
        assert!(matches!(components[0], ComponentPrimitive::Polygon(_)));
        assert!(matches!(
            components[1],
            ComponentPrimitive::RectCircleCutout(_)
        ));
        assert!(matches!(components[2], ComponentPrimitive::Polygon(_)));
        assert!(matches!(components[3], ComponentPrimitive::RoundedRect(_)));
        assert!(matches!(components[4], ComponentPrimitive::Polygon(_)));
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["lettering_group_kind"],
            "mixed_component_logotype"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["polygon_component_count"],
            3
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["tapered_component_count"],
            3
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["ocr_text"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn uniform_rectangles_remain_repetition_group() {
        let rects = vec![
            Rect {
                x: 88,
                y: 160,
                width: 80,
                height: 192,
            },
            Rect {
                x: 216,
                y: 160,
                width: 80,
                height: 192,
            },
            Rect {
                x: 344,
                y: 160,
                width: 80,
                height: 192,
            },
        ];

        assert!(!is_lettering_like_rectangle_group(&rects));
        let vectorization = rectangles_vectorization(512, 512, [9, 105, 218, 255], &rects);
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["relationship"],
            "same_color_repetition"
        );
    }

    #[test]
    fn faithful_baseline_keeps_single_color_as_one_path() {
        let raw = vec![
            31, 111, 235, 255, 31, 111, 235, 255, 31, 111, 235, 255, 31, 111, 235, 255,
        ];
        let vectorization = color_segment_baseline_from_rgba(&raw, 2, 2, 0);
        assert_eq!(vectorization.path_count, 1);
        assert_eq!(vectorization.node_count, 4);
    }

    #[test]
    fn contour_baseline_records_editability_fallback_warning() {
        let mask = vec![255, 255, 255, 255];
        let vectorization = contour_baseline_from_mask(&mask, 2, 2, [31, 111, 235, 255]);
        assert_eq!(
            vectorization.scene_graph.metadata["editability_fallback"],
            true
        );
        assert_eq!(
            vectorization.scene_graph.metadata["fallback_kind"],
            "filled_contour"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["fallback_reason"],
            "unsupported_geometry"
        );
    }

    #[test]
    fn background_normalization_recovers_composited_edge_alpha() {
        let raw = vec![
            255, 255, 255, 255, // background
            143, 183, 245, 255, // 50% #1f6feb over white
            31, 111, 235, 255, // foreground
            31, 111, 235, 255, // foreground
        ];

        let normalized = normalize_vectorize_input(
            raw,
            VectorizeOptions {
                background: Some([255, 255, 255]),
                color_tolerance: 8,
                ..VectorizeOptions::default()
            },
        );

        assert_eq!(&normalized[0..4], &[255, 255, 255, 0]);
        assert_eq!(&normalized[4..7], &[31, 111, 235]);
        assert!((120..=136).contains(&normalized[7]));
        assert_eq!(&normalized[8..12], &[31, 111, 235, 255]);
        assert_eq!(
            dominant_opaque_color_seeds(&normalized),
            vec![[31, 111, 235, 255]]
        );
    }

    #[test]
    fn background_normalization_ignores_low_contrast_channels() {
        let raw = vec![
            15, 23, 42, 255, // background
            45, 44, 42, 255, // low-alpha #fbbf24 over dark background
            251, 191, 36, 255, // foreground
            251, 191, 36, 255, // foreground
        ];

        let normalized = normalize_vectorize_input(
            raw,
            VectorizeOptions {
                background: Some([15, 23, 42]),
                color_tolerance: 8,
                ..VectorizeOptions::default()
            },
        );

        assert_eq!(&normalized[0..4], &[15, 23, 42, 0]);
        assert_eq!(&normalized[4..7], &[251, 191, 36]);
        assert!((24..=40).contains(&normalized[7]));
        assert_eq!(
            dominant_opaque_color_seeds(&normalized),
            vec![[251, 191, 36, 255]]
        );
    }

    #[test]
    fn ignores_empty_mask() {
        let mask = vec![0, 0, 0, 0];
        let paths = trace_mask_to_svg_paths(&mask, 2, 2);
        assert!(paths.is_empty());
    }

    #[test]
    fn optional_contour_simplification_reduces_stair_step_nodes() {
        let width = 24;
        let height = 24;
        let mut mask = vec![0; (width * height) as usize];
        for y in 4..20 {
            for x in 4..=(4 + y / 2) {
                mask[(y * width + x) as usize] = 255;
            }
        }

        let faithful_nodes = trace_mask_to_svg_paths(&mask, width, height)
            .iter()
            .map(|path| path.node_count)
            .sum::<u32>();
        let simplified_nodes =
            trace_mask_to_svg_paths_with_simplification(&mask, width, height, Some(0.5))
                .iter()
                .map(|path| path.node_count)
                .sum::<u32>();

        assert!(faithful_nodes > 0);
        assert!(simplified_nodes > 0);
        assert!(simplified_nodes < faithful_nodes);
    }

    #[test]
    fn logo_path_segment_group_labels_ungrouped_path_nodes() {
        let width = 16;
        let height = 8;
        let mut left_mask = vec![0; (width * height) as usize];
        let mut right_mask = vec![0; (width * height) as usize];
        for y in 2..6 {
            for x in 1..5 {
                left_mask[(y * width + x) as usize] = 255;
            }
            for x in 10..14 {
                right_mask[(y * width + x) as usize] = 255;
            }
        }

        let mut nodes = vec![
            scene_node("node_000", "path"),
            scene_node("node_001", "path"),
        ];
        annotate_path_segment_mask_metadata(&mut nodes[0], &left_mask, width, height);
        annotate_path_segment_mask_metadata(&mut nodes[1], &right_mask, width, height);
        let mut groups = vec![];

        annotate_logo_path_segment_groups(&mut nodes, &mut groups, width, height);

        assert_eq!(groups.len(), 1);
        assert_eq!(
            groups[0].metadata["relationship"],
            serde_json::json!("logo_path_segments")
        );
        assert_eq!(groups[0].metadata["path_segment_count"], 2);
        assert_eq!(groups[0].metadata["ocr_text"], serde_json::Value::Null);
        assert_eq!(nodes[0].parent_group.as_deref(), Some("group_000"));
        assert_eq!(nodes[1].parent_group.as_deref(), Some("group_000"));
        assert_eq!(
            nodes[0].metadata["segment_bounds"],
            serde_json::json!({"x": 1, "y": 2, "width": 4, "height": 4})
        );
    }

    #[test]
    fn logo_layout_segments_create_icon_and_wordmark_candidate_groups() {
        let mut nodes = vec![
            scene_node("node_000", "path"),
            scene_node("node_001", "path"),
            scene_node("node_002", "path"),
            scene_node("node_003", "path"),
            scene_node("node_004", "path"),
        ];
        for (node, bounds) in nodes.iter_mut().zip([
            Rect {
                x: 10,
                y: 20,
                width: 28,
                height: 48,
            },
            Rect {
                x: 50,
                y: 32,
                width: 18,
                height: 24,
            },
            Rect {
                x: 78,
                y: 31,
                width: 17,
                height: 25,
            },
            Rect {
                x: 104,
                y: 33,
                width: 20,
                height: 23,
            },
            Rect {
                x: 134,
                y: 31,
                width: 18,
                height: 25,
            },
        ]) {
            annotate_path_segment_bounds_metadata(node, bounds);
        }

        let mut groups = vec![];
        annotate_logo_semantic_candidate_groups(&nodes, &mut groups);

        assert_eq!(groups.len(), 2);
        assert_eq!(
            groups[0].metadata["relationship"],
            serde_json::json!("icon_group")
        );
        assert_eq!(
            groups[0].metadata["logo_semantic_kind"],
            serde_json::json!("icon_candidate")
        );
        assert_eq!(groups[0].metadata["candidate_group"], true);
        assert_eq!(groups[0].metadata["ocr_text"], serde_json::Value::Null);
        assert_eq!(
            groups[1].metadata["relationship"],
            serde_json::json!("lettering_like_group")
        );
        assert_eq!(
            groups[1].metadata["lettering_group_kind"],
            serde_json::json!("generated_logo_wordmark_candidate")
        );
        assert_eq!(groups[1].metadata["glyph_component_count"], 4);
        assert_eq!(groups[1].metadata["ocr_text"], serde_json::Value::Null);
    }

    #[test]
    fn logo_layout_uses_foreground_gap_for_vertical_candidates() {
        let mut nodes = vec![
            scene_node("node_000", "path"),
            scene_node("node_001", "path"),
            scene_node("node_002", "path"),
            scene_node("node_003", "path"),
            scene_node("node_004", "path"),
        ];
        for (node, bounds) in nodes.iter_mut().zip([
            Rect {
                x: 70,
                y: 80,
                width: 170,
                height: 150,
            },
            Rect {
                x: 115,
                y: 242,
                width: 52,
                height: 45,
            },
            Rect {
                x: 180,
                y: 242,
                width: 58,
                height: 45,
            },
            Rect {
                x: 250,
                y: 242,
                width: 55,
                height: 45,
            },
            Rect {
                x: 320,
                y: 242,
                width: 60,
                height: 45,
            },
        ]) {
            annotate_path_segment_bounds_metadata(node, bounds);
        }

        let mut groups = vec![];
        annotate_logo_semantic_candidate_groups(&nodes, &mut groups);

        assert_eq!(groups.len(), 2);
        assert_eq!(
            groups[0].metadata["relationship"],
            serde_json::json!("icon_group")
        );
        assert_eq!(
            groups[0].metadata["layout_axis"],
            serde_json::json!("vertical")
        );
        assert_eq!(
            groups[1].metadata["relationship"],
            serde_json::json!("lettering_like_group")
        );
        assert_eq!(groups[1].metadata["glyph_component_count"], 4);
    }

    #[test]
    fn logo_layout_accepts_tight_vertical_gap_for_wide_wordmark_candidates() {
        let mut nodes = vec![
            scene_node("node_000", "path"),
            scene_node("node_001", "path"),
            scene_node("node_002", "path"),
            scene_node("node_003", "path"),
            scene_node("node_004", "path"),
            scene_node("node_005", "path"),
        ];
        for (node, bounds) in nodes.iter_mut().zip([
            Rect {
                x: 120,
                y: 90,
                width: 240,
                height: 210,
            },
            Rect {
                x: 70,
                y: 308,
                width: 62,
                height: 55,
            },
            Rect {
                x: 145,
                y: 308,
                width: 65,
                height: 55,
            },
            Rect {
                x: 225,
                y: 308,
                width: 60,
                height: 55,
            },
            Rect {
                x: 300,
                y: 308,
                width: 66,
                height: 55,
            },
            Rect {
                x: 380,
                y: 308,
                width: 64,
                height: 55,
            },
        ]) {
            annotate_path_segment_bounds_metadata(node, bounds);
        }

        let mut groups = vec![];
        annotate_logo_semantic_candidate_groups(&nodes, &mut groups);

        assert_eq!(groups.len(), 2);
        assert_eq!(
            groups[0].metadata["relationship"],
            serde_json::json!("icon_group")
        );
        assert_eq!(
            groups[1].metadata["relationship"],
            serde_json::json!("lettering_like_group")
        );
        assert_eq!(groups[1].metadata["glyph_component_count"], 5);
    }

    #[test]
    fn traces_hole_as_outer_and_inner_contours() {
        let raw = vec![
            31, 111, 235, 255, 31, 111, 235, 255, 31, 111, 235, 255, 31, 111, 235, 255, 0, 0, 0, 0,
            31, 111, 235, 255, 31, 111, 235, 255, 31, 111, 235, 255, 31, 111, 235, 255,
        ];
        let mask: Vec<u8> = raw
            .chunks_exact(4)
            .map(|pixel| if pixel[3] == 0 { 0 } else { 255 })
            .collect();
        let paths = trace_mask_to_svg_paths(&mask, 3, 3);
        assert_eq!(paths.len(), 2);
    }

    #[test]
    fn traces_hole_as_two_point_loops() {
        let mask = vec![255, 255, 255, 255, 0, 255, 255, 255, 255];
        let loops = trace_mask_to_point_loops(&mask, 3, 3);
        assert_eq!(loops.len(), 2);
    }

    #[test]
    fn formats_opaque_color_as_hex() {
        assert_eq!(rgba_to_css([31, 111, 235, 255]), "#1f6feb");
    }

    #[test]
    fn detects_solid_axis_aligned_rectangle() {
        let mask = vec![0, 0, 0, 0, 255, 255, 0, 255, 255];
        assert_eq!(
            detect_solid_axis_aligned_rectangle(&mask, 3, 3),
            Some(Rect {
                x: 1,
                y: 1,
                width: 2,
                height: 2,
            })
        );
    }

    #[test]
    fn rejects_non_rectangular_mask_as_rectangle() {
        let mask = vec![0, 0, 0, 0, 255, 0, 0, 255, 255];
        assert_eq!(detect_solid_axis_aligned_rectangle(&mask, 3, 3), None);
    }

    #[test]
    fn detects_simple_axis_aligned_ellipse() {
        let width = 41;
        let height = 29;
        let ellipse = Ellipse {
            cx: 20.5,
            cy: 14.5,
            rx: 20.5,
            ry: 14.5,
        };
        let mask: Vec<u8> = (0..height)
            .flat_map(|y| {
                (0..width).map(move |x| {
                    if point_inside_ellipse(x, y, ellipse, 0.0) {
                        255
                    } else {
                        0
                    }
                })
            })
            .collect();
        assert!(detect_solid_axis_aligned_ellipse(&mask, width, height).is_some());
    }

    #[test]
    fn detects_small_axis_aligned_ellipse_with_raster_tolerance() {
        let width = 48;
        let height = 48;
        let ellipse = Ellipse {
            cx: 24.0,
            cy: 24.0,
            rx: 24.0,
            ry: 24.0,
        };
        let mask: Vec<u8> = (0..height)
            .flat_map(|y| {
                (0..width).map(move |x| {
                    if point_inside_ellipse(x, y, ellipse, -0.04) {
                        255
                    } else {
                        0
                    }
                })
            })
            .collect();

        assert!(detect_solid_axis_aligned_ellipse(&mask, width, height).is_some());
    }

    #[test]
    fn formats_integer_like_number_without_decimal() {
        assert_eq!(format_number(144.0), "144");
    }

    #[test]
    fn rounded_rect_contains_center_and_rejects_corner() {
        let rounded_rect = RoundedRect {
            rect: Rect {
                x: 0,
                y: 0,
                width: 20,
                height: 10,
            },
            rx: 5.0,
            ry: 5.0,
        };
        assert!(point_inside_rounded_rect(10, 5, rounded_rect, 0.0));
        assert!(!point_inside_rounded_rect(0, 0, rounded_rect, 0.0));
    }

    #[test]
    fn recovers_long_capsule_as_axis_aligned_stroke() {
        let rounded_rect = RoundedRect {
            rect: Rect {
                x: 92,
                y: 236,
                width: 328,
                height: 40,
            },
            rx: 20.0,
            ry: 20.0,
        };
        assert_eq!(
            axis_aligned_stroke_from_rounded_rect(rounded_rect),
            Some(LineStroke {
                x1: 112.0,
                y1: 256.0,
                x2: 400.0,
                y2: 256.0,
                width: 40.0,
                linecap: StrokeLineCap::Round,
            })
        );

        let vectorization = line_stroke_vectorization(
            512,
            512,
            [9, 105, 218, 255],
            LineStroke {
                x1: 112.0,
                y1: 256.0,
                x2: 400.0,
                y2: 256.0,
                width: 40.0,
                linecap: StrokeLineCap::Round,
            },
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["point_count"],
            2
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["stroke_width"],
            40.0
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["linecap"],
            "round"
        );
    }

    #[test]
    fn recovers_long_rectangle_as_butt_cap_stroke() {
        let rect = Rect {
            x: 112,
            y: 236,
            width: 288,
            height: 40,
        };
        assert_eq!(
            axis_aligned_butt_cap_stroke_from_rect(rect),
            Some(LineStroke {
                x1: 112.0,
                y1: 256.0,
                x2: 400.0,
                y2: 256.0,
                width: 40.0,
                linecap: StrokeLineCap::Butt,
            })
        );
        assert_eq!(
            axis_aligned_butt_cap_stroke_from_rect(Rect {
                x: 112,
                y: 168,
                width: 288,
                height: 176,
            }),
            None
        );

        let vectorization = line_stroke_vectorization(
            512,
            512,
            [9, 105, 218, 255],
            LineStroke {
                x1: 112.0,
                y1: 256.0,
                x2: 400.0,
                y2: 256.0,
                width: 40.0,
                linecap: StrokeLineCap::Butt,
            },
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["linecap"],
            "butt"
        );
        assert!(vectorization.svg.contains(r#"stroke-linecap="butt""#));
    }

    #[test]
    fn detects_diagonal_round_cap_stroke() {
        let width = 512;
        let height = 512;
        let source = LineStroke {
            x1: 144.0,
            y1: 368.0,
            x2: 368.0,
            y2: 144.0,
            width: 40.0,
            linecap: StrokeLineCap::Round,
        };
        let mask: Vec<u8> = (0..height)
            .flat_map(|y| {
                (0..width).map(move |x| {
                    if point_segment_distance_f64(
                        f64::from(x) + 0.5,
                        f64::from(y) + 0.5,
                        (source.x1, source.y1),
                        (source.x2, source.y2),
                    ) <= source.width / 2.0
                    {
                        255
                    } else {
                        0
                    }
                })
            })
            .collect();

        let detected = detect_diagonal_round_cap_stroke(&mask, width, height).unwrap();
        assert_eq!(detected.linecap, StrokeLineCap::Round);
        assert!((detected.width - 40.0).abs() < 3.0);

        let vectorization = line_stroke_vectorization(width, height, [9, 105, 218, 255], detected);
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["point_count"],
            2
        );
        assert!(vectorization.svg.contains(r#"stroke-linecap="round""#));
    }

    #[test]
    fn detects_diagonal_butt_cap_stroke() {
        let width = 512;
        let height = 512;
        let source = LineStroke {
            x1: 144.0,
            y1: 368.0,
            x2: 368.0,
            y2: 144.0,
            width: 40.0,
            linecap: StrokeLineCap::Butt,
        };
        let mask: Vec<u8> = (0..height)
            .flat_map(|y| {
                (0..width).map(move |x| {
                    if point_inside_line_stroke(f64::from(x) + 0.5, f64::from(y) + 0.5, source, 0.0)
                    {
                        255
                    } else {
                        0
                    }
                })
            })
            .collect();

        let detected = detect_diagonal_butt_cap_stroke(&mask, width, height).unwrap();
        assert_eq!(detected.linecap, StrokeLineCap::Butt);
        assert!((detected.width - 40.0).abs() < 3.0);

        let vectorization = line_stroke_vectorization(width, height, [9, 105, 218, 255], detected);
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["point_count"],
            2
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["linecap"],
            "butt"
        );
        assert!(vectorization.svg.contains(r#"stroke-linecap="butt""#));
    }

    #[test]
    fn detects_semicircle_arc_round_cap_stroke() {
        let width = 512;
        let height = 512;
        let source = ArcStroke {
            cx: 256.0,
            cy: 320.0,
            radius: 112.0,
            width: 36.0,
            linecap: StrokeLineCap::Round,
            direction: ArcStrokeDirection::Upper,
        };
        let mask = arc_stroke_mask(width, height, source);

        let detected = detect_semicircle_arc_round_cap_stroke(&mask, width, height).unwrap();
        assert_eq!(detected.linecap, StrokeLineCap::Round);
        assert_eq!(detected.direction, ArcStrokeDirection::Upper);
        assert!((detected.width - 36.0).abs() < 3.0);
        assert!((detected.radius - 112.0).abs() < 3.0);

        let vectorization = arc_stroke_vectorization(width, height, [9, 105, 218, 255], detected);
        assert_eq!(vectorization.scene_graph.scene_id, "editable_arc_stroke");
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["centerline_kind"],
            "arc"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["point_count"],
            ARC_STROKE_CENTERLINE_SAMPLES
        );
        assert!(vectorization.svg.contains(r#" A "#));
        assert!(vectorization.svg.contains(r#"stroke-linecap="round""#));
    }

    #[test]
    fn detects_vertical_semicircle_arc_round_cap_stroke() {
        let width = 512;
        let height = 512;
        let source = ArcStroke {
            cx: 256.0,
            cy: 256.0,
            radius: 112.0,
            width: 36.0,
            linecap: StrokeLineCap::Round,
            direction: ArcStrokeDirection::Right,
        };
        let mask = arc_stroke_mask(width, height, source);

        let detected = detect_semicircle_arc_round_cap_stroke(&mask, width, height).unwrap();
        assert_eq!(detected.linecap, StrokeLineCap::Round);
        assert_eq!(detected.direction, ArcStrokeDirection::Right);
        assert!((detected.width - 36.0).abs() < 3.0);
        assert!((detected.radius - 112.0).abs() < 3.0);

        let vectorization = arc_stroke_vectorization(width, height, [26, 127, 55, 255], detected);
        assert_eq!(vectorization.scene_graph.scene_id, "editable_arc_stroke");
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["centerline_kind"],
            "arc"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["arc_direction"],
            "right"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["symmetry_kind"],
            "horizontal_reflection"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["symmetry_axis_y"],
            256.0
        );
        assert!(vectorization.svg.contains(r#" A "#));
        assert!(vectorization.svg.contains(r#"stroke-linecap="round""#));
    }

    #[test]
    fn detects_quarter_arc_round_cap_strokes() {
        let width = 512;
        let height = 512;
        for direction in [
            ArcStrokeDirection::UpperRight,
            ArcStrokeDirection::UpperLeft,
            ArcStrokeDirection::LowerRight,
            ArcStrokeDirection::LowerLeft,
        ] {
            let source = ArcStroke {
                cx: 256.0,
                cy: 256.0,
                radius: 112.0,
                width: 36.0,
                linecap: StrokeLineCap::Round,
                direction,
            };
            let mask = arc_stroke_mask(width, height, source);

            let detected = detect_arc_round_cap_stroke(&mask, width, height).unwrap();
            assert_eq!(detected.linecap, StrokeLineCap::Round);
            assert_eq!(detected.direction, direction);
            assert!((detected.width - 36.0).abs() < 3.0);
            assert!((detected.radius - 112.0).abs() < 3.0);

            let vectorization =
                arc_stroke_vectorization(width, height, [9, 105, 218, 255], detected);
            assert_eq!(vectorization.scene_graph.scene_id, "editable_arc_stroke");
            assert_eq!(
                vectorization.scene_graph.nodes[0].metadata["centerline_kind"],
                "arc"
            );
            assert_eq!(
                vectorization.scene_graph.nodes[0].metadata["arc_direction"],
                direction.as_str()
            );
            assert!(vectorization.svg.contains(r#" A "#));
            assert!(vectorization.svg.contains(r#"stroke-linecap="round""#));
        }
    }

    #[test]
    fn detects_symmetric_v_polyline_stroke() {
        let width = 512;
        let height = 512;
        let stroke = PolylineStroke {
            points: vec![(128.0, 352.0), (256.0, 128.0), (384.0, 352.0)],
            width: 36.0,
            linecap: StrokeLineCap::Round,
            linejoin: StrokeLineJoin::Round,
        };
        let mask = polyline_stroke_mask(width, height, &stroke);

        let detected = detect_round_join_polyline_stroke(&mask, width, height).unwrap();
        assert_eq!(detected.points.len(), 3);
        assert!(
            (detected.width - 36.0).abs() < 3.0,
            "detected width: {}",
            detected.width
        );
        assert_eq!(
            point_list_reflection_symmetry(&detected.points).map(|symmetry| symmetry.kind),
            Some("vertical_reflection")
        );

        let vectorization =
            polyline_stroke_vectorization(width, height, [45, 164, 78, 255], &detected);
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["symmetry_candidate"],
            true
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["symmetry_kind"],
            "vertical_reflection"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["symmetry_axis_x"],
            256.0
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["symmetry_point_pairs"],
            1
        );
    }

    #[test]
    fn detects_round_join_polyline_strokes() {
        let width = 512;
        let height = 512;
        let l_stroke = PolylineStroke {
            points: vec![(144.0, 144.0), (144.0, 344.0), (368.0, 344.0)],
            width: 36.0,
            linecap: StrokeLineCap::Round,
            linejoin: StrokeLineJoin::Round,
        };
        let step_stroke = PolylineStroke {
            points: vec![
                (128.0, 160.0),
                (256.0, 160.0),
                (256.0, 352.0),
                (384.0, 352.0),
            ],
            width: 36.0,
            linecap: StrokeLineCap::Round,
            linejoin: StrokeLineJoin::Round,
        };
        let mirrored_step_stroke = PolylineStroke {
            points: vec![
                (384.0, 160.0),
                (256.0, 160.0),
                (256.0, 352.0),
                (128.0, 352.0),
            ],
            width: 36.0,
            linecap: StrokeLineCap::Round,
            linejoin: StrokeLineJoin::Round,
        };
        let u_stroke = PolylineStroke {
            points: vec![
                (144.0, 160.0),
                (144.0, 352.0),
                (368.0, 352.0),
                (368.0, 160.0),
            ],
            width: 36.0,
            linecap: StrokeLineCap::Round,
            linejoin: StrokeLineJoin::Round,
        };
        let c_stroke = PolylineStroke {
            points: vec![
                (368.0, 160.0),
                (144.0, 160.0),
                (144.0, 352.0),
                (368.0, 352.0),
            ],
            width: 36.0,
            linecap: StrokeLineCap::Round,
            linejoin: StrokeLineJoin::Round,
        };
        let mirrored_c_stroke = PolylineStroke {
            points: vec![
                (144.0, 160.0),
                (368.0, 160.0),
                (368.0, 352.0),
                (144.0, 352.0),
            ],
            width: 36.0,
            linecap: StrokeLineCap::Round,
            linejoin: StrokeLineJoin::Round,
        };
        let inverted_u_stroke = PolylineStroke {
            points: vec![
                (144.0, 352.0),
                (144.0, 160.0),
                (368.0, 160.0),
                (368.0, 352.0),
            ],
            width: 36.0,
            linecap: StrokeLineCap::Round,
            linejoin: StrokeLineJoin::Round,
        };
        let checkmark_stroke = PolylineStroke {
            points: vec![(128.0, 288.0), (224.0, 368.0), (384.0, 144.0)],
            width: 36.0,
            linecap: StrokeLineCap::Round,
            linejoin: StrokeLineJoin::Round,
        };

        for (name, stroke) in [
            ("l", &l_stroke),
            ("step", &step_stroke),
            ("mirrored-step", &mirrored_step_stroke),
            ("u", &u_stroke),
            ("c", &c_stroke),
            ("mirrored-c", &mirrored_c_stroke),
            ("inverted-u", &inverted_u_stroke),
            ("checkmark", &checkmark_stroke),
        ] {
            let mask = polyline_stroke_mask(width, height, stroke);
            let detected = detect_round_join_polyline_stroke(&mask, width, height)
                .unwrap_or_else(|| panic!("{name} stroke was not detected"));
            assert_eq!(detected.points.len(), stroke.points.len());
            assert!((detected.width - stroke.width).abs() < 3.0);
            assert!(
                point_sequence_distance(&detected.points, &stroke.points) <= 2.0,
                "{name} detected points: {:?}",
                detected.points
            );
        }
    }

    #[test]
    fn detects_horizontal_reflection_for_c_polyline_stroke() {
        let width = 512;
        let height = 512;
        let stroke = PolylineStroke {
            points: vec![
                (368.0, 160.0),
                (144.0, 160.0),
                (144.0, 352.0),
                (368.0, 352.0),
            ],
            width: 36.0,
            linecap: StrokeLineCap::Round,
            linejoin: StrokeLineJoin::Round,
        };
        let mask = polyline_stroke_mask(width, height, &stroke);

        let detected = detect_round_join_polyline_stroke(&mask, width, height).unwrap();
        let vectorization =
            polyline_stroke_vectorization(width, height, [45, 164, 78, 255], &detected);

        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["symmetry_kind"],
            "horizontal_reflection"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["symmetry_axis_y"],
            256.0
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["symmetry_point_pairs"],
            2
        );
    }

    #[test]
    fn detects_miter_join_polyline_strokes() {
        let width = 512;
        let height = 512;
        let l_stroke = PolylineStroke {
            points: vec![(144.0, 144.0), (144.0, 344.0), (368.0, 344.0)],
            width: 36.0,
            linecap: StrokeLineCap::Butt,
            linejoin: StrokeLineJoin::Miter,
        };
        let step_stroke = PolylineStroke {
            points: vec![
                (128.0, 160.0),
                (256.0, 160.0),
                (256.0, 352.0),
                (384.0, 352.0),
            ],
            width: 36.0,
            linecap: StrokeLineCap::Butt,
            linejoin: StrokeLineJoin::Miter,
        };
        let mirrored_step_stroke = PolylineStroke {
            points: vec![
                (384.0, 160.0),
                (256.0, 160.0),
                (256.0, 352.0),
                (128.0, 352.0),
            ],
            width: 36.0,
            linecap: StrokeLineCap::Butt,
            linejoin: StrokeLineJoin::Miter,
        };
        let u_stroke = PolylineStroke {
            points: vec![
                (144.0, 160.0),
                (144.0, 352.0),
                (368.0, 352.0),
                (368.0, 160.0),
            ],
            width: 36.0,
            linecap: StrokeLineCap::Butt,
            linejoin: StrokeLineJoin::Miter,
        };
        let c_stroke = PolylineStroke {
            points: vec![
                (368.0, 160.0),
                (144.0, 160.0),
                (144.0, 352.0),
                (368.0, 352.0),
            ],
            width: 36.0,
            linecap: StrokeLineCap::Butt,
            linejoin: StrokeLineJoin::Miter,
        };
        let mirrored_c_stroke = PolylineStroke {
            points: vec![
                (144.0, 160.0),
                (368.0, 160.0),
                (368.0, 352.0),
                (144.0, 352.0),
            ],
            width: 36.0,
            linecap: StrokeLineCap::Butt,
            linejoin: StrokeLineJoin::Miter,
        };
        let inverted_u_stroke = PolylineStroke {
            points: vec![
                (144.0, 352.0),
                (144.0, 160.0),
                (368.0, 160.0),
                (368.0, 352.0),
            ],
            width: 36.0,
            linecap: StrokeLineCap::Butt,
            linejoin: StrokeLineJoin::Miter,
        };

        for (name, stroke) in [
            ("l", &l_stroke),
            ("step", &step_stroke),
            ("mirrored-step", &mirrored_step_stroke),
            ("u", &u_stroke),
            ("c", &c_stroke),
            ("mirrored-c", &mirrored_c_stroke),
            ("inverted-u", &inverted_u_stroke),
        ] {
            let mask = polyline_stroke_mask(width, height, stroke);
            let detected = detect_miter_join_polyline_stroke(&mask, width, height)
                .unwrap_or_else(|| panic!("{name} miter stroke was not detected"));
            assert_eq!(detected.linecap, StrokeLineCap::Butt);
            assert_eq!(detected.linejoin, StrokeLineJoin::Miter);
            assert_eq!(detected.points.len(), stroke.points.len());
            assert!(
                (detected.width - stroke.width).abs() < 0.3,
                "{name} detected width: {}",
                detected.width
            );
            assert!(
                point_sequence_distance(&detected.points, &stroke.points) <= 0.2,
                "{name} detected points: {:?}",
                detected.points
            );

            let vectorization =
                polyline_stroke_vectorization(width, height, [31, 136, 61, 255], &detected);
            assert_eq!(
                vectorization.scene_graph.nodes[0].metadata["linecap"],
                "butt"
            );
            assert_eq!(
                vectorization.scene_graph.nodes[0].metadata["linejoin"],
                "miter"
            );
            assert!(vectorization.svg.contains(r#"stroke-linecap="butt""#));
            assert!(vectorization.svg.contains(r#"stroke-linejoin="miter""#));
        }
    }

    #[test]
    fn polyline_mismatch_limit_preserves_better_candidate_score() {
        let width = 512;
        let height = 512;
        let stroke = PolylineStroke {
            points: vec![(144.0, 144.0), (144.0, 344.0), (368.0, 344.0)],
            width: 36.0,
            linecap: StrokeLineCap::Round,
            linejoin: StrokeLineJoin::Round,
        };
        let mask = polyline_stroke_mask(width, height, &stroke);
        let (rect, _) = visible_bounding_rect(&mask, width, height).unwrap();

        let exact = polyline_stroke_mismatch_ratio(&mask, width, height, rect, &stroke);
        let bounded = polyline_stroke_mismatch_ratio_with_limit(
            &mask,
            width,
            height,
            rect,
            &stroke,
            Some(0.5),
        );

        assert!((bounded - exact).abs() <= f64::EPSILON);
    }

    #[test]
    fn polyline_mismatch_limit_stops_when_candidate_cannot_improve() {
        let width = 512;
        let height = 512;
        let stroke = PolylineStroke {
            points: vec![(144.0, 144.0), (144.0, 344.0), (368.0, 344.0)],
            width: 36.0,
            linecap: StrokeLineCap::Round,
            linejoin: StrokeLineJoin::Round,
        };
        let wrong_stroke = PolylineStroke {
            points: vec![(368.0, 144.0), (368.0, 344.0), (144.0, 344.0)],
            width: 36.0,
            linecap: StrokeLineCap::Round,
            linejoin: StrokeLineJoin::Round,
        };
        let mask = polyline_stroke_mask(width, height, &stroke);
        let (rect, _) = visible_bounding_rect(&mask, width, height).unwrap();

        let exact = polyline_stroke_mismatch_ratio(&mask, width, height, rect, &wrong_stroke);
        let bounded = polyline_stroke_mismatch_ratio_with_limit(
            &mask,
            width,
            height,
            rect,
            &wrong_stroke,
            Some(0.01),
        );

        assert!(exact > bounded);
        assert_eq!(bounded, 0.01);
    }

    fn polyline_stroke_mask(width: u32, height: u32, stroke: &PolylineStroke) -> Vec<u8> {
        (0..height)
            .flat_map(|y| {
                let stroke = stroke.clone();
                (0..width).map(move |x| {
                    if point_inside_polyline_stroke(
                        f64::from(x) + 0.5,
                        f64::from(y) + 0.5,
                        &stroke,
                        0.0,
                    ) {
                        255
                    } else {
                        0
                    }
                })
            })
            .collect()
    }

    fn arc_stroke_mask(width: u32, height: u32, stroke: ArcStroke) -> Vec<u8> {
        (0..height)
            .flat_map(|y| {
                (0..width).map(move |x| {
                    if point_inside_arc_stroke(f64::from(x) + 0.5, f64::from(y) + 0.5, stroke, 0.0)
                    {
                        255
                    } else {
                        0
                    }
                })
            })
            .collect()
    }

    fn point_sequence_distance(detected: &[(f64, f64)], expected: &[(f64, f64)]) -> f64 {
        if detected.len() != expected.len() {
            return f64::INFINITY;
        }
        detected
            .iter()
            .zip(expected.iter())
            .map(|(detected, expected)| {
                let dx = detected.0 - expected.0;
                let dy = detected.1 - expected.1;
                (dx.mul_add(dx, dy * dy)).sqrt()
            })
            .max_by(|left, right| left.total_cmp(right))
            .unwrap_or(0.0)
    }

    #[test]
    fn detects_concentric_circle_ring() {
        let width = 80;
        let height = 80;
        let ring = CircleRing {
            cx: 40.0,
            cy: 40.0,
            outer_r: 30.0,
            inner_r: 14.0,
        };
        let mask: Vec<u8> = (0..height)
            .flat_map(|y| {
                (0..width).map(move |x| {
                    let px = f64::from(x) + 0.5 - ring.cx;
                    let py = f64::from(y) + 0.5 - ring.cy;
                    let distance = (px * px + py * py).sqrt();
                    if distance <= ring.outer_r && distance >= ring.inner_r {
                        255
                    } else {
                        0
                    }
                })
            })
            .collect();
        assert!(detect_concentric_circle_ring(&mask, width, height).is_some());
        let vectorization = circle_ring_vectorization(width, height, [31, 111, 235, 255], ring);
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["cutout_count"],
            serde_json::json!(1)
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["construction"],
            serde_json::json!("compound_path_evenodd")
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["rejected_alternative"],
            BACKGROUND_OVERLAY_CUTOUT_ALTERNATIVE
        );
    }

    #[test]
    fn detects_rectangle_with_circle_cutout_as_compound_path() {
        let width = 96;
        let height = 96;
        let rect = Rect {
            x: 16,
            y: 18,
            width: 64,
            height: 60,
        };
        let circle = Ellipse {
            cx: 48.0,
            cy: 48.0,
            rx: 14.0,
            ry: 14.0,
        };
        let mask: Vec<u8> = (0..height)
            .flat_map(|y| {
                (0..width).map(move |x| {
                    let inside_rect = x >= rect.x
                        && y >= rect.y
                        && x < rect.x + rect.width
                        && y < rect.y + rect.height;
                    let inside_circle = point_inside_ellipse(x, y, circle, 0.0);
                    if inside_rect && !inside_circle {
                        255
                    } else {
                        0
                    }
                })
            })
            .collect();

        let detected = detect_rect_with_circle_cutout(&mask, width, height).unwrap();
        assert_eq!(detected.rect, rect);
        assert!((detected.circle.rx - 14.0).abs() <= 1.0);

        let vectorization =
            rect_circle_cutout_vectorization(width, height, [29, 78, 216, 255], detected);
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "compound_path");
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["negative_shape_hint"],
            "circle"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["cutout_count"],
            serde_json::json!(1)
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["rejected_alternative"],
            BACKGROUND_OVERLAY_CUTOUT_ALTERNATIVE
        );
        assert!(vectorization.svg.contains("fill-rule=\"evenodd\""));
    }

    #[test]
    fn detects_rectangle_with_ellipse_cutout_as_compound_path() {
        let width = 128;
        let height = 112;
        let rect = Rect {
            x: 16,
            y: 20,
            width: 96,
            height: 72,
        };
        let ellipse = Ellipse {
            cx: 76.0,
            cy: 56.0,
            rx: 28.0,
            ry: 18.0,
        };
        let mask: Vec<u8> = (0..height)
            .flat_map(|y| {
                (0..width).map(move |x| {
                    let inside_rect = x >= rect.x
                        && y >= rect.y
                        && x < rect.x + rect.width
                        && y < rect.y + rect.height;
                    let inside_ellipse = point_inside_ellipse(x, y, ellipse, 0.0);
                    if inside_rect && !inside_ellipse {
                        255
                    } else {
                        0
                    }
                })
            })
            .collect();

        let detected = detect_rect_with_circle_cutout(&mask, width, height).unwrap();
        assert_eq!(detected.rect, rect);
        assert!((detected.circle.rx - ellipse.rx).abs() <= 1.0);
        assert!((detected.circle.ry - ellipse.ry).abs() <= 1.0);

        let vectorization =
            rect_circle_cutout_vectorization(width, height, [29, 78, 216, 255], detected);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_rect_ellipse_cutout"
        );
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "compound_path");
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["negative_shape_hint"],
            "ellipse"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["cutout_count"],
            serde_json::json!(1)
        );
        assert!(
            vectorization.scene_graph.nodes[0]
                .metadata
                .contains_key("cutout_rx")
        );
        assert!(
            vectorization.scene_graph.nodes[0]
                .metadata
                .contains_key("cutout_ry")
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["rejected_alternative"],
            BACKGROUND_OVERLAY_CUTOUT_ALTERNATIVE
        );
        assert!(vectorization.svg.contains("fill-rule=\"evenodd\""));
    }

    #[test]
    fn detects_rectangle_with_rectangle_cutout_as_compound_path() {
        let width = 128;
        let height = 112;
        let rect = Rect {
            x: 16,
            y: 20,
            width: 96,
            height: 72,
        };
        let hole = Rect {
            x: 50,
            y: 42,
            width: 34,
            height: 28,
        };
        let mask: Vec<u8> = (0..height)
            .flat_map(|y| {
                (0..width).map(move |x| {
                    let inside_rect = x >= rect.x
                        && y >= rect.y
                        && x < rect.x + rect.width
                        && y < rect.y + rect.height;
                    let inside_hole = x >= hole.x
                        && y >= hole.y
                        && x < hole.x + hole.width
                        && y < hole.y + hole.height;
                    if inside_rect && !inside_hole { 255 } else { 0 }
                })
            })
            .collect();

        let detected = detect_rect_with_rect_cutout(&mask, width, height).unwrap();
        assert_eq!(detected.rect, rect);
        assert_eq!(detected.cutouts, vec![hole]);

        let vectorization =
            rect_rect_cutout_vectorization(width, height, [29, 78, 216, 255], detected);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_rect_rect_cutout"
        );
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "compound_path");
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["negative_shape_hint"],
            "rectangle"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["cutout_count"],
            serde_json::json!(1)
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["cutout_width"],
            serde_json::json!(hole.width)
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["rejected_alternative"],
            BACKGROUND_OVERLAY_CUTOUT_ALTERNATIVE
        );
        assert!(vectorization.svg.contains("fill-rule=\"evenodd\""));
    }

    #[test]
    fn detects_thin_rectangle_cutout_as_negative_line_hint() {
        let width = 96;
        let height = 64;
        let rect = Rect {
            x: 12,
            y: 12,
            width: 72,
            height: 40,
        };
        let hole = Rect {
            x: 24,
            y: 28,
            width: 48,
            height: 8,
        };
        let mut mask = vec![0; (width * height) as usize];
        for y in rect.y..(rect.y + rect.height) {
            for x in rect.x..(rect.x + rect.width) {
                let inside_hole = x >= hole.x
                    && y >= hole.y
                    && x < hole.x + hole.width
                    && y < hole.y + hole.height;
                if !inside_hole {
                    mask[(y * width + x) as usize] = 255;
                }
            }
        }

        let detected = detect_rect_with_rect_cutout(&mask, width, height).unwrap();
        assert_eq!(detected.cutouts, vec![hole]);
        let vectorization =
            rect_rect_cutout_vectorization(width, height, [29, 78, 216, 255], detected);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_rect_line_cutout"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["negative_shape_hint"],
            "line"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["cutouts"][0]["kind"],
            "line"
        );
    }

    #[test]
    fn detects_rectangle_with_rounded_rectangle_cutout_as_compound_path() {
        let width = 160;
        let height = 144;
        let rect = Rect {
            x: 20,
            y: 18,
            width: 120,
            height: 104,
        };
        let hole = RoundedRect {
            rect: Rect {
                x: 48,
                y: 76,
                width: 64,
                height: 36,
            },
            rx: 12.0,
            ry: 12.0,
        };
        let mask: Vec<u8> = (0..height)
            .flat_map(|y| {
                (0..width).map(move |x| {
                    let inside_rect = x >= rect.x
                        && y >= rect.y
                        && x < rect.x + rect.width
                        && y < rect.y + rect.height;
                    let inside_hole = point_inside_rounded_rect(x, y, hole, 0.0);
                    if inside_rect && !inside_hole { 255 } else { 0 }
                })
            })
            .collect();
        let raw = mask
            .iter()
            .flat_map(|alpha| [29, 78, 216, *alpha])
            .collect::<Vec<_>>();

        let detected = detect_rect_with_rounded_rect_cutout(&mask, &raw, width, height).unwrap();
        assert_eq!(detected.rect, rect);
        assert_eq!(detected.cutout.rect, hole.rect);
        assert!((detected.cutout.rx - hole.rx).abs() <= 1.5);

        let vectorization =
            rect_rounded_rect_cutout_vectorization(width, height, [29, 78, 216, 255], detected);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_rect_rounded_rect_cutout"
        );
        assert_eq!(vectorization.node_count, 12);
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["negative_shape_hint"],
            "rounded_rectangle"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["cutout_count"],
            serde_json::json!(1)
        );
        assert!(vectorization.svg.contains("fill-rule=\"evenodd\""));
        assert!(vectorization.svg.contains(" A "));
    }

    #[test]
    fn detects_rectangle_with_cross_cutout_as_compound_path() {
        let width = 96;
        let height = 96;
        let rect = Rect {
            x: 16,
            y: 12,
            width: 64,
            height: 72,
        };
        let cross_bounds = Rect {
            x: 28,
            y: 24,
            width: 40,
            height: 40,
        };
        let vertical = Rect {
            x: 40,
            y: 24,
            width: 16,
            height: 40,
        };
        let horizontal = Rect {
            x: 28,
            y: 36,
            width: 40,
            height: 16,
        };
        let mut mask = vec![0; (width * height) as usize];
        for y in rect.y..(rect.y + rect.height) {
            for x in rect.x..(rect.x + rect.width) {
                let in_vertical = x >= vertical.x
                    && y >= vertical.y
                    && x < vertical.x + vertical.width
                    && y < vertical.y + vertical.height;
                let in_horizontal = x >= horizontal.x
                    && y >= horizontal.y
                    && x < horizontal.x + horizontal.width
                    && y < horizontal.y + horizontal.height;
                if !in_vertical && !in_horizontal {
                    mask[(y * width + x) as usize] = 255;
                }
            }
        }

        let detected = detect_rect_with_cross_cutout(&mask, width, height).unwrap();
        let vectorization =
            rect_cross_cutout_vectorization(width, height, [29, 78, 216, 255], &detected);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_rect_cross_cutout"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["negative_shape_hint"],
            "cross"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["cutout_count"],
            serde_json::json!(1)
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["cutout_x"],
            serde_json::json!(cross_bounds.x)
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["cutout_width"],
            serde_json::json!(cross_bounds.width)
        );
        assert_eq!(vectorization.node_count, 16);
        assert!(vectorization.svg.contains("fill-rule=\"evenodd\""));
    }

    #[test]
    fn detects_rectangle_with_multiple_rectangle_cutouts_as_compound_path() {
        let width = 144;
        let height = 128;
        let rect = Rect {
            x: 18,
            y: 16,
            width: 108,
            height: 92,
        };
        let top_hole = Rect {
            x: 46,
            y: 34,
            width: 52,
            height: 22,
        };
        let bottom_hole = Rect {
            x: 46,
            y: 70,
            width: 52,
            height: 20,
        };
        let mask: Vec<u8> = (0..height)
            .flat_map(|y| {
                (0..width).map(move |x| {
                    let inside_rect = x >= rect.x
                        && y >= rect.y
                        && x < rect.x + rect.width
                        && y < rect.y + rect.height;
                    let inside_top_hole = x >= top_hole.x
                        && y >= top_hole.y
                        && x < top_hole.x + top_hole.width
                        && y < top_hole.y + top_hole.height;
                    let inside_bottom_hole = x >= bottom_hole.x
                        && y >= bottom_hole.y
                        && x < bottom_hole.x + bottom_hole.width
                        && y < bottom_hole.y + bottom_hole.height;
                    if inside_rect && !inside_top_hole && !inside_bottom_hole {
                        255
                    } else {
                        0
                    }
                })
            })
            .collect();

        let detected = detect_rect_with_rect_cutout(&mask, width, height).unwrap();
        assert_eq!(detected.rect, rect);
        assert_eq!(detected.cutouts, vec![top_hole, bottom_hole]);

        let vectorization =
            rect_rect_cutout_vectorization(width, height, [29, 78, 216, 255], detected);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_rect_multi_rect_cutout"
        );
        assert_eq!(vectorization.node_count, 12);
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["cutout_count"],
            serde_json::json!(2)
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["cutouts"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert!(vectorization.svg.contains("M 46 34 H 98 V 56 H 46 Z"));
        assert!(vectorization.svg.contains("M 46 70 H 98 V 90 H 46 Z"));
    }

    #[test]
    fn detects_rectangle_with_mixed_cutouts_as_compound_path() {
        let width = 160;
        let height = 144;
        let rect = Rect {
            x: 20,
            y: 18,
            width: 120,
            height: 104,
        };
        let ellipse = Ellipse {
            cx: 80.0,
            cy: 52.0,
            rx: 34.0,
            ry: 18.0,
        };
        let hole = Rect {
            x: 52,
            y: 82,
            width: 56,
            height: 22,
        };
        let mask: Vec<u8> = (0..height)
            .flat_map(|y| {
                (0..width).map(move |x| {
                    let inside_rect = x >= rect.x
                        && y >= rect.y
                        && x < rect.x + rect.width
                        && y < rect.y + rect.height;
                    let inside_ellipse = point_inside_ellipse(x, y, ellipse, 0.0);
                    let inside_hole = x >= hole.x
                        && y >= hole.y
                        && x < hole.x + hole.width
                        && y < hole.y + hole.height;
                    if inside_rect && !inside_ellipse && !inside_hole {
                        255
                    } else {
                        0
                    }
                })
            })
            .collect();

        let detected = detect_rect_with_mixed_cutouts(&mask, width, height).unwrap();
        assert_eq!(detected.rect, rect);
        assert!(matches!(detected.cutouts[0], CutoutShape::Ellipse(_)));
        assert_eq!(detected.cutouts[1], CutoutShape::Rectangle(hole));

        let vectorization =
            rect_mixed_cutout_vectorization(width, height, [29, 78, 216, 255], detected);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_rect_mixed_cutout"
        );
        assert_eq!(vectorization.node_count, 12);
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["negative_shape_hint"],
            "mixed"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["cutout_count"],
            serde_json::json!(2)
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["cutouts"][0]["kind"],
            "ellipse"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["cutouts"][1]["kind"],
            "rectangle"
        );
        assert!(vectorization.svg.contains("fill-rule=\"evenodd\""));
    }

    #[test]
    fn detects_rectangle_behind_foreground_circle_as_layers() {
        let width = 96;
        let height = 96;
        let rect = Rect {
            x: 16,
            y: 18,
            width: 64,
            height: 60,
        };
        let circle = Ellipse {
            cx: 48.0,
            cy: 48.0,
            rx: 14.0,
            ry: 14.0,
        };
        let base_fill = [29, 78, 216, 255];
        let foreground_fill = [249, 115, 22, 255];
        let raw =
            rectangle_ellipse_overlay_rgba(width, height, rect, circle, base_fill, foreground_fill);

        let overlay = detect_rectangle_behind_ellipse_overlay(&raw, width, height, 0).unwrap();
        assert_eq!(overlay.base_rect, rect);
        assert_eq!(overlay.base_fill, base_fill);
        assert_eq!(overlay.foreground_fill, foreground_fill);
        assert!(overlay.confidence > 0.9);

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_rectangle_with_foreground_circle_layer"
        );
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.node_count, 8);
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "rectangle");
        assert_eq!(vectorization.scene_graph.nodes[1].kind, "circle");
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["amodal"],
            serde_json::json!(true)
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["z_order"],
            serde_json::json!(0)
        );
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["z_order"],
            serde_json::json!(1)
        );
        assert!(vectorization.svg.contains("<rect"));
        assert!(vectorization.svg.contains("<circle"));
        assert!(!vectorization.svg.contains("fill-rule=\"evenodd\""));
    }

    #[test]
    fn detects_rectangle_behind_foreground_ellipse_as_layers() {
        let width = 128;
        let height = 112;
        let rect = Rect {
            x: 16,
            y: 20,
            width: 96,
            height: 72,
        };
        let ellipse = Ellipse {
            cx: 76.0,
            cy: 56.0,
            rx: 28.0,
            ry: 18.0,
        };
        let base_fill = [29, 78, 216, 255];
        let foreground_fill = [249, 115, 22, 255];
        let raw = rectangle_ellipse_overlay_rgba(
            width,
            height,
            rect,
            ellipse,
            base_fill,
            foreground_fill,
        );

        let overlay = detect_rectangle_behind_ellipse_overlay(&raw, width, height, 0).unwrap();
        assert_eq!(overlay.base_rect, rect);
        assert_eq!(overlay.base_fill, base_fill);
        assert_eq!(overlay.foreground_fill, foreground_fill);
        assert!((overlay.foreground_ellipse.rx - ellipse.rx).abs() <= 1.0);
        assert!((overlay.foreground_ellipse.ry - ellipse.ry).abs() <= 1.0);
        assert!(overlay.confidence > 0.9);

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_rectangle_with_foreground_ellipse_layer"
        );
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.node_count, 8);
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "rectangle");
        assert_eq!(vectorization.scene_graph.nodes[1].kind, "ellipse");
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["construction"],
            "foreground_ellipse"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["z_order"],
            serde_json::json!(0)
        );
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["z_order"],
            serde_json::json!(1)
        );
        assert!(vectorization.svg.contains("<rect"));
        assert!(vectorization.svg.contains("<ellipse"));
        assert!(!vectorization.svg.contains("fill-rule=\"evenodd\""));
    }

    #[test]
    fn detects_ellipse_behind_foreground_circle_as_layers() {
        let width = 128;
        let height = 112;
        let base_ellipse = Ellipse {
            cx: 64.0,
            cy: 56.0,
            rx: 48.0,
            ry: 34.0,
        };
        let foreground_circle = Ellipse {
            cx: 72.0,
            cy: 54.0,
            rx: 14.0,
            ry: 14.0,
        };
        let base_fill = [29, 78, 216, 255];
        let foreground_fill = [249, 115, 22, 255];
        let raw = ellipse_ellipse_overlay_rgba(
            width,
            height,
            base_ellipse,
            foreground_circle,
            base_fill,
            foreground_fill,
        );

        let overlay = detect_ellipse_behind_ellipse_overlay(&raw, width, height, 0).unwrap();
        assert_eq!(overlay.base_fill, base_fill);
        assert_eq!(overlay.foreground_fill, foreground_fill);
        assert!((overlay.base_ellipse.rx - base_ellipse.rx).abs() <= 1.0);
        assert!((overlay.base_ellipse.ry - base_ellipse.ry).abs() <= 1.0);
        assert!((overlay.foreground_ellipse.rx - foreground_circle.rx).abs() <= 1.0);
        assert!(overlay.confidence > 0.9);

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_ellipse_with_foreground_circle_layer"
        );
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.node_count, 8);
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "ellipse");
        assert_eq!(vectorization.scene_graph.nodes[1].kind, "circle");
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["construction"],
            "amodal_full_ellipse"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["construction"],
            "foreground_circle"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["z_order"],
            serde_json::json!(0)
        );
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["z_order"],
            serde_json::json!(1)
        );
        assert!(vectorization.svg.contains("<ellipse"));
        assert!(vectorization.svg.contains("<circle"));
        assert!(!vectorization.svg.contains("fill-rule=\"evenodd\""));
    }

    #[test]
    fn detects_ellipse_behind_foreground_ellipse_as_layers() {
        let width = 128;
        let height = 112;
        let base_ellipse = Ellipse {
            cx: 64.0,
            cy: 56.0,
            rx: 48.0,
            ry: 34.0,
        };
        let foreground_ellipse = Ellipse {
            cx: 76.0,
            cy: 54.0,
            rx: 22.0,
            ry: 14.0,
        };
        let base_fill = [29, 78, 216, 255];
        let foreground_fill = [249, 115, 22, 255];
        let raw = ellipse_ellipse_overlay_rgba(
            width,
            height,
            base_ellipse,
            foreground_ellipse,
            base_fill,
            foreground_fill,
        );

        let overlay = detect_ellipse_behind_ellipse_overlay(&raw, width, height, 0).unwrap();
        assert_eq!(overlay.base_fill, base_fill);
        assert_eq!(overlay.foreground_fill, foreground_fill);
        assert!((overlay.base_ellipse.rx - base_ellipse.rx).abs() <= 1.0);
        assert!((overlay.base_ellipse.ry - base_ellipse.ry).abs() <= 1.0);
        assert!((overlay.foreground_ellipse.rx - foreground_ellipse.rx).abs() <= 1.0);
        assert!((overlay.foreground_ellipse.ry - foreground_ellipse.ry).abs() <= 1.0);
        assert!(overlay.confidence > 0.9);

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_ellipse_with_foreground_ellipse_layer"
        );
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.node_count, 8);
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "ellipse");
        assert_eq!(vectorization.scene_graph.nodes[1].kind, "ellipse");
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["construction"],
            "amodal_full_ellipse"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["construction"],
            "foreground_ellipse"
        );
        assert!(vectorization.svg.contains("<ellipse"));
        assert!(!vectorization.svg.contains("fill-rule=\"evenodd\""));
    }

    #[test]
    fn detects_ellipse_behind_foreground_rectangle_as_layers() {
        let width = 128;
        let height = 112;
        let base_ellipse = Ellipse {
            cx: 64.0,
            cy: 56.0,
            rx: 48.0,
            ry: 34.0,
        };
        let foreground_rect = Rect {
            x: 68,
            y: 40,
            width: 24,
            height: 28,
        };
        let base_fill = [29, 78, 216, 255];
        let foreground_fill = [249, 115, 22, 255];
        let raw = ellipse_rectangle_overlay_rgba(
            width,
            height,
            base_ellipse,
            foreground_rect,
            base_fill,
            foreground_fill,
        );

        let overlay = detect_ellipse_behind_rectangle_overlay(&raw, width, height, 0).unwrap();
        assert_eq!(overlay.base_fill, base_fill);
        assert_eq!(overlay.foreground_fill, foreground_fill);
        assert_eq!(overlay.foreground_rect, foreground_rect);
        assert!((overlay.base_ellipse.rx - base_ellipse.rx).abs() <= 1.0);
        assert!((overlay.base_ellipse.ry - base_ellipse.ry).abs() <= 1.0);
        assert!(overlay.confidence > 0.9);

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_ellipse_with_foreground_rectangle_layer"
        );
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.node_count, 8);
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "ellipse");
        assert_eq!(vectorization.scene_graph.nodes[1].kind, "rectangle");
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["construction"],
            "amodal_full_ellipse"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["construction"],
            "foreground_rectangle"
        );
        assert!(vectorization.svg.contains("<ellipse"));
        assert!(vectorization.svg.contains("<rect"));
        assert!(!vectorization.svg.contains("fill-rule=\"evenodd\""));
    }

    #[test]
    fn detects_ellipse_behind_foreground_polygon_as_layers() {
        let width = 128;
        let height = 112;
        let base_ellipse = Ellipse {
            cx: 64.0,
            cy: 56.0,
            rx: 48.0,
            ry: 34.0,
        };
        let foreground_polygon = vec![
            Point { x: 64, y: 24 },
            Point { x: 80, y: 88 },
            Point { x: 48, y: 88 },
        ];
        let base_fill = [29, 78, 216, 255];
        let foreground_fill = [249, 115, 22, 255];
        let raw = ellipse_polygon_overlay_rgba(
            width,
            height,
            base_ellipse,
            &foreground_polygon,
            base_fill,
            foreground_fill,
        );

        let overlay = detect_ellipse_behind_polygon_overlay(&raw, width, height, 0).unwrap();
        assert_eq!(overlay.base_fill, base_fill);
        assert_eq!(overlay.foreground_fill, foreground_fill);
        assert_eq!(overlay.foreground_polygon.len(), 3);
        assert!((overlay.base_ellipse.rx - base_ellipse.rx).abs() <= 1.0);
        assert!((overlay.base_ellipse.ry - base_ellipse.ry).abs() <= 1.0);
        assert!(overlay.confidence > 0.9);

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_ellipse_with_foreground_polygon_layer"
        );
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.node_count, 7);
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "ellipse");
        assert_eq!(vectorization.scene_graph.nodes[1].kind, "polygon");
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["construction"],
            "amodal_full_ellipse"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["construction"],
            "foreground_polygon"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["z_order"],
            serde_json::json!(0)
        );
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["z_order"],
            serde_json::json!(1)
        );
        assert!(vectorization.svg.contains("<ellipse"));
        assert!(vectorization.svg.contains("<polygon"));
        assert!(!vectorization.svg.contains("fill-rule=\"evenodd\""));
    }

    #[test]
    fn detects_circle_behind_foreground_ellipse_as_layers() {
        let width = 128;
        let height = 128;
        let base_circle = Ellipse {
            cx: 64.0,
            cy: 64.0,
            rx: 48.0,
            ry: 48.0,
        };
        let foreground_ellipse = Ellipse {
            cx: 78.0,
            cy: 60.0,
            rx: 22.0,
            ry: 14.0,
        };
        let base_fill = [29, 78, 216, 255];
        let foreground_fill = [249, 115, 22, 255];
        let raw = ellipse_ellipse_overlay_rgba(
            width,
            height,
            base_circle,
            foreground_ellipse,
            base_fill,
            foreground_fill,
        );

        let overlay = detect_ellipse_behind_ellipse_overlay(&raw, width, height, 0).unwrap();
        assert!((overlay.base_ellipse.rx - base_circle.rx).abs() <= 1.0);
        assert!((overlay.base_ellipse.ry - base_circle.ry).abs() <= 1.0);

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_circle_with_foreground_ellipse_layer"
        );
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "circle");
        assert_eq!(vectorization.scene_graph.nodes[1].kind, "ellipse");
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["construction"],
            "amodal_full_circle"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["construction"],
            "foreground_ellipse"
        );
    }

    #[test]
    fn detects_circle_behind_foreground_rectangle_as_layers() {
        let width = 128;
        let height = 128;
        let base_circle = Ellipse {
            cx: 64.0,
            cy: 64.0,
            rx: 48.0,
            ry: 48.0,
        };
        let foreground_rect = Rect {
            x: 70,
            y: 44,
            width: 24,
            height: 34,
        };
        let base_fill = [29, 78, 216, 255];
        let foreground_fill = [249, 115, 22, 255];
        let raw = ellipse_rectangle_overlay_rgba(
            width,
            height,
            base_circle,
            foreground_rect,
            base_fill,
            foreground_fill,
        );

        let overlay = detect_ellipse_behind_rectangle_overlay(&raw, width, height, 0).unwrap();
        assert!((overlay.base_ellipse.rx - base_circle.rx).abs() <= 1.0);
        assert!((overlay.base_ellipse.ry - base_circle.ry).abs() <= 1.0);

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_circle_with_foreground_rectangle_layer"
        );
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "circle");
        assert_eq!(vectorization.scene_graph.nodes[1].kind, "rectangle");
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["construction"],
            "amodal_full_circle"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["construction"],
            "foreground_rectangle"
        );
    }

    #[test]
    fn detects_circle_behind_foreground_polygon_as_layers() {
        let width = 128;
        let height = 128;
        let base_circle = Ellipse {
            cx: 64.0,
            cy: 64.0,
            rx: 48.0,
            ry: 48.0,
        };
        let foreground_polygon = vec![
            Point { x: 64, y: 28 },
            Point { x: 92, y: 100 },
            Point { x: 36, y: 100 },
        ];
        let base_fill = [29, 78, 216, 255];
        let foreground_fill = [249, 115, 22, 255];
        let raw = ellipse_polygon_overlay_rgba(
            width,
            height,
            base_circle,
            &foreground_polygon,
            base_fill,
            foreground_fill,
        );

        let overlay = detect_ellipse_behind_polygon_overlay(&raw, width, height, 0).unwrap();
        assert!((overlay.base_ellipse.rx - base_circle.rx).abs() <= 1.0);
        assert!((overlay.base_ellipse.ry - base_circle.ry).abs() <= 1.0);
        assert_eq!(overlay.foreground_polygon.len(), 3);
        assert!(overlay.confidence > 0.9);

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_circle_with_foreground_polygon_layer"
        );
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.node_count, 7);
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "circle");
        assert_eq!(vectorization.scene_graph.nodes[1].kind, "polygon");
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["construction"],
            "amodal_full_circle"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["construction"],
            "foreground_polygon"
        );
    }

    #[test]
    fn detects_rectangle_behind_foreground_rectangle_as_layers() {
        let width = 128;
        let height = 112;
        let base_rect = Rect {
            x: 16,
            y: 20,
            width: 96,
            height: 72,
        };
        let foreground_rect = Rect {
            x: 68,
            y: 38,
            width: 24,
            height: 36,
        };
        let base_fill = [29, 78, 216, 255];
        let foreground_fill = [249, 115, 22, 255];
        let raw = rectangle_rectangle_overlay_rgba(
            width,
            height,
            base_rect,
            foreground_rect,
            base_fill,
            foreground_fill,
        );

        let overlay = detect_rectangle_behind_rectangle_overlay(&raw, width, height, 0).unwrap();
        assert_eq!(overlay.base_rect, base_rect);
        assert_eq!(overlay.foreground_rect, foreground_rect);
        assert_eq!(overlay.base_fill, base_fill);
        assert_eq!(overlay.foreground_fill, foreground_fill);
        assert!(overlay.confidence > 0.99);

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_rectangle_with_foreground_rectangle_layer"
        );
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.node_count, 8);
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "rectangle");
        assert_eq!(vectorization.scene_graph.nodes[1].kind, "rectangle");
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["construction"],
            "amodal_full_rectangle"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["construction"],
            "foreground_rectangle"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["z_order"],
            serde_json::json!(0)
        );
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["z_order"],
            serde_json::json!(1)
        );
        assert!(vectorization.svg.matches("<rect").count() >= 2);
        assert!(!vectorization.svg.contains("fill-rule=\"evenodd\""));
    }

    #[test]
    fn detects_rectangle_behind_foreground_polygon_as_layers() {
        let width = 128;
        let height = 112;
        let base_rect = Rect {
            x: 16,
            y: 20,
            width: 96,
            height: 72,
        };
        let foreground_polygon = vec![
            Point { x: 64, y: 24 },
            Point { x: 80, y: 88 },
            Point { x: 48, y: 88 },
        ];
        let base_fill = [29, 78, 216, 255];
        let foreground_fill = [249, 115, 22, 255];
        let raw = rectangle_polygon_overlay_rgba(
            width,
            height,
            base_rect,
            &foreground_polygon,
            base_fill,
            foreground_fill,
        );
        let overlay = detect_rectangle_behind_polygon_overlay(&raw, width, height, 0).unwrap();
        assert_eq!(overlay.base_rect, base_rect);
        assert_eq!(overlay.foreground_polygon.len(), 3);
        assert!(rect_strictly_contains_rect(
            base_rect,
            polygon_bounds(&overlay.foreground_polygon).unwrap(),
            2
        ));
        assert_eq!(overlay.base_fill, base_fill);
        assert_eq!(overlay.foreground_fill, foreground_fill);
        assert!(overlay.confidence > 0.99);

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_rectangle_with_foreground_polygon_layer"
        );
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.node_count, 7);
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "rectangle");
        assert_eq!(vectorization.scene_graph.nodes[1].kind, "polygon");
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["construction"],
            "amodal_full_rectangle"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["construction"],
            "foreground_polygon"
        );
        assert_eq!(
            vectorization.scene_graph.nodes[0].metadata["z_order"],
            serde_json::json!(0)
        );
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["z_order"],
            serde_json::json!(1)
        );
        assert!(vectorization.svg.contains("<rect"));
        assert!(vectorization.svg.contains("<polygon"));
        assert!(!vectorization.svg.contains("fill-rule=\"evenodd\""));
    }

    #[test]
    fn detects_rectangle_behind_irregular_foreground_polygon_as_layers() {
        let width = 128;
        let height = 112;
        let base_rect = Rect {
            x: 16,
            y: 20,
            width: 96,
            height: 72,
        };
        let foreground_polygon = vec![
            Point { x: 34, y: 38 },
            Point { x: 86, y: 30 },
            Point { x: 92, y: 68 },
            Point { x: 48, y: 82 },
        ];
        let base_fill = [29, 78, 216, 255];
        let foreground_fill = [249, 115, 22, 255];
        let raw = rectangle_polygon_overlay_rgba(
            width,
            height,
            base_rect,
            &foreground_polygon,
            base_fill,
            foreground_fill,
        );
        let overlay = detect_rectangle_behind_polygon_overlay(&raw, width, height, 0).unwrap();
        assert_eq!(overlay.base_rect, base_rect);
        assert_eq!(overlay.foreground_polygon.len(), 4);
        assert_eq!(overlay.base_fill, base_fill);
        assert_eq!(overlay.foreground_fill, foreground_fill);
        assert!(overlay.confidence > 0.99);

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_rectangle_with_foreground_polygon_layer"
        );
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "rectangle");
        assert_eq!(vectorization.scene_graph.nodes[1].kind, "polygon");
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["point_count"],
            serde_json::json!(4)
        );
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["construction"],
            "foreground_polygon"
        );
    }

    #[test]
    fn detects_rectangle_behind_foreground_pentagon_as_layers() {
        let width = 128;
        let height = 112;
        let base_rect = Rect {
            x: 16,
            y: 20,
            width: 96,
            height: 72,
        };
        let foreground_polygon = vec![
            Point { x: 64, y: 28 },
            Point { x: 80, y: 40 },
            Point { x: 74, y: 60 },
            Point { x: 54, y: 60 },
            Point { x: 48, y: 40 },
        ];
        let base_fill = [29, 78, 216, 255];
        let foreground_fill = [249, 115, 22, 255];
        let raw = rectangle_polygon_overlay_rgba(
            width,
            height,
            base_rect,
            &foreground_polygon,
            base_fill,
            foreground_fill,
        );
        let overlay = detect_rectangle_behind_polygon_overlay(&raw, width, height, 0).unwrap();
        assert_eq!(overlay.base_rect, base_rect);
        assert_eq!(overlay.foreground_polygon.len(), 5);
        assert_eq!(overlay.base_fill, base_fill);
        assert_eq!(overlay.foreground_fill, foreground_fill);
        assert!(overlay.confidence > 0.99);

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_rectangle_with_foreground_polygon_layer"
        );
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.node_count, 9);
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "rectangle");
        assert_eq!(vectorization.scene_graph.nodes[1].kind, "polygon");
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["point_count"],
            serde_json::json!(5)
        );
        assert!(vectorization.svg.contains("<rect"));
        assert!(vectorization.svg.contains("<polygon"));
    }

    #[test]
    fn detects_rectangle_behind_foreground_hexagon_as_layers() {
        let width = 128;
        let height = 112;
        let base_rect = Rect {
            x: 16,
            y: 20,
            width: 96,
            height: 72,
        };
        let foreground_polygon = vec![
            Point { x: 64, y: 24 },
            Point { x: 84, y: 36 },
            Point { x: 84, y: 60 },
            Point { x: 64, y: 72 },
            Point { x: 44, y: 60 },
            Point { x: 44, y: 36 },
        ];
        let base_fill = [29, 78, 216, 255];
        let foreground_fill = [249, 115, 22, 255];
        let raw = rectangle_polygon_overlay_rgba(
            width,
            height,
            base_rect,
            &foreground_polygon,
            base_fill,
            foreground_fill,
        );
        let overlay = detect_rectangle_behind_polygon_overlay(&raw, width, height, 0).unwrap();
        assert_eq!(overlay.base_rect, base_rect);
        assert_eq!(overlay.foreground_polygon.len(), 6);
        assert_eq!(overlay.base_fill, base_fill);
        assert_eq!(overlay.foreground_fill, foreground_fill);
        assert!(overlay.confidence > 0.99);

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_rectangle_with_foreground_polygon_layer"
        );
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.node_count, 10);
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "rectangle");
        assert_eq!(vectorization.scene_graph.nodes[1].kind, "polygon");
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["point_count"],
            serde_json::json!(6)
        );
        assert!(vectorization.svg.contains("<rect"));
        assert!(vectorization.svg.contains("<polygon"));
    }

    #[test]
    fn detects_rectangle_behind_foreground_star_as_layers() {
        let width = 512;
        let height = 512;
        let base_rect = Rect {
            x: 96,
            y: 144,
            width: 320,
            height: 224,
        };
        let foreground_polygon = vec![
            Point { x: 256, y: 152 },
            Point { x: 285, y: 231 },
            Point { x: 372, y: 232 },
            Point { x: 302, y: 281 },
            Point { x: 327, y: 360 },
            Point { x: 256, y: 313 },
            Point { x: 185, y: 360 },
            Point { x: 210, y: 281 },
            Point { x: 140, y: 232 },
            Point { x: 227, y: 231 },
        ];
        let base_fill = [29, 78, 216, 255];
        let foreground_fill = [249, 115, 22, 255];
        let raw = rectangle_polygon_overlay_rgba(
            width,
            height,
            base_rect,
            &foreground_polygon,
            base_fill,
            foreground_fill,
        );
        let overlay = detect_rectangle_behind_polygon_overlay(&raw, width, height, 0).unwrap();
        assert_eq!(overlay.base_rect, base_rect);
        assert_eq!(overlay.foreground_polygon.len(), 10);
        assert_eq!(overlay.base_fill, base_fill);
        assert_eq!(overlay.foreground_fill, foreground_fill);
        assert!(overlay.confidence > 0.99);

        let vectorization = color_segment_editable_from_rgba(&raw, width, height, 0, None);
        assert_eq!(
            vectorization.scene_graph.scene_id,
            "editable_rectangle_with_foreground_polygon_layer"
        );
        assert_eq!(vectorization.path_count, 2);
        assert_eq!(vectorization.node_count, 14);
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "rectangle");
        assert_eq!(vectorization.scene_graph.nodes[1].kind, "polygon");
        assert_eq!(
            vectorization.scene_graph.nodes[1].metadata["point_count"],
            serde_json::json!(10)
        );
        assert!(vectorization.svg.contains("<rect"));
        assert!(vectorization.svg.contains("<polygon"));
    }

    #[test]
    fn verifies_simple_polygon_against_mask() {
        let width = 8;
        let height = 8;
        let polygon = vec![
            Point { x: 1, y: 1 },
            Point { x: 7, y: 1 },
            Point { x: 4, y: 7 },
        ];
        let mask: Vec<u8> = (0..height)
            .flat_map(|y| {
                let polygon = polygon.clone();
                (0..width).map(move |x| {
                    if point_inside_polygon(f64::from(x) + 0.5, f64::from(y) + 0.5, &polygon) {
                        255
                    } else {
                        0
                    }
                })
            })
            .collect();
        assert!(polygon_matches_mask(
            &mask, width, height, &polygon, 0.0, 0.0
        ));
    }

    #[test]
    fn detects_upright_pentagon() {
        let width = 512;
        let height = 512;
        let pentagon = vec![
            Point { x: 256, y: 88 },
            Point { x: 416, y: 204 },
            Point { x: 354, y: 392 },
            Point { x: 158, y: 392 },
            Point { x: 96, y: 204 },
        ];
        let mask = rasterize_polygon_mask(width, height, &pentagon);
        let detected = detect_upright_pentagon(&mask, width, height).unwrap();
        assert_eq!(detected.len(), 5);
    }

    #[test]
    fn detects_upright_hexagon() {
        let width = 512;
        let height = 512;
        let hexagon = vec![
            Point { x: 256, y: 88 },
            Point { x: 400, y: 172 },
            Point { x: 400, y: 340 },
            Point { x: 256, y: 424 },
            Point { x: 112, y: 340 },
            Point { x: 112, y: 172 },
        ];
        let mask = rasterize_polygon_mask(width, height, &hexagon);
        let detected = detect_upright_hexagon(&mask, width, height).unwrap();
        assert_eq!(detected.len(), 6);
    }

    #[test]
    fn detects_upright_star() {
        let width = 512;
        let height = 512;
        let star = vec![
            Point { x: 256, y: 72 },
            Point { x: 300, y: 196 },
            Point { x: 432, y: 198 },
            Point { x: 326, y: 276 },
            Point { x: 364, y: 400 },
            Point { x: 256, y: 326 },
            Point { x: 148, y: 400 },
            Point { x: 186, y: 276 },
            Point { x: 80, y: 198 },
            Point { x: 212, y: 196 },
        ];
        let mask = rasterize_polygon_mask(width, height, &star);
        let detected = detect_upright_star(&mask, width, height).unwrap();
        assert_eq!(detected.len(), 10);
    }

    #[test]
    fn does_not_classify_rectangle_as_pentagon() {
        let width = 16;
        let height = 16;
        let mut mask = vec![0; (width * height) as usize];
        for y in 4..12 {
            for x in 3..13 {
                mask[(y * width + x) as usize] = 255;
            }
        }
        assert!(detect_upright_pentagon(&mask, width, height).is_none());
    }

    #[test]
    fn does_not_classify_pentagon_as_star() {
        let width = 512;
        let height = 512;
        let pentagon = vec![
            Point { x: 256, y: 88 },
            Point { x: 416, y: 204 },
            Point { x: 354, y: 392 },
            Point { x: 158, y: 392 },
            Point { x: 96, y: 204 },
        ];
        let mask = rasterize_polygon_mask(width, height, &pentagon);
        assert!(detect_upright_star(&mask, width, height).is_none());
    }

    #[test]
    fn classifies_named_polygon_as_star() {
        let points = vec![
            Point { x: 4, y: 0 },
            Point { x: 5, y: 3 },
            Point { x: 8, y: 3 },
            Point { x: 6, y: 5 },
            Point { x: 7, y: 8 },
            Point { x: 4, y: 6 },
            Point { x: 1, y: 8 },
            Point { x: 2, y: 5 },
            Point { x: 0, y: 3 },
            Point { x: 3, y: 3 },
        ];
        let vectorization =
            named_polygon_vectorization(8, 8, [251, 133, 0, 255], &points, "star", "editable_star");
        assert_eq!(vectorization.node_count, 10);
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "star");
    }

    #[test]
    fn classifies_orthogonal_quadrilateral_as_rotated_rectangle() {
        let points = vec![
            Point { x: 193, y: 372 },
            Point { x: 128, y: 225 },
            Point { x: 319, y: 140 },
            Point { x: 384, y: 287 },
        ];
        let vectorization = polygon_vectorization(512, 512, [10, 127, 131, 255], &points);
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "rotated_rectangle");
    }

    #[test]
    fn keeps_triangle_as_polygon() {
        let points = vec![
            Point { x: 1, y: 1 },
            Point { x: 7, y: 1 },
            Point { x: 4, y: 7 },
        ];
        let vectorization = polygon_vectorization(8, 8, [31, 111, 235, 255], &points);
        assert_eq!(vectorization.scene_graph.nodes[0].kind, "polygon");
    }

    #[test]
    fn simplifies_stair_stepped_triangle_to_three_points() {
        let points = vec![
            Point { x: 0, y: 4 },
            Point { x: 1, y: 3 },
            Point { x: 1, y: 2 },
            Point { x: 2, y: 1 },
            Point { x: 2, y: 0 },
            Point { x: 3, y: 1 },
            Point { x: 3, y: 2 },
            Point { x: 4, y: 3 },
            Point { x: 4, y: 4 },
        ];
        assert_eq!(simplify_polygon(points, 1.0).len(), 3);
    }

    fn occlusion_rgba(width: u32, height: u32, circle: Ellipse, rect: Rect) -> Vec<u8> {
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let inside_rect = x >= rect.x
                    && y >= rect.y
                    && x < rect.x + rect.width
                    && y < rect.y + rect.height;
                if inside_rect {
                    raw.extend_from_slice(&[215, 58, 73, 255]);
                } else if point_inside_ellipse(x, y, circle, 0.0) {
                    raw.extend_from_slice(&[31, 111, 235, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }
        raw
    }

    fn rectangle_ellipse_overlay_rgba(
        width: u32,
        height: u32,
        rect: Rect,
        ellipse: Ellipse,
        base_fill: [u8; 4],
        foreground_fill: [u8; 4],
    ) -> Vec<u8> {
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                if point_inside_ellipse(x, y, ellipse, 0.0) {
                    raw.extend_from_slice(&foreground_fill);
                } else if x >= rect.x
                    && y >= rect.y
                    && x < rect.x + rect.width
                    && y < rect.y + rect.height
                {
                    raw.extend_from_slice(&base_fill);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }
        raw
    }

    fn ellipse_ellipse_overlay_rgba(
        width: u32,
        height: u32,
        base_ellipse: Ellipse,
        foreground_ellipse: Ellipse,
        base_fill: [u8; 4],
        foreground_fill: [u8; 4],
    ) -> Vec<u8> {
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                if point_inside_ellipse(x, y, foreground_ellipse, 0.0) {
                    raw.extend_from_slice(&foreground_fill);
                } else if point_inside_ellipse(x, y, base_ellipse, 0.0) {
                    raw.extend_from_slice(&base_fill);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }
        raw
    }

    fn ellipse_rectangle_overlay_rgba(
        width: u32,
        height: u32,
        base_ellipse: Ellipse,
        foreground_rect: Rect,
        base_fill: [u8; 4],
        foreground_fill: [u8; 4],
    ) -> Vec<u8> {
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                if point_in_rect(x, y, foreground_rect) {
                    raw.extend_from_slice(&foreground_fill);
                } else if point_inside_ellipse(x, y, base_ellipse, 0.0) {
                    raw.extend_from_slice(&base_fill);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }
        raw
    }

    fn ellipse_polygon_overlay_rgba(
        width: u32,
        height: u32,
        base_ellipse: Ellipse,
        foreground_polygon: &[Point],
        base_fill: [u8; 4],
        foreground_fill: [u8; 4],
    ) -> Vec<u8> {
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                if point_inside_polygon(f64::from(x) + 0.5, f64::from(y) + 0.5, foreground_polygon)
                {
                    raw.extend_from_slice(&foreground_fill);
                } else if point_inside_ellipse(x, y, base_ellipse, 0.0) {
                    raw.extend_from_slice(&base_fill);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }
        raw
    }

    fn rectangle_rectangle_overlay_rgba(
        width: u32,
        height: u32,
        base_rect: Rect,
        foreground_rect: Rect,
        base_fill: [u8; 4],
        foreground_fill: [u8; 4],
    ) -> Vec<u8> {
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                if point_in_rect(x, y, foreground_rect) {
                    raw.extend_from_slice(&foreground_fill);
                } else if point_in_rect(x, y, base_rect) {
                    raw.extend_from_slice(&base_fill);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }
        raw
    }

    fn rectangle_polygon_overlay_rgba(
        width: u32,
        height: u32,
        base_rect: Rect,
        foreground_polygon: &[Point],
        base_fill: [u8; 4],
        foreground_fill: [u8; 4],
    ) -> Vec<u8> {
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                if point_inside_polygon(f64::from(x) + 0.5, f64::from(y) + 0.5, foreground_polygon)
                {
                    raw.extend_from_slice(&foreground_fill);
                } else if point_in_rect(x, y, base_rect) {
                    raw.extend_from_slice(&base_fill);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }
        raw
    }

    fn icon_wordmark_rgba(width: u32, height: u32, icon: Ellipse, word_rects: &[Rect]) -> Vec<u8> {
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                if point_inside_ellipse(x, y, icon, 0.0) {
                    raw.extend_from_slice(&[9, 105, 218, 255]);
                } else if word_rects.iter().any(|rect| {
                    x >= rect.x
                        && y >= rect.y
                        && x < rect.x + rect.width
                        && y < rect.y + rect.height
                }) {
                    raw.extend_from_slice(&[36, 41, 47, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }
        raw
    }

    fn lettering_counter_rgba(
        width: u32,
        height: u32,
        counter_rect: Rect,
        counter: Ellipse,
        word_rects: &[Rect],
    ) -> Vec<u8> {
        let mut raw = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let inside_counter_rect = x >= counter_rect.x
                    && y >= counter_rect.y
                    && x < counter_rect.x + counter_rect.width
                    && y < counter_rect.y + counter_rect.height;
                let inside_word_rect = word_rects.iter().any(|rect| {
                    x >= rect.x
                        && y >= rect.y
                        && x < rect.x + rect.width
                        && y < rect.y + rect.height
                });
                if (inside_counter_rect && !point_inside_ellipse(x, y, counter, 0.0))
                    || inside_word_rect
                {
                    raw.extend_from_slice(&[36, 41, 47, 255]);
                } else {
                    raw.extend_from_slice(&[0, 0, 0, 0]);
                }
            }
        }
        raw
    }

    fn assert_polygon_grid_instances(
        polygons: &[Vec<Point>],
        expected_point_count: usize,
        expected_columns: usize,
        expected_rows: usize,
    ) {
        let width = 512;
        let height = 512;
        let mask = rasterize_polygons_mask(width, height, polygons);
        let detected = detect_polygon_components(&mask, width, height).unwrap();
        let vectorization =
            polygon_components_vectorization(width, height, [9, 105, 218, 255], &detected);

        assert_eq!(detected.len(), 6);
        assert!(
            vectorization
                .scene_graph
                .nodes
                .iter()
                .all(|node| node.metadata["point_count"] == serde_json::json!(expected_point_count))
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["relationship"],
            "same_color_repetition"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["instance_candidate"],
            true
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["spacing_kind"],
            "grid"
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["grid_columns"],
            expected_columns
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["grid_rows"],
            expected_rows
        );
        assert_eq!(
            vectorization.scene_graph.groups[0].metadata["export_strategy"],
            "svg_symbol_use_instances"
        );
        assert!(
            vectorization
                .svg
                .contains("<symbol id=\"symbol_polygon_000\"")
        );
        assert!(
            vectorization
                .svg
                .contains("<use href=\"#symbol_polygon_000\"")
        );
    }

    fn rasterize_polygons_mask(width: u32, height: u32, polygons: &[Vec<Point>]) -> Vec<u8> {
        polygons
            .iter()
            .fold(vec![0; (width * height) as usize], |mut mask, polygon| {
                let component = rasterize_polygon_mask(width, height, polygon);
                for (target, value) in mask.iter_mut().zip(component) {
                    if value != 0 {
                        *target = value;
                    }
                }
                mask
            })
    }

    fn rasterize_polygon_mask(width: u32, height: u32, polygon: &[Point]) -> Vec<u8> {
        (0..height)
            .flat_map(|y| {
                (0..width).map(move |x| {
                    if point_inside_polygon(f64::from(x) + 0.5, f64::from(y) + 0.5, polygon) {
                        255
                    } else {
                        0
                    }
                })
            })
            .collect()
    }
}
