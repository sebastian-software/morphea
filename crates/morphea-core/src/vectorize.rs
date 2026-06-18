use crate::schema::{Metadata, SceneGraph, SceneGroup, SceneNode, default_schema_version};
use std::{collections::BTreeMap, path::Path};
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

#[derive(Debug, Clone, Copy, PartialEq)]
struct AxisAlignedStroke {
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    width: f64,
}

#[derive(Debug, Clone, PartialEq)]
struct PolylineStroke {
    points: Vec<(f64, f64)>,
    width: f64,
}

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
    let (width, height, raw) = load_rgba_input(input_path)?;
    Ok(faithful_baseline_from_rgba(&raw, width, height, 8).with_editability_metadata())
}

pub fn vectorize_visible_alpha_editable(
    input_path: impl AsRef<Path>,
) -> Result<BaselineVectorization, VectorizeError> {
    let (width, height, raw) = load_rgba_input(input_path)?;
    if dominant_opaque_color_seeds(&raw).len() > 1 {
        return Ok(
            color_segment_editable_from_rgba(&raw, width, height, 8).with_editability_metadata()
        );
    }
    let (mask, fill) = alpha_mask_and_dominant_fill(&raw);
    if let Some(rect) = detect_solid_axis_aligned_rectangle(&mask, width, height) {
        return Ok(rect_vectorization(width, height, fill, rect).with_editability_metadata());
    }
    if let Some(rects) = detect_axis_aligned_rectangle_components(&mask, width, height) {
        return Ok(
            rectangles_vectorization(width, height, fill, &rects).with_editability_metadata()
        );
    }
    if let Some(ellipse) = detect_solid_axis_aligned_ellipse(&mask, width, height) {
        return Ok(ellipse_vectorization(width, height, fill, ellipse).with_editability_metadata());
    }
    if let Some(rounded_rect) = detect_solid_axis_aligned_rounded_rect(&mask, width, height) {
        if let Some(stroke) = axis_aligned_stroke_from_rounded_rect(rounded_rect) {
            return Ok(
                axis_aligned_stroke_vectorization(width, height, fill, stroke)
                    .with_editability_metadata(),
            );
        }
        return Ok(
            rounded_rect_vectorization(width, height, fill, rounded_rect)
                .with_editability_metadata(),
        );
    }
    if let Some(stroke) = detect_symmetric_v_polyline_stroke(&mask, width, height) {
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
    if let Some(pentagon) = detect_upright_pentagon(&mask, width, height) {
        return Ok(
            polygon_vectorization(width, height, fill, &pentagon).with_editability_metadata()
        );
    }
    if let Some(polygon) = detect_simple_polygon(&mask, width, height, 4) {
        return Ok(polygon_vectorization(width, height, fill, &polygon).with_editability_metadata());
    }

    Ok(contour_baseline_from_mask(&mask, width, height, fill).with_editability_metadata())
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
) -> BaselineVectorization {
    let seeds = dominant_opaque_color_seeds(raw);
    if seeds.is_empty() {
        return color_segment_baseline_from_rgba(raw, width, height, color_tolerance);
    }

    let mut elements = vec![];
    let mut nodes = vec![];
    let mut path_count = 0_u32;
    let mut node_count = 0_u32;
    for seed in seeds {
        let mask = color_family_mask(raw, seed, color_tolerance);
        if let Some(rect) = detect_solid_axis_aligned_rectangle(&mask, width, height) {
            elements.push(rect_element(seed, rect));
            nodes.push(scene_node(&format!("node_{path_count:03}"), "rectangle"));
            path_count += 1;
            node_count += 4;
            continue;
        }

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
        nodes.push(scene_node(&format!("node_{path_count:03}"), "path"));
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
        scene_graph: scene_graph("editable_color_segments", nodes),
    }
}

fn faithful_baseline_from_rgba(
    raw: &[u8],
    width: u32,
    height: u32,
    color_tolerance: u8,
) -> BaselineVectorization {
    if dominant_opaque_color_seeds(raw).len() <= 1 {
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
    BaselineVectorization {
        svg,
        path_count,
        node_count,
        scene_graph: scene_graph(
            "faithful_contour",
            (!paths.is_empty())
                .then(|| scene_node("node_000", "path"))
                .into_iter()
                .collect(),
        ),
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
    let elements = rects
        .iter()
        .map(|rect| rect_element(fill, *rect))
        .collect::<Vec<_>>()
        .join("");
    let group_id = "group_000";
    let nodes = rects
        .iter()
        .enumerate()
        .map(|(index, _rect)| {
            scene_node_in_group(&format!("node_{index:03}"), "rectangle", group_id)
        })
        .collect::<Vec<_>>();
    let mut group = scene_group_with_metadata(
        group_id,
        nodes.iter().map(|node| node.node_id.clone()).collect(),
        [
            ("relationship", serde_json::json!("same_color_repetition")),
            ("repeat_count", serde_json::json!(rects.len())),
        ],
    );
    annotate_rectangle_repetition_group(&mut group, rects);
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

fn axis_aligned_stroke_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    stroke_color: [u8; 4],
    stroke: AxisAlignedStroke,
) -> BaselineVectorization {
    let path_data = format!(
        "M {} {} L {} {}",
        format_number(stroke.x1),
        format_number(stroke.y1),
        format_number(stroke.x2),
        format_number(stroke.y2)
    );
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}"><path d="{path_data}" fill="none" stroke="{}" stroke-width="{}" stroke-linecap="round"/></svg>
"#,
        rgba_to_css(stroke_color),
        format_number(stroke.width),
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
                    ("linecap", serde_json::json!("round")),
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
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}"><path d="{path_data}" fill="none" stroke="{}" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round"/></svg>
"#,
        rgba_to_css(stroke_color),
        format_number(stroke.width),
    );
    BaselineVectorization {
        svg,
        path_count: 1,
        node_count: stroke.points.len() as u32,
        scene_graph: scene_graph(
            "editable_polyline_stroke",
            vec![scene_node_with_metadata(
                "node_000",
                "stroke",
                [
                    ("point_count", serde_json::json!(stroke.points.len())),
                    ("stroke_width", serde_json::json!(stroke.width)),
                    ("linecap", serde_json::json!("round")),
                    ("linejoin", serde_json::json!("round")),
                ],
            )],
        ),
    }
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
    let rect = cutout.rect;
    let circle = cutout.circle;
    let radius = (circle.rx + circle.ry) / 2.0;
    let path_data = format!(
        "M {} {} H {} V {} H {} Z M {} {} A {} {} 0 1 0 {} {} A {} {} 0 1 0 {} {} Z",
        format_number(f64::from(rect.x)),
        format_number(f64::from(rect.y)),
        format_number(f64::from(rect.x + rect.width)),
        format_number(f64::from(rect.y + rect.height)),
        format_number(f64::from(rect.x)),
        format_number(circle.cx + radius),
        format_number(circle.cy),
        format_number(radius),
        format_number(radius),
        format_number(circle.cx - radius),
        format_number(circle.cy),
        format_number(radius),
        format_number(radius),
        format_number(circle.cx + radius),
        format_number(circle.cy),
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
            "editable_rect_circle_cutout",
            vec![scene_node_with_metadata(
                "node_000",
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
                    ("cutout_r", serde_json::json!(radius)),
                ],
            )],
        ),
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
    let spacing = uniform_spacing(rects);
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

    if let Some((dx, dy)) = spacing {
        group
            .metadata
            .insert("uniform_spacing".to_owned(), serde_json::json!(true));
        group
            .metadata
            .insert("spacing_dx".to_owned(), serde_json::json!(dx));
        group
            .metadata
            .insert("spacing_dy".to_owned(), serde_json::json!(dy));
    } else {
        group
            .metadata
            .insert("uniform_spacing".to_owned(), serde_json::json!(false));
    }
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
    if mismatch_ratio <= 0.035 && fill_ratio >= 0.85 {
        Some(rounded_rect)
    } else {
        None
    }
}

fn axis_aligned_stroke_from_rounded_rect(rounded_rect: RoundedRect) -> Option<AxisAlignedStroke> {
    let rect = rounded_rect.rect;
    let width = f64::from(rect.width);
    let height = f64::from(rect.height);
    let center_x = f64::from(rect.x) + width / 2.0;
    let center_y = f64::from(rect.y) + height / 2.0;

    if width >= height * 4.0 && rounded_rect.rx >= height * 0.4 {
        let radius = height / 2.0;
        return Some(AxisAlignedStroke {
            x1: f64::from(rect.x) + radius,
            y1: center_y,
            x2: f64::from(rect.x) + width - radius,
            y2: center_y,
            width: height,
        });
    }

    if height >= width * 4.0 && rounded_rect.ry >= width * 0.4 {
        let radius = width / 2.0;
        return Some(AxisAlignedStroke {
            x1: center_x,
            y1: f64::from(rect.y) + radius,
            x2: center_x,
            y2: f64::from(rect.y) + height - radius,
            width,
        });
    }

    None
}

fn detect_symmetric_v_polyline_stroke(
    mask: &[u8],
    width: u32,
    height: u32,
) -> Option<PolylineStroke> {
    let (rect, visible) = visible_bounding_rect(mask, width, height)?;
    if rect.width < 64 || rect.height < 64 {
        return None;
    }

    let rect_width = f64::from(rect.width);
    let rect_height = f64::from(rect.height);
    let aspect = rect_width / rect_height;
    if !(0.9..=1.35).contains(&aspect) {
        return None;
    }

    let stroke_width = rect_width / 8.3;
    let radius = stroke_width / 2.0;
    let left = f64::from(rect.x) + radius;
    let center = f64::from(rect.x) + rect_width / 2.0;
    let right = f64::from(rect.x + rect.width) - radius;
    let top = f64::from(rect.y) + radius;
    let bottom = f64::from(rect.y + rect.height) - radius;

    let stroke = PolylineStroke {
        points: vec![(left, bottom), (center, top), (right, bottom)],
        width: stroke_width,
    };

    let mut mismatches = 0_u64;
    let mut union = 0_u64;
    for y in rect.y..(rect.y + rect.height) {
        for x in rect.x..(rect.x + rect.width) {
            let actual = is_on(mask, width, height, x, y);
            let expected =
                point_inside_polyline_stroke(f64::from(x) + 0.5, f64::from(y) + 0.5, &stroke, 0.9);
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
    let fill_ratio = visible as f64 / (rect_width * rect_height);
    if mismatch_ratio <= 0.045 && (0.20..=0.35).contains(&fill_ratio) {
        Some(stroke)
    } else {
        None
    }
}

fn point_inside_polyline_stroke(px: f64, py: f64, stroke: &PolylineStroke, tolerance: f64) -> bool {
    stroke.points.windows(2).any(|segment| {
        point_segment_distance_f64(px, py, segment[0], segment[1]) <= stroke.width / 2.0 + tolerance
    })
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

    if polygon_matches_mask(mask, width, height, &points, 0.25, 0.01) {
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
    let circle = circle_from_off_component(hole)?;
    let cutout = RectCircleCutout { rect, circle };
    rect_circle_cutout_matches_mask(mask, width, height, cutout).then_some(cutout)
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

fn circle_from_off_component(component: &OffComponent) -> Option<Ellipse> {
    let rect = component.rect;
    if rect.width < 4 || rect.height < 4 {
        return None;
    }
    let aspect = f64::from(rect.width) / f64::from(rect.height);
    let fill_ratio = component.pixel_count as f64 / f64::from(rect.width * rect.height);
    if !(0.85..=1.15).contains(&aspect) || !(0.60..=0.88).contains(&fill_ratio) {
        return None;
    }
    Some(Ellipse {
        cx: f64::from(rect.x) + f64::from(rect.width) / 2.0,
        cy: f64::from(rect.y) + f64::from(rect.height) / 2.0,
        rx: f64::from(rect.width) / 2.0,
        ry: f64::from(rect.height) / 2.0,
    })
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

    union > 0 && mismatches as f64 / union as f64 <= 0.04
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
    let fill_ratio = visible as f64 / (f64::from(rect.width) * f64::from(rect.height));
    if mismatch_ratio <= 0.08 && (0.65..=0.86).contains(&fill_ratio) {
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
}

pub fn trace_mask_to_svg_paths(mask: &[u8], width: u32, height: u32) -> Vec<TracedPath> {
    debug_assert_eq!(mask.len(), (width * height) as usize);
    trace_mask_to_point_loops(mask, width, height)
        .into_iter()
        .filter(|points| points.len() >= 3)
        .map(|points| {
            let simplified = simplify_collinear(points);
            TracedPath {
                data: points_to_svg_path(&simplified),
                node_count: simplified.len() as u32,
            }
        })
        .collect()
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
    fn traces_rectangle_mask_as_single_path() {
        let mask = vec![255, 255, 255, 255, 255, 255];
        let paths = trace_mask_to_svg_paths(&mask, 3, 2);
        assert_eq!(
            paths,
            vec![TracedPath {
                data: "M 0 0 L 3 0 L 3 2 L 0 2 Z".to_owned(),
                node_count: 4,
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
    fn editable_color_segments_recover_rectangles() {
        let raw = vec![
            31, 111, 235, 255, 31, 111, 235, 255, 215, 58, 73, 255, 215, 58, 73, 255,
        ];
        let vectorization = color_segment_editable_from_rgba(&raw, 4, 1, 0);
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
    fn faithful_baseline_keeps_single_color_as_one_path() {
        let raw = vec![
            31, 111, 235, 255, 31, 111, 235, 255, 31, 111, 235, 255, 31, 111, 235, 255,
        ];
        let vectorization = color_segment_baseline_from_rgba(&raw, 2, 2, 0);
        assert_eq!(vectorization.path_count, 1);
        assert_eq!(vectorization.node_count, 4);
    }

    #[test]
    fn ignores_empty_mask() {
        let mask = vec![0, 0, 0, 0];
        let paths = trace_mask_to_svg_paths(&mask, 2, 2);
        assert!(paths.is_empty());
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
            Some(AxisAlignedStroke {
                x1: 112.0,
                y1: 256.0,
                x2: 400.0,
                y2: 256.0,
                width: 40.0,
            })
        );

        let vectorization = axis_aligned_stroke_vectorization(
            512,
            512,
            [9, 105, 218, 255],
            AxisAlignedStroke {
                x1: 112.0,
                y1: 256.0,
                x2: 400.0,
                y2: 256.0,
                width: 40.0,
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
    fn detects_symmetric_v_polyline_stroke() {
        let width = 512;
        let height = 512;
        let stroke = PolylineStroke {
            points: vec![(128.0, 352.0), (256.0, 128.0), (384.0, 352.0)],
            width: 36.0,
        };
        let mask: Vec<u8> = (0..height)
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
            .collect();

        let detected = detect_symmetric_v_polyline_stroke(&mask, width, height).unwrap();
        assert_eq!(detected.points.len(), 3);
        assert!((detected.width - 36.0).abs() < 1.0);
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
        assert!(vectorization.svg.contains("fill-rule=\"evenodd\""));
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
