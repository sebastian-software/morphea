use crate::schema::{
    BoundingBox, Metadata, Region, RegionGraph, RegionGraphImage, RegionGraphSummary, RegionKind,
    RegionPackaging, RegionPackagingDecision, RegionRelationship, RegionRelationshipType,
    RegionSource, SchemaError, default_schema_version,
};
use image::RgbaImage;
use std::{
    collections::{BTreeMap, VecDeque},
    path::Path,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum RegionGraphError {
    #[error("image error: {0}")]
    Image(String),
    #[error("schema error: {0}")]
    Schema(#[from] SchemaError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegionGraphOptions {
    pub min_area: u64,
    pub color_tolerance: u8,
    pub background: Option<[u8; 3]>,
}

impl Default for RegionGraphOptions {
    fn default() -> Self {
        Self {
            min_area: 4,
            color_tolerance: 8,
            background: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Component {
    bbox: BoundingBox,
    pixel_count: u64,
    pixels: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct NegativeComponent {
    bbox: BoundingBox,
    pixel_count: u64,
    touches_bbox_border: bool,
}

pub fn build_region_graph_from_image(
    input_id: impl Into<String>,
    input_path: impl AsRef<Path>,
    options: RegionGraphOptions,
) -> Result<RegionGraph, RegionGraphError> {
    let image = image::open(input_path.as_ref())
        .map_err(|err| RegionGraphError::Image(err.to_string()))?
        .to_rgba8();
    build_region_graph_from_rgba(input_id, &image, options)
}

pub fn build_region_graph_from_rgba(
    input_id: impl Into<String>,
    image: &RgbaImage,
    options: RegionGraphOptions,
) -> Result<RegionGraph, RegionGraphError> {
    let (width, height) = image.dimensions();
    let raw = image.as_raw();
    let color_seeds = color_seeds(raw, options);
    let mut positive_regions = vec![];
    let mut negative_regions = vec![];
    let mut relationships = vec![];
    let mut packaging_decisions = vec![];
    let mut negative_index = 0_usize;

    for (color_index, seed) in color_seeds.iter().enumerate() {
        let mask = color_family_mask(raw, *seed, options);
        let components = connected_components(&mask, width, height, options.min_area);
        for (component_index, component) in components.iter().enumerate() {
            let region_id = format!("positive_{color_index:02}_{component_index:04}");
            let negatives = negative_regions_for_component(
                &region_id,
                component,
                width,
                height,
                options.min_area,
                &mut negative_index,
            );
            let hole_count = negatives
                .iter()
                .filter(|region| region.kind == RegionKind::Hole)
                .count();
            let cutout_count = negatives
                .iter()
                .filter(|region| region.kind == RegionKind::Cutout)
                .count();
            let mut positive = positive_region(&region_id, *seed, component);
            if hole_count > 0 || cutout_count > 0 {
                positive.metadata.insert(
                    "negative_region_count".to_owned(),
                    serde_json::json!(negatives.len()),
                );
            }

            relationships.extend(negatives.iter().map(|negative| RegionRelationship {
                relationship_type: match negative.kind {
                    RegionKind::Hole => RegionRelationshipType::Contains,
                    RegionKind::Cutout => RegionRelationshipType::Cuts,
                    RegionKind::PositiveRegion => RegionRelationshipType::Overlaps,
                },
                from_region_id: region_id.clone(),
                to_region_id: negative.region_id.clone(),
                source: RegionSource::Deterministic,
                metadata: Metadata::new(),
            }));
            packaging_decisions.push(packaging_decision(&region_id, hole_count, cutout_count));
            positive_regions.push(positive);
            negative_regions.extend(negatives);
        }
    }

    let summary = RegionGraphSummary {
        positive_region_count: positive_regions.len() as u32,
        negative_region_count: negative_regions.len() as u32,
        hole_count: negative_regions
            .iter()
            .filter(|region| region.kind == RegionKind::Hole)
            .count() as u32,
        cutout_count: negative_regions
            .iter()
            .filter(|region| region.kind == RegionKind::Cutout)
            .count() as u32,
    };
    let mut metadata = Metadata::new();
    metadata.insert("min_area".to_owned(), serde_json::json!(options.min_area));
    metadata.insert(
        "color_tolerance".to_owned(),
        serde_json::json!(options.color_tolerance),
    );
    let graph = RegionGraph {
        schema_version: default_schema_version(),
        input_id: input_id.into(),
        image: RegionGraphImage {
            width,
            height,
            background: options.background.map(rgb_to_hex),
        },
        positive_regions,
        negative_regions,
        relationships,
        packaging_decisions,
        summary,
        metadata,
    };
    graph.validate()?;
    Ok(graph)
}

fn color_seeds(raw: &[u8], options: RegionGraphOptions) -> Vec<[u8; 3]> {
    let mut counts = BTreeMap::<[u8; 3], u64>::new();
    for pixel in raw.chunks_exact(4) {
        if !is_visible_foreground(pixel, options) {
            continue;
        }
        *counts.entry([pixel[0], pixel[1], pixel[2]]).or_default() += 1;
    }

    let mut colors: Vec<_> = counts.into_iter().collect();
    colors.sort_by(|(left_color, left_count), (right_color, right_count)| {
        right_count
            .cmp(left_count)
            .then_with(|| left_color.cmp(right_color))
    });

    let mut seeds = vec![];
    for (color, _) in colors {
        if seeds
            .iter()
            .any(|seed| rgb_within_tolerance(&color, seed, options.color_tolerance))
        {
            continue;
        }
        seeds.push(color);
    }
    seeds
}

fn color_family_mask(raw: &[u8], seed: [u8; 3], options: RegionGraphOptions) -> Vec<u8> {
    raw.chunks_exact(4)
        .map(|pixel| {
            let color = [pixel[0], pixel[1], pixel[2]];
            if is_visible_foreground(pixel, options)
                && rgb_within_tolerance(&color, &seed, options.color_tolerance)
            {
                255
            } else {
                0
            }
        })
        .collect()
}

fn is_visible_foreground(pixel: &[u8], options: RegionGraphOptions) -> bool {
    if pixel[3] == 0 {
        return false;
    }
    let Some(background) = options.background else {
        return true;
    };
    let color = [pixel[0], pixel[1], pixel[2]];
    !rgb_within_tolerance(&color, &background, options.color_tolerance)
}

fn rgb_within_tolerance(left: &[u8; 3], right: &[u8; 3], tolerance: u8) -> bool {
    left[0].abs_diff(right[0]) <= tolerance
        && left[1].abs_diff(right[1]) <= tolerance
        && left[2].abs_diff(right[2]) <= tolerance
}

fn connected_components(mask: &[u8], width: u32, height: u32, min_area: u64) -> Vec<Component> {
    let width = width as usize;
    let height = height as usize;
    let mut visited = vec![false; mask.len()];
    let mut components = vec![];

    for y in 0..height {
        for x in 0..width {
            let start = y * width + x;
            if visited[start] || mask[start] == 0 {
                continue;
            }

            let component = flood_component(mask, width, height, start, &mut visited);
            if component.pixel_count >= min_area {
                components.push(component);
            }
        }
    }
    components.sort_by_key(|component| (component.bbox.y, component.bbox.x));
    components
}

fn flood_component(
    mask: &[u8],
    width: usize,
    height: usize,
    start: usize,
    visited: &mut [bool],
) -> Component {
    let mut queue = VecDeque::new();
    let mut pixels = vec![];
    let mut min_x = width as u32;
    let mut min_y = height as u32;
    let mut max_x = 0_u32;
    let mut max_y = 0_u32;

    visited[start] = true;
    queue.push_back(start);

    while let Some(index) = queue.pop_front() {
        let x = index % width;
        let y = index / width;
        pixels.push(index);
        min_x = min_x.min(x as u32);
        min_y = min_y.min(y as u32);
        max_x = max_x.max(x as u32);
        max_y = max_y.max(y as u32);

        for neighbor in neighbors(index, width, height) {
            if !visited[neighbor] && mask[neighbor] != 0 {
                visited[neighbor] = true;
                queue.push_back(neighbor);
            }
        }
    }

    Component {
        bbox: BoundingBox {
            x: min_x,
            y: min_y,
            width: max_x - min_x + 1,
            height: max_y - min_y + 1,
        },
        pixel_count: pixels.len() as u64,
        pixels,
    }
}

fn negative_regions_for_component(
    positive_id: &str,
    component: &Component,
    width: u32,
    height: u32,
    min_area: u64,
    negative_index: &mut usize,
) -> Vec<Region> {
    let component_mask = component_mask(component, width, height);
    let negative_components =
        negative_components_in_bbox(&component_mask, width, height, component.bbox, min_area);
    let mut regions = vec![];

    for negative in negative_components {
        let kind = if negative.touches_bbox_border {
            if negative_spans_opposite_bbox_edges(&negative, component.bbox)
                || negative_is_line_like(&negative)
            {
                RegionKind::Cutout
            } else {
                continue;
            }
        } else {
            RegionKind::Hole
        };
        let region_id = format!("negative_{:04}", *negative_index);
        *negative_index += 1;
        let mut metadata = Metadata::new();
        metadata.insert(
            "parent_region_id".to_owned(),
            serde_json::json!(positive_id),
        );
        regions.push(Region {
            region_id,
            kind,
            bbox: negative.bbox,
            pixel_count: negative.pixel_count,
            color: None,
            shape_hint: Some(negative_shape_hint(&negative)),
            source: RegionSource::Deterministic,
            metadata,
        });
    }

    regions
}

fn component_mask(component: &Component, width: u32, height: u32) -> Vec<u8> {
    let mut mask = vec![0; (width * height) as usize];
    for index in &component.pixels {
        mask[*index] = 255;
    }
    mask
}

fn negative_components_in_bbox(
    mask: &[u8],
    width: u32,
    height: u32,
    bbox: BoundingBox,
    min_area: u64,
) -> Vec<NegativeComponent> {
    let width_usize = width as usize;
    let height_usize = height as usize;
    let mut visited = vec![false; mask.len()];
    let mut components = vec![];
    let y_end = bbox.y + bbox.height;
    let x_end = bbox.x + bbox.width;

    for y in bbox.y..y_end {
        for x in bbox.x..x_end {
            let start = (y * width + x) as usize;
            if visited[start] || mask[start] != 0 {
                continue;
            }

            let component = flood_negative_component(
                mask,
                width_usize,
                height_usize,
                bbox,
                start,
                &mut visited,
            );
            if component.pixel_count >= min_area {
                components.push(component);
            }
        }
    }

    components.sort_by_key(|component| (component.bbox.y, component.bbox.x));
    components
}

fn flood_negative_component(
    mask: &[u8],
    width: usize,
    height: usize,
    bbox: BoundingBox,
    start: usize,
    visited: &mut [bool],
) -> NegativeComponent {
    let mut queue = VecDeque::new();
    let mut min_x = bbox.x + bbox.width;
    let mut min_y = bbox.y + bbox.height;
    let mut max_x = bbox.x;
    let mut max_y = bbox.y;
    let mut pixel_count = 0_u64;
    let mut touches_bbox_border = false;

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
        touches_bbox_border |= x == bbox.x
            || y == bbox.y
            || x + 1 == bbox.x + bbox.width
            || y + 1 == bbox.y + bbox.height;

        for neighbor in neighbors(index, width, height) {
            let nx = (neighbor % width) as u32;
            let ny = (neighbor / width) as u32;
            if nx < bbox.x || ny < bbox.y || nx >= bbox.x + bbox.width || ny >= bbox.y + bbox.height
            {
                continue;
            }
            if !visited[neighbor] && mask[neighbor] == 0 {
                visited[neighbor] = true;
                queue.push_back(neighbor);
            }
        }
    }

    NegativeComponent {
        bbox: BoundingBox {
            x: min_x,
            y: min_y,
            width: max_x - min_x + 1,
            height: max_y - min_y + 1,
        },
        pixel_count,
        touches_bbox_border,
    }
}

fn neighbors(index: usize, width: usize, height: usize) -> impl Iterator<Item = usize> {
    let x = index % width;
    let y = index / width;
    [
        x.checked_sub(1).map(|nx| y * width + nx),
        (x + 1 < width).then_some(y * width + x + 1),
        y.checked_sub(1).map(|ny| ny * width + x),
        (y + 1 < height).then_some((y + 1) * width + x),
    ]
    .into_iter()
    .flatten()
}

fn positive_region(region_id: &str, color: [u8; 3], component: &Component) -> Region {
    Region {
        region_id: region_id.to_owned(),
        kind: RegionKind::PositiveRegion,
        bbox: component.bbox,
        pixel_count: component.pixel_count,
        color: Some(rgb_to_hex(color)),
        shape_hint: positive_shape_hint(component),
        source: RegionSource::Deterministic,
        metadata: Metadata::new(),
    }
}

fn positive_shape_hint(component: &Component) -> Option<String> {
    let bbox_area = u64::from(component.bbox.width) * u64::from(component.bbox.height);
    (component.pixel_count == bbox_area).then(|| "rectangle".to_owned())
}

fn negative_shape_hint(component: &NegativeComponent) -> String {
    let bbox_area = u64::from(component.bbox.width) * u64::from(component.bbox.height);
    if bbox_area == 0 {
        return "freeform".to_owned();
    }

    let fill_ratio = component.pixel_count as f64 / bbox_area as f64;
    let aspect = f64::from(component.bbox.width) / f64::from(component.bbox.height.max(1));
    if !(0.25..=4.0).contains(&aspect) {
        "line".to_owned()
    } else if (0.72..=1.38).contains(&aspect) && (0.38..0.60).contains(&fill_ratio) {
        "cross".to_owned()
    } else if fill_ratio >= 0.95 {
        "rectangle".to_owned()
    } else if (0.85..=1.15).contains(&aspect) && (0.60..=0.88).contains(&fill_ratio) {
        "circle".to_owned()
    } else if (0.60..=0.88).contains(&fill_ratio) {
        "ellipse".to_owned()
    } else {
        "freeform".to_owned()
    }
}

fn negative_spans_opposite_bbox_edges(component: &NegativeComponent, parent: BoundingBox) -> bool {
    let touches_left = component.bbox.x == parent.x;
    let touches_right = component.bbox.x + component.bbox.width == parent.x + parent.width;
    let touches_top = component.bbox.y == parent.y;
    let touches_bottom = component.bbox.y + component.bbox.height == parent.y + parent.height;
    (touches_left && touches_right) || (touches_top && touches_bottom)
}

fn negative_is_line_like(component: &NegativeComponent) -> bool {
    let width = component.bbox.width.max(1);
    let height = component.bbox.height.max(1);
    width >= height * 4 || height >= width * 4
}

fn packaging_decision(
    region_id: &str,
    hole_count: usize,
    cutout_count: usize,
) -> RegionPackagingDecision {
    let (selected, reason) = if hole_count > 0 {
        (RegionPackaging::CompoundPath, "enclosed_negative_region")
    } else if cutout_count > 0 {
        (RegionPackaging::Mask, "open_cutout_region")
    } else {
        (
            RegionPackaging::PathGroup,
            "positive_region_without_negative_substructure",
        )
    };

    RegionPackagingDecision {
        region_id: region_id.to_owned(),
        selected,
        reasons: vec![reason.to_owned()],
        rejected: vec![],
        metadata: Metadata::new(),
    }
}

fn rgb_to_hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn extracts_positive_region_with_circle_hole() {
        let mut image = RgbaImage::from_pixel(64, 64, Rgba([0, 0, 0, 0]));
        draw_rect(&mut image, 10, 10, 54, 54, [37, 99, 235, 255]);
        clear_circle(&mut image, 32.0, 32.0, 8.0);

        let graph =
            build_region_graph_from_rgba("circle-hole", &image, RegionGraphOptions::default())
                .unwrap();

        assert_eq!(graph.summary.positive_region_count, 1);
        assert_eq!(graph.summary.negative_region_count, 1);
        assert_eq!(graph.summary.hole_count, 1);
        assert_eq!(
            graph.negative_regions[0].shape_hint.as_deref(),
            Some("circle")
        );
        assert_eq!(
            graph.relationships[0].relationship_type,
            RegionRelationshipType::Contains
        );
        assert_eq!(
            graph.packaging_decisions[0].selected,
            RegionPackaging::CompoundPath
        );
    }

    #[test]
    fn ignores_configured_background_color() {
        let mut image = RgbaImage::from_pixel(48, 48, Rgba([255, 255, 255, 255]));
        draw_rect(&mut image, 8, 8, 40, 40, [31, 111, 235, 255]);

        let graph = build_region_graph_from_rgba(
            "white-background",
            &image,
            RegionGraphOptions {
                background: Some([255, 255, 255]),
                ..RegionGraphOptions::default()
            },
        )
        .unwrap();

        assert_eq!(graph.summary.positive_region_count, 1);
        assert_eq!(graph.positive_regions[0].color.as_deref(), Some("#1f6feb"));
        assert_eq!(graph.image.background.as_deref(), Some("#ffffff"));
    }

    #[test]
    fn classifies_negative_region_connected_across_parent_as_cutout() {
        let mut image = RgbaImage::from_pixel(64, 64, Rgba([0, 0, 0, 0]));
        draw_rect(&mut image, 10, 10, 54, 54, [15, 118, 110, 255]);
        draw_rect(&mut image, 10, 30, 34, 34, [0, 0, 0, 0]);

        let graph =
            build_region_graph_from_rgba("cutout-line", &image, RegionGraphOptions::default())
                .unwrap();

        assert_eq!(graph.summary.cutout_count, 1);
        assert_eq!(graph.negative_regions[0].kind, RegionKind::Cutout);
        assert_eq!(
            graph.relationships[0].relationship_type,
            RegionRelationshipType::Cuts
        );
        assert_eq!(graph.packaging_decisions[0].selected, RegionPackaging::Mask);
    }

    fn draw_rect(image: &mut RgbaImage, x0: u32, y0: u32, x1: u32, y1: u32, rgba: [u8; 4]) {
        for y in y0..y1 {
            for x in x0..x1 {
                image.put_pixel(x, y, Rgba(rgba));
            }
        }
    }

    fn clear_circle(image: &mut RgbaImage, cx: f64, cy: f64, radius: f64) {
        for y in 0..image.height() {
            for x in 0..image.width() {
                let dx = f64::from(x) + 0.5 - cx;
                let dy = f64::from(y) + 0.5 - cy;
                if dx * dx + dy * dy <= radius * radius {
                    image.put_pixel(x, y, Rgba([0, 0, 0, 0]));
                }
            }
        }
    }
}
