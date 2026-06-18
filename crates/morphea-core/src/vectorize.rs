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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaselineVectorization {
    pub svg: String,
    pub path_count: u32,
    pub node_count: u32,
}

pub fn vectorize_visible_alpha_to_svg(
    input_path: impl AsRef<Path>,
) -> Result<String, VectorizeError> {
    Ok(vectorize_visible_alpha_baseline(input_path)?.svg)
}

pub fn vectorize_visible_alpha_baseline(
    input_path: impl AsRef<Path>,
) -> Result<BaselineVectorization, VectorizeError> {
    let (width, height, mask, fill) = load_alpha_vectorization_input(input_path)?;
    Ok(contour_baseline_from_mask(&mask, width, height, fill))
}

pub fn vectorize_visible_alpha_editable(
    input_path: impl AsRef<Path>,
) -> Result<BaselineVectorization, VectorizeError> {
    let (width, height, mask, fill) = load_alpha_vectorization_input(input_path)?;
    if let Some(rect) = detect_solid_axis_aligned_rectangle(&mask, width, height) {
        return Ok(rect_vectorization(width, height, fill, rect));
    }
    if let Some(ellipse) = detect_solid_axis_aligned_ellipse(&mask, width, height) {
        return Ok(ellipse_vectorization(width, height, fill, ellipse));
    }
    if let Some(rounded_rect) = detect_solid_axis_aligned_rounded_rect(&mask, width, height) {
        return Ok(rounded_rect_vectorization(
            width,
            height,
            fill,
            rounded_rect,
        ));
    }
    if let Some(polygon) = detect_simple_polygon(&mask, width, height, 5) {
        return Ok(polygon_vectorization(width, height, fill, &polygon));
    }

    Ok(contour_baseline_from_mask(&mask, width, height, fill))
}

fn load_alpha_vectorization_input(
    input_path: impl AsRef<Path>,
) -> Result<(u32, u32, Vec<u8>, [u8; 4]), VectorizeError> {
    let image = image::open(input_path.as_ref())
        .map_err(|err| VectorizeError::Image(err.to_string()))?
        .to_rgba8();
    let (width, height) = image.dimensions();
    let raw = image.into_raw();
    let mask: Vec<u8> = raw
        .chunks_exact(4)
        .map(|pixel| if pixel[3] == 0 { 0 } else { 255 })
        .collect();
    let fill = dominant_visible_color(&raw).unwrap_or([0, 0, 0, 255]);
    Ok((width, height, mask, fill))
}

fn contour_baseline_from_mask(
    mask: &[u8],
    width: u32,
    height: u32,
    fill: [u8; 4],
) -> BaselineVectorization {
    let paths = trace_mask_to_svg_paths(&mask, width, height);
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
    }
}

fn rect_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    fill: [u8; 4],
    rect: Rect,
) -> BaselineVectorization {
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{canvas_width}" height="{canvas_height}" viewBox="0 0 {canvas_width} {canvas_height}"><rect x="{}" y="{}" width="{}" height="{}" fill="{}"/></svg>
"#,
        rect.x,
        rect.y,
        rect.width,
        rect.height,
        rgba_to_css(fill),
    );
    BaselineVectorization {
        svg,
        path_count: 1,
        node_count: 4,
    }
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
    }
}

fn polygon_vectorization(
    canvas_width: u32,
    canvas_height: u32,
    fill: [u8; 4],
    points: &[Point],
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
    }
}

fn detect_solid_axis_aligned_rectangle(mask: &[u8], width: u32, height: u32) -> Option<Rect> {
    let (rect, visible) = visible_bounding_rect(mask, width, height)?;

    if visible != u64::from(rect.width) * u64::from(rect.height) {
        return None;
    }

    Some(rect)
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

fn detect_simple_polygon(
    mask: &[u8],
    width: u32,
    height: u32,
    max_nodes: usize,
) -> Option<Vec<Point>> {
    let paths = trace_mask_to_svg_paths(mask, width, height);
    if paths.len() != 1 {
        return None;
    }

    let points = trace_mask_to_points(mask, width, height)?;
    let simplified = simplify_polygon(points, 5.0);
    if (3..=max_nodes).contains(&simplified.len()) {
        Some(simplified)
    } else {
        None
    }
}

fn trace_mask_to_points(mask: &[u8], width: u32, height: u32) -> Option<Vec<Point>> {
    let mut edges: BTreeMap<Point, Vec<Point>> = contour_edges(mask, width, height);
    let start = edges.keys().next().copied()?;
    let mut points = vec![start];
    let mut current = start;
    while let Some(next) = pop_edge(&mut edges, current) {
        current = next;
        if current == start {
            break;
        }
        points.push(current);
    }
    Some(points)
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
    let mut edges = contour_edges(mask, width, height);

    let mut paths = vec![];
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
            let simplified = simplify_collinear(points);
            paths.push(TracedPath {
                data: points_to_svg_path(&simplified),
                node_count: simplified.len() as u32,
            });
        }
    }
    paths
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
}
